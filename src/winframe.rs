//! Jaga jendela undecorated benar-benar borderless di Windows.
//!
//! winit 0.30 memberi jendela undecorated gaya `WS_CAPTION | WS_BORDER`
//! (untuk aero snap) lalu menyembunyikan non-client area lewat
//! `WM_NCCALCSIZE`. Di sebagian Windows 10, DWM tetap me-reserve frame
//! itu untuk surface: konten tergeser ke bawah sebesar caption dan
//! muncul bar hitam kosong di atas titlebar custom (dilaporkan
//! Imanuel di the test laptop Windows 10, 2026-12-20; Windows 11 tidak kena).
//!
//! Guard ini melepas `WS_CAPTION | WS_BORDER` dan memaksa Windows
//! menghitung ulang frame. winit memasang lagi gaya itu tiap flag
//! jendela berubah (maximize, restore, minimize), jadi guard dipanggil
//! tiap frame; kalau gaya sudah bersih ia hanya membaca style.
//!
//! Maximize punya dua kegagalan berurutan di the test laptop Windows 10:
//! 0.3.5 memangkas rect ke work area, tetapi `WS_THICKFRAME`
//! meng-inset client area sebesar frame resize di kiri/kanan/bawah,
//! menyisakan celah tiga sisi. 0.3.6 mengompensasi frame itu dengan
//! melebarkan rect jendela keluar work area; celah hilang, tetapi
//! rect jendela kini tumpang tindih taskbar dan shell membacanya
//! sebagai aplikasi full-screen, taskbar hilang tertutup hitam
//! (laporan tes Imanuel 2026-12-20 19:11 WIB).
//!
//! Jalan keluarnya: frame resize tidak dibutuhkan saat maximize,
//! jadi guard melepas `WS_THICKFRAME` hanya selama jendela zoomed
//! dan mematok rect jendela tepat sebesar work area. Tanpa caption
//! dan tanpa thickframe, client area sama persis dengan rect
//! jendela: penuh sampai tepi work area, tanpa celah, tanpa garis
//! hitam, dan tidak menyentuh taskbar sama sekali. Saat restore,
//! guard memasang lagi `WS_THICKFRAME` supaya resize tepi dan snap
//! tetap jalan. `WS_SYSMENU`/tombol min-max tidak disentuh.
//!
//! 0.3.7 masih gagal di tes nyata ASUS (taskbar tetap hilang):
//! rect maximize Windows melebar melewati work area sebesar
//! taskbar 30px plus kompensasi frame, selisih bawahnya lebih
//! dari batas 32px yang dulu dipakai guard untuk menolak
//! "selisih besar", jadi guard diam dan rect full-monitor tidak
//! pernah dipatok. Snap setengah layar tidak pernah terbaca
//! zoomed, jadi batas itu tidak perlu: selama `IsZoomed`, rect
//! selalu dipatok tepat work area berapa pun selisihnya. Guard
//! juga mensubclass `WM_GETMINMAXINFO` supaya Windows sendiri
//! menghitung posisi/ukuran maximize sebagai work area dan tidak
//! mengembalikan rect full-monitor sesudah guard mematoknya.

pub const WS_CAPTION: u32 = 0x00C0_0000; // termasuk WS_BORDER 0x0080_0000
pub const WS_THICKFRAME: u32 = 0x0004_0000;

/// Style borderless untuk keadaan jendela saat ini. Caption selalu
/// lepas. Thickframe lepas hanya saat maximize (tidak ada resize
/// tepi dalam keadaan zoomed, dan frame-nya yang bikin celah atau
/// tumpang tindih taskbar); saat restore thickframe dipasang lagi.
pub fn borderless_style(style: u32, maximized: bool) -> u32 {
    let style = style & !WS_CAPTION;
    if maximized {
        style & !WS_THICKFRAME
    } else {
        style | WS_THICKFRAME
    }
}

/// Rect jendela maximize harus tepat work area: client bottom sama
/// dengan `rcWork.bottom`, bukan `rcMonitor.bottom`, supaya taskbar
/// bawah tetap terlihat penuh. `None` hanya bila rect sudah tepat.
/// Tidak ada batas selisih: fungsi ini hanya dipanggil saat
/// `IsZoomed`, dan snap setengah layar tidak terbaca zoomed, jadi
/// rect yang melebar melewati taskbar (selisih bawah taskbar +
/// frame, >32px di ASUS) tetap harus dipatok, bukan ditolak.
pub fn maximized_window_rect(
    window: (i32, i32, i32, i32),
    work: (i32, i32, i32, i32),
) -> Option<(i32, i32, i32, i32)> {
    if window == work {
        return None;
    }
    Some((work.0, work.1, work.2 - work.0, work.3 - work.1))
}

/// Posisi dan ukuran maximize untuk `WM_GETMINMAXINFO`:
/// `ptMaxPosition` relatif terhadap asal monitor, `ptMaxSize`
/// sebesar work area. Dengan ini Windows menghitung maximize
/// sebagai work area sejak awal, bukan full monitor.
pub fn maximized_limits(
    monitor: (i32, i32, i32, i32),
    work: (i32, i32, i32, i32),
) -> ((i32, i32), (i32, i32)) {
    (
        (work.0 - monitor.0, work.1 - monitor.1),
        (work.2 - work.0, work.3 - work.1),
    )
}

#[cfg(windows)]
pub fn maintain(frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get();
    unsafe { maintain_hwnd(hwnd) }
}

#[cfg(not(windows))]
pub fn maintain(_frame: &eframe::Frame) {}


#[cfg(windows)]
static ORIGINAL_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
static SUBCLASSED_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Subclass sekali: paksa `WM_GETMINMAXINFO` menjawab posisi dan
/// ukuran maximize sebesar work area. Tanpa ini Windows/winit
/// mengembalikan rect full-monitor sesudah guard mematok rect ke
/// work area, dan shell menyembunyikan taskbar sebagai full-screen.
/// Pesan lain diteruskan utuh ke window proc asli winit.
#[cfg(windows)]
unsafe extern "system" fn subclass_proc(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct MinMaxInfo {
        reserved: Point,
        max_size: Point,
        max_position: Point,
        min_track_size: Point,
        max_track_size: Point,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn CallWindowProcW(
            proc: isize,
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    const WM_GETMINMAXINFO: u32 = 0x0024;
    const WM_NCDESTROY: u32 = 0x0082;
    const GWLP_WNDPROC: i32 = -4;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    let original = ORIGINAL_PROC.load(std::sync::atomic::Ordering::SeqCst);
    if original == 0 {
        return 0;
    }
    if msg == WM_NCDESTROY {
        // Kembalikan proc asli sebelum jendela dihancurkan.
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, original);
        ORIGINAL_PROC.store(0, std::sync::atomic::Ordering::SeqCst);
        SUBCLASSED_HWND.store(0, std::sync::atomic::Ordering::SeqCst);
        return CallWindowProcW(original, hwnd, msg, wparam, lparam);
    }
    let result = CallWindowProcW(original, hwnd, msg, wparam, lparam);
    if msg == WM_GETMINMAXINFO && lparam != 0 {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect::default(),
            rc_work: Rect::default(),
            dw_flags: 0,
        };
        if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
            let m = info.rc_monitor;
            let w = info.rc_work;
            let (position, size) = maximized_limits(
                (m.left, m.top, m.right, m.bottom),
                (w.left, w.top, w.right, w.bottom),
            );
            let mmi = &mut *(lparam as *mut MinMaxInfo);
            mmi.max_position = Point {
                x: position.0,
                y: position.1,
            };
            mmi.max_size = Point {
                x: size.0,
                y: size.1,
            };
        }
    }
    result
}

#[cfg(windows)]
unsafe fn install_subclass(hwnd: isize) {
    use std::sync::atomic::Ordering;
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
    }
    const GWLP_WNDPROC: i32 = -4;
    if SUBCLASSED_HWND.load(Ordering::SeqCst) == hwnd {
        return;
    }
    let original = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass_proc as *const () as isize);
    if original != 0 {
        ORIGINAL_PROC.store(original, Ordering::SeqCst);
        SUBCLASSED_HWND.store(hwnd, Ordering::SeqCst);
    }
}

#[cfg(windows)]
unsafe fn maintain_hwnd(hwnd: isize) {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn IsZoomed(hwnd: isize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    const GWL_STYLE: i32 = -16;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    // Minimize dari maximize: jangan utak-atik style/rect, tunggu
    // jendela kembali. IsZoomed tetap benar untuk jendela iconic
    // yang sebelumnya zoomed, jadi periksa IsIconic lebih dulu.
    install_subclass(hwnd);
    if IsIconic(hwnd) != 0 {
        return;
    }
    let maximized = IsZoomed(hwnd) != 0;

    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let clean = borderless_style(style, maximized);
    if clean != style {
        SetWindowLongW(hwnd, GWL_STYLE, clean as i32);
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }

    // Maximize parkir: rect jendela tepat work area. Tanpa caption
    // dan thickframe, client area sama persis dengan rect itu,
    // jadi tidak ada celah dan taskbar tidak tersentuh. Bila rect
    // sudah tepat, guard diam total, Windows 11 tidak dilawan.
    if maximized {
        let mut rect = Rect::default();
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect::default(),
            rc_work: Rect::default(),
            dw_flags: 0,
        };
        if monitor != 0
            && GetWindowRect(hwnd, &mut rect) != 0
            && GetMonitorInfoW(monitor, &mut info) != 0
        {
            let work = info.rc_work;
            if let Some((x, y, cx, cy)) = maximized_window_rect(
                (rect.left, rect.top, rect.right, rect.bottom),
                (work.left, work.top, work.right, work.bottom),
            ) {
                SetWindowPos(hwnd, 0, x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        borderless_style, maximized_limits, maximized_window_rect, WS_CAPTION, WS_THICKFRAME,
    };

    // WS_SYSMENU|WS_MAXIMIZEBOX|WS_MINIMIZEBOX
    const TOMBOL: u32 = 0x0008_0000 | 0x0001_0000 | 0x0002_0000;

    #[test]
    fn maximize_taskbar_bawah_client_bottom_rcwork() {
        // the test laptop 1366x768, taskbar bawah 40px: rcMonitor.bottom=768,
        // rcWork.bottom=728. Rect sisa kompensasi 0.3.6 melebar
        // keluar work area dan menutup taskbar; rect yang benar
        // berhenti tepat di rcWork.bottom.
        let work = (0, 0, 1366, 728);
        let sisa_036 = (-8, 0, 1374, 736);
        let rect = maximized_window_rect(sisa_036, work).expect("harus dipatok");
        assert_eq!(rect, (0, 0, 1366, 728));
        assert_eq!(rect.1 + rect.3, work.3, "client bottom = rcWork.bottom");
        assert_ne!(rect.1 + rect.3, 768, "bukan rcMonitor.bottom");
    }

    #[test]
    fn maximize_sudah_tepat_tidak_diubah() {
        // Rect sudah tepat work area (mis. Windows 11): guard diam.
        let work = (0, 0, 1366, 728);
        assert_eq!(maximized_window_rect(work, work), None);
    }

    #[test]
    fn maximize_rect_full_monitor_dipatok_ke_work() {
        // Kegagalan 0.3.7 di ASUS: rect maximize melebar melewati
        // taskbar 30px plus frame 8px, selisih bawah 38px, dan
        // batas lama 32px membuat guard menolak mematoknya.
        // Selama zoomed, rect selalu dipatok tepat work area.
        let work = (0, 0, 1366, 738);
        let full_monitor = (-8, -8, 1374, 776);
        assert_eq!(
            maximized_window_rect(full_monitor, work),
            Some((0, 0, 1366, 738))
        );
        assert_eq!(
            maximized_window_rect((0, 0, 1366, 768), work),
            Some((0, 0, 1366, 738))
        );
    }

    #[test]
    fn limits_maximize_work_area_asus() {
        // WM_GETMINMAXINFO ASUS: monitor 1366x768, taskbar bawah
        // 30px, work area tinggi 738. Posisi relatif asal monitor.
        let (position, size) = maximized_limits((0, 0, 1366, 768), (0, 0, 1366, 738));
        assert_eq!(position, (0, 0));
        assert_eq!(size, (1366, 738));
        // Monitor kedua di kanan dengan taskbar kiri 48px.
        let (position, size) =
            maximized_limits((1366, 0, 3286, 1080), (1414, 0, 3286, 1080));
        assert_eq!(position, (48, 0));
        assert_eq!(size, (1872, 1080));
    }

    #[test]
    fn style_maximize_lepas_caption_dan_thickframe() {
        let decorated = WS_CAPTION | WS_THICKFRAME | TOMBOL;
        let clean = borderless_style(decorated, true);
        assert_eq!(clean & WS_CAPTION, 0);
        assert_eq!(clean & WS_THICKFRAME, 0);
        // Tombol jendela dan sysmenu dipertahankan.
        assert_eq!(clean, TOMBOL);
        assert_eq!(borderless_style(clean, true), clean);
    }

    #[test]
    fn style_restore_thickframe_kembali() {
        // Resize tepi dan snap butuh thickframe saat tidak maximize.
        let maximized = borderless_style(WS_CAPTION | WS_THICKFRAME | TOMBOL, true);
        let restored = borderless_style(maximized, false);
        assert_eq!(restored & WS_CAPTION, 0);
        assert_eq!(restored & WS_THICKFRAME, WS_THICKFRAME);
        assert_eq!(restored, WS_THICKFRAME | TOMBOL);
        assert_eq!(borderless_style(restored, false), restored);
    }
}

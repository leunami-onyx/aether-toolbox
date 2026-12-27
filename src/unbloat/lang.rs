//! Bahasa antarmuka: English bawaan, Indonesia pilihan.
//!
//! Satu saklar global supaya katalog, log, dan pesan status
//! ikut bahasa terpilih tanpa mengoper parameter ke mana-mana.
//! Pilihan pengguna disimpan di berkas konfigurasi yang sama
//! dengan tema. Teks tidak boleh tercampur: setiap string yang
//! tampil ke pengguna lewat `t(english, indonesia)`.

use std::sync::atomic::{AtomicBool, Ordering};

/// True berarti English. Bawaan English sesuai permintaan
/// pemilik, pilihan tersimpan menimpanya saat aplikasi dibuka.
/// Di unit test bawaannya Indonesia supaya test lama yang
/// mengunci teks log Indonesia tetap deterministik.
static ENGLISH: AtomicBool = AtomicBool::new(!cfg!(test));

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn set_english(nilai: bool) {
    ENGLISH.store(nilai, Ordering::Relaxed);
}

/// Pilih teks sesuai bahasa aktif.
pub fn t<'a>(en: &'a str, id: &'a str) -> &'a str {
    if english() {
        en
    } else {
        id
    }
}

/// Nama dan deskripsi English untuk item katalog non-AppX.
/// Item AppX generik diterjemahkan dari polanya di actions.rs.
pub fn katalog_english(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "microsoft-edge" => (
            "Remove Microsoft Edge",
            "Removes Microsoft Edge and its update services. Warning: some Windows features may break or fall back to alternatives, such as Widgets, Search highlights, and the built-in PDF opener. Windows Update may also reinstall Edge. Make sure Brave is installed first from the Download Brave tab before removing Edge. The WebView2 Runtime is not removed.",
        ),
        "webview2" => (
            "Remove WebView2 Runtime",
            "Removes the Microsoft Edge WebView2 Runtime. Warning: many apps use WebView2 to show web content inside the app, and those apps may error or fail to open. Only remove it if you are sure no app needs it. This is separate from removing Edge.",
        ),
        "diagtrack" => (
            "Disable the DiagTrack telemetry service",
            "Stops and disables the Connected User Experiences and Telemetry service.",
        ),
        "dmwappush" => (
            "Disable the dmwappushservice service",
            "Stops and disables the WAP push message service used by telemetry.",
        ),
        "allow-telemetry" => (
            "Telemetry to the minimum level",
            "Sets AllowTelemetry to 0 through policy, the lowest level this Windows edition allows.",
        ),
        "advertising-id" => (
            "Disable the advertising ID",
            "Apps no longer use the advertising ID for personalized ads.",
        ),
        "activity-history" => (
            "Disable activity history",
            "Windows stops publishing and uploading user activity history.",
        ),
        "app-launch-tracking" => (
            "Disable app launch tracking",
            "Windows stops recording frequently opened apps for Start suggestions.",
        ),
        "tailored-experiences" => (
            "Disable tailored experiences",
            "Suggestions and tips based on diagnostic data are turned off.",
        ),
        "copilot-off" => (
            "Disable Copilot",
            "Copilot is turned off through policy and its taskbar button is hidden.",
        ),
        "recall-off" => (
            "Disable Recall",
            "AI data analysis for Recall is turned off through policy and its optional feature is disabled. Windows 11 only.",
        ),
        "cortana-off" => (
            "Disable Cortana",
            "Cortana is turned off through the Windows Search policy.",
        ),
        "bing-search-off" => (
            "Disable Bing web search in Start",
            "Start menu search only looks for local files and apps, with no Bing web results.",
        ),
        "consumer-features" => (
            "Disable consumer features and suggested apps",
            "Prevents sponsored and suggested apps from reinstalling themselves after cleanup. This is the important partner to bloatware removal.",
        ),
        "game-dvr" => (
            "Disable Game DVR background recording",
            "Background recording for Game Bar is turned off, reducing CPU and disk load on a dual core laptop. Windows visual effects are not changed.",
        ),
        "background-apps" => (
            "Disable apps running in the background",
            "Store apps do not run in the background. Warning: notifications from those apps may stop.",
        ),
        "sysmain" => (
            "Disable SysMain",
            "The SysMain prefetch service is turned off. On a modern SSD its benefit is small and it can burden the disk.",
        ),
        "fax" => (
            "Disable the Fax service",
            "The fax service is turned off, it is almost never used.",
        ),
        "remote-registry" => (
            "Disable Remote Registry",
            "Remote registry access is turned off, which is safer.",
        ),
        "xbox-services" => (
            "Disable Xbox services",
            "Four Xbox services are turned off. Microsoft Store games that need Xbox Live may be affected.",
        ),
        "spooler" => (
            "Disable Print Spooler",
            "Only if you have no printer at all. Without this service, printing is impossible.",
        ),
        "wsearch" => (
            "Disable Windows Search indexing",
            "File search becomes slower, but background disk and CPU load goes down.",
        ),
        "wer" => (
            "Disable Windows Error Reporting",
            "The background error reporting service is turned off, reducing background processes on a laptop with limited RAM.",
        ),
        "dosvc" => (
            "Disable Delivery Optimization",
            "Sharing updates between PCs on the network is turned off, reducing background network and disk use.",
        ),
        "show-extensions" => (
            "Show file extensions",
            "Extensions such as .exe, .pdf, and .docx are always visible in Explorer.",
        ),
        "classic-menu" => (
            "Classic right-click menu",
            "Right-click shows the full Windows 10 style menu directly, with no extra click. Windows 11 only.",
        ),
        "end-task" => (
            "End Task from taskbar right-click",
            "Right-clicking an app icon on the taskbar shows an End Task option. Windows 11 only.",
        ),
        "widgets-taskbar" => (
            "Hide Widgets and news on the taskbar",
            "Widgets and news on the taskbar are turned off through the AllowNewsAndInterests policy, the main method that works on Windows 10 and 11.",
        ),
        "taskbar-left" => (
            "Taskbar icons aligned left",
            "Taskbar icons move to the left like Windows 10. Windows 11 only.",
        ),
        "numlock" => (
            "NumLock on at Windows sign-in",
            "The NumLock key turns on automatically every time you sign in to Windows.",
        ),
        _ => return None,
    })
}

/// Terjemahkan frasa log Indonesia di dalam perintah PowerShell
/// dan pesan status menjadi English bila bahasa aktif English.
/// Urutan dari frasa terpanjang supaya tidak tertimpa frasa
/// pendek di dalamnya. Teks Indonesia adalah sumber aslinya,
/// jadi mode Indonesia tidak berubah sama sekali.
pub fn terjemahkan_log(teks: String) -> String {
    terjemahkan_log_bahasa(teks, english())
}

/// Versi dengan bahasa eksplisit supaya unit test bisa memeriksa
/// hasil terjemahan skrip tanpa mengubah saklar global.
pub fn terjemahkan_log_bahasa(teks: String, inggris: bool) -> String {
    if !inggris {
        return teks;
    }
    const FRASA: &[(&str, &str)] = &[
        ("Catatan: error 0x80070002 biasanya berarti paket sudah setengah terhapus, hasil akhir ditentukan cek ulang di bawah.", "Note: error 0x80070002 usually means the package is half removed, the final result is decided by the recheck below."),
        ("Catatan: nilai TaskbarDa ditolak Windows, dilewati karena kebijakan AllowNewsAndInterests sudah diterapkan.", "Note: Windows rejected the TaskbarDa value, skipped because the AllowNewsAndInterests policy is already applied."),
        ("Catatan: WaaSMedicSvc menolak sc.exe karena dilindungi Windows, nilai Start di registry yang jadi penentu.", "Note: WaaSMedicSvc rejects sc.exe because Windows protects it, the registry Start value is what counts."),
        ("masih terdaftar padahal penghapusan gagal, berkas paketnya diduga sudah hilang. Entri sisanya dibersihkan dari registry.", "is still registered even though removal failed, its package files are presumed gone. The leftover entry is cleaned from the registry."),
        ("Windows tidak akan memasang paket ini lagi untuk pengguna baru.", "Windows will not install this package again for new users."),
        ("Entri provisioned yang tersisa hanya catatan registry tanpa berkas paket dan tidak bisa terpasang lagi karena kunci Deprovisioned sudah ditulis.", "The remaining provisioned entry is only a registry record with no package files and cannot be installed again because the Deprovisioned key has been written."),
        ("Edge: kode 93 berarti uninstaller menolak, biasanya kunci AllowUninstall belum terbuka atau Edge dianggap komponen sistem.", "Edge: code 93 means the uninstaller refused, usually the AllowUninstall key is not open yet or Edge is treated as a system component."),
        ("Edge: menghentikan proses dan layanan update sebelum uninstall.", "Edge: stopping processes and update services before uninstall."),
        ("Edge: layanan edgeupdate dan edgeupdatem dihentikan dan dinonaktifkan.", "Edge: the edgeupdate and edgeupdatem services were stopped and disabled."),
        ("Edge: msedge.exe sudah tidak ada, uninstaller tidak perlu dijalankan.", "Edge: msedge.exe is already gone, the uninstaller does not need to run."),
        ("folder versi dengan Installer\\setup.exe tidak ditemukan, uninstaller tidak bisa dijalankan.", "version folder with Installer\\setup.exe not found, the uninstaller cannot run."),
        ("folder versi dengan Installer\\setup.exe tidak ditemukan.", "version folder with Installer\\setup.exe not found."),
        ("Edge: jalur cadangan, memakai varian argumen --msedge.", "Edge: fallback path, using the --msedge argument variant."),
        ("Edge: msedge.exe masih ada setelah percobaan ini.", "Edge: msedge.exe is still there after this attempt."),
        ("Edge: mematikan proses lagi lalu mencoba sekali lagi.", "Edge: killing processes again and trying once more."),
        ("Edge: GAGAL, msedge.exe masih ada di akhir. Kirim log ini untuk ditelusuri.", "Edge: FAILED, msedge.exe is still there at the end. Send this log for investigation."),
        ("Edge: selesai, msedge.exe tidak ditemukan lagi.", "Edge: done, msedge.exe is no longer found."),
        ("Edge: scheduled task MicrosoftEdgeUpdate dibersihkan.", "Edge: MicrosoftEdgeUpdate scheduled tasks cleaned up."),
        ("Catatan: mencoba jalur cadangan dism.exe untuk ", "Note: trying the dism.exe fallback path for "),
        ("Catatan: dism.exe selesai dengan kode keluar ", "Note: dism.exe finished with exit code "),
        ("Catatan: paket provisioned ", "Note: provisioned package "),
        ("Catatan: kunci Deprovisioned ditulis untuk ", "Note: Deprovisioned key written for "),
        ("Catatan: entri registry sisa ", "Note: leftover registry entry "),
        ("baca daftar paket provisioned saat memeriksa ", "read the provisioned package list while checking "),
        ("cek paket provisioned tersisa ", "check remaining provisioned packages "),
        ("cek ulang paket provisioned ", "recheck provisioned packages "),
        ("hapus paket terpasang ", "remove installed package "),
        ("hapus paket provisioned ", "remove provisioned package "),
        ("hapus entri registry ", "remove registry entry "),
        ("tulis kunci Deprovisioned ", "write Deprovisioned key "),
        (" untuk semua pengguna", " for all users"),
        (" untuk pengguna ini", " for this user"),
        ("Paket terpasang ", "Installed package "),
        ("Paket provisioned ", "Provisioned package "),
        (" masih ada: ", " still exists: "),
        (" sudah terhapus.", " has been removed."),
        (" sudah tidak ada.", " no longer exists."),
        ("Catatan: ", "Note: "),
        ("Menghentikan proses ", "Stopping process "),
        (" sebelum dihapus.", " before removal."),
        (" sebelum uninstall ", " before uninstalling "),
        ("Tidak ada proses ", "No process "),
        (" yang berjalan dari folder instalasinya.", " is running from its install folder."),
        ("  Proses ", "  Process "),
        (" dihentikan (", " stopped ("),
        (" proses).", " processes)."),
        (" tidak berjalan.", " is not running."),
        ("Edge: mematikan proses ", "Edge: killing process "),
        ("Edge: proses ", "Edge: process "),
        ("Edge: entri Uninstall dinetralkan di ", "Edge: Uninstall entry neutralized at "),
        ("Edge: entri Uninstall tidak ditemukan di ", "Edge: Uninstall entry not found at "),
        ("Edge: status klien EdgeUpdate untuk Edge dihapus di ", "Edge: EdgeUpdate client state for Edge removed at "),
        ("Edge: status klien EdgeUpdate untuk Edge tidak ditemukan di ", "Edge: EdgeUpdate client state for Edge not found at "),
        ("Edge: uninstaller resmi menolak, jalur paksa dipakai untuk menghapus berkas Edge langsung.", "Edge: the official uninstaller refused, using the force path to delete the Edge files directly."),
        ("Edge: layanan update dihapus: ", "Edge: update service deleted: "),
        ("Edge: mengambil alih kepemilikan folder ", "Edge: taking ownership of folder "),
        ("Edge: folder masih ada setelah jalur paksa: ", "Edge: folder still exists after the force path: "),
        ("Edge: folder dihapus: ", "Edge: folder deleted: "),
        ("Edge: entri registry dibersihkan: ", "Edge: registry entry cleaned up: "),
        ("Edge: pintasan dihapus: ", "Edge: shortcut removed: "),
        ("Edge: jalur paksa selesai, verifikasi akhir msedge.exe.", "Edge: force path finished, final msedge.exe check."),
        ("Edge: layanan ", "Edge: service "),
        (" sudah tidak ada, dilewati.", " no longer exists, skipped."),
        (" dinonaktifkan.", " disabled."),
        ("Edge: AllowUninstall dibuka di ", "Edge: AllowUninstall opened at "),
        ("Edge: gagal membuka AllowUninstall di ", "Edge: failed to open AllowUninstall at "),
        ("Edge: percobaan ", "Edge: attempt "),
        (", memakai setup versi ", ", using setup version "),
        ("WebView2: memakai setup versi ", "WebView2: using setup version "),
        ("setup.exe selesai dengan kode keluar ", "setup.exe finished with exit code "),
        ("Edge: msedge.exe sudah terhapus.", "Edge: msedge.exe has been removed."),
        (" dinonaktifkan lewat registry (Start=4).", " disabled through the registry (Start=4)."),
        ("Kunci registry layanan ", "Registry key for service "),
        (" tidak ditemukan, dilewati.", " not found, skipped."),
        (" memang tidak ada, dilewati.", " does not exist, skipped."),
        (" dihapus.", " removed."),
        ("Nilai ", "Value "),
        ("Layanan ", "Service "),
        ("Paket ", "Package "),
        // Mesin penerapan dan log berkas.
        ("=== Unbloat mulai menerapkan perubahan ===", "=== Unbloat started applying changes ==="),
        ("=== Selesai uninstall satu aplikasi: ", "=== Finished uninstalling one app: "),
        ("=== Unbloat uninstall satu aplikasi: ", "=== Unbloat uninstalling one app: "),
        ("=== Selesai: ", "=== Finished: "),
        (" berhasil, ", " succeeded, "),
        (" dengan catatan gagal ===", " with failure notes ==="),
        (" berhasil ===", " succeeded ==="),
        ("dengan catatan gagal", "with failure notes"),
        ("Restore point gagal dibuat. Windows membatasi pembuatan restore point, biasanya satu kali per 24 jam, atau System Restore belum aktif. Tetap lanjut tanpa restore point?", "Creating the restore point failed. Windows limits restore point creation, usually once per 24 hours, or System Restore is not active yet. Continue without a restore point?"),
        ("Pengguna membatalkan setelah restore point gagal.", "The user cancelled after the restore point failed."),
        ("Pengguna memilih lanjut tanpa restore point.", "The user chose to continue without a restore point."),
        ("Perintah gagal (kode keluar bukan 0): ", "Command failed (non-zero exit code): "),
        ("Gagal menjalankan perintah: ", "Failed to run command: "),
        ("Gagal menjalankan ", "Failed to run "),
        ("Perintah start tanpa program.", "Start command without a program."),
        ("Mode uji di Linux: perintah tidak dijalankan.", "Linux test mode: commands are not run."),
        ("Menjalankan: ", "Running: "),
        ("Tidak ada tindakan yang dipilih.", "No actions selected."),
        ("Buat restore point", "Create a restore point"),
        ("Mulai ulang Explorer agar tweak langsung berlaku", "Restart Explorer so tweaks apply immediately"),
        ("Hapus aplikasi pihak ketiga: ", "Remove third-party app: "),
        // Catatan pemindaian status.
        ("Daftar AppX hanya untuk pengguna saat ini karena belum administrator.", "The AppX list only covers the current user because the app is not running as administrator."),
        ("Pemindaian AppX gagal, status aplikasi tidak diketahui.", "AppX scan failed, app status is unknown."),
        ("Cek paket provisioned gagal (butuh administrator), status aplikasi dinilai dari yang terpasang saja.", "Provisioned package check failed (needs administrator), app status is judged from installed packages only."),
        ("Pemindaian layanan gagal, status layanan tidak diketahui.", "Service scan failed, service status is unknown."),
        ("Cek berkas Edge gagal, statusnya tidak diketahui.", "Edge file check failed, its status is unknown."),
        ("Pemindaian registry gagal, status tweak tidak diketahui.", "Registry scan failed, tweak status is unknown."),
        ("Status hanya bisa dipindai di Windows. Di mode uji ini semua status tidak diketahui.", "Status can only be scanned on Windows. In this test mode all statuses are unknown."),
        // Peringatan klasifikasi aplikasi terpasang.
        ("Game sponsor OEM, aman dibuang.", "OEM sponsored game, safe to remove."),
        ("Antivirus trial yang berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis.", "Heavy trial antivirus. After removal, Windows Defender turns back on automatically."),
        ("Antivirus yang cukup berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis.", "Fairly heavy antivirus. After removal, Windows Defender turns back on automatically."),
        ("Antivirus trial. Setelah dibuang, Windows Defender aktif lagi secara otomatis.", "Trial antivirus. After removal, Windows Defender turns back on automatically."),
        ("Trialware multimedia OEM, jarang dipakai.", "OEM multimedia trialware, rarely used."),
        ("Hanya hapus bila kamu tidak memakai Dropbox.", "Only remove if you do not use Dropbox."),
        ("Hanya hapus bila ini trial dan kamu tidak memakainya.", "Only remove if this is a trial and you do not use it."),
        ("Bisa jadi Office yang kamu pakai. Periksa dulu sebelum menghapus.", "This may be the Office you use. Check before removing."),
        ("Utilitas OEM. Sebagian fungsi tombol khusus bisa hilang.", "OEM utility. Some special key functions may be lost."),
        ("Utilitas OEM, sering berjalan di latar.", "OEM utility, often runs in the background."),
        ("Mengatur kipas dan pencahayaan di sebagian laptop ASUS. Hapus hanya bila tidak dibutuhkan.", "Controls fans and lighting on some ASUS laptops. Only remove if not needed."),
        ("Aplikasi sponsor, aman dibuang.", "Sponsored app, safe to remove."),
        ("Aplikasi sponsor.", "Sponsored app."),
        ("Hanya hapus bila kamu tidak memakai Spotify.", "Only remove if you do not use Spotify."),
        ("Game sponsor, aman dibuang.", "Sponsored game, safe to remove."),
        ("Game bawaan dengan iklan.", "Bundled game with ads."),
        ("Jarang dipakai, berjalan di latar.", "Rarely used, runs in the background."),
        ("Berat dan berjalan di latar. Hapus bila tidak dipakai untuk kerja atau sekolah.", "Heavy and runs in the background. Remove if not used for work or school."),
        ("Editor video bawaan yang berat untuk laptop dual core.", "Bundled video editor that is heavy for a dual core laptop."),
        ("Sinkronisasi file. Menghapusnya menghentikan sinkronisasi, file lokal tetap ada.", "File sync. Removing it stops syncing, local files remain."),
        // Download dan pemasangan Brave.
        ("Download langsung gagal, mencoba cara cadangan Windows. Detail awal: ", "Direct download failed, trying the Windows fallback method. Initial detail: "),
        ("File hasil download cadangan bukan installer yang valid. Coba lagi.", "The fallback download is not a valid installer. Try again."),
        ("Download Brave gagal juga lewat cara cadangan. Periksa koneksi internet kamu, lalu coba lagi. Detail: ", "Brave download also failed through the fallback method. Check your internet connection, then try again. Detail: "),
        ("Gagal menjalankan cara cadangan download. Detail: ", "Failed to run the fallback download method. Detail: "),
        ("Menghubungi server resmi Brave...", "Contacting the official Brave server..."),
        ("Gagal menghubungi server Brave. Periksa koneksi internet kamu, lalu coba lagi. Detail: ", "Failed to contact the Brave server. Check your internet connection, then try again. Detail: "),
        ("Gagal membuat file installer di folder temp. Detail: ", "Failed to create the installer file in the temp folder. Detail: "),
        ("Gagal menulis file installer. Detail: ", "Failed to write the installer file. Detail: "),
        ("Download terputus di tengah jalan. Periksa koneksi internet kamu, lalu coba lagi. Detail: ", "Download was interrupted midway. Check your internet connection, then try again. Detail: "),
        ("File installer kosong. Coba lagi.", "The installer file is empty. Try again."),
        ("File yang terdownload bukan installer Windows yang valid. Coba lagi.", "The downloaded file is not a valid Windows installer. Try again."),
        ("Download selesai, ", "Download finished, "),
        (" terverifikasi sebagai installer Windows.", " verified as a Windows installer."),
        ("Memasang Brave secara senyap, tunggu sebentar...", "Installing Brave silently, please wait..."),
        ("Brave berhasil dipasang. Kamu bisa membuka Brave dari menu Start.", "Brave installed successfully. You can open Brave from the Start menu."),
        ("Installer Brave selesai dengan kode keluar ", "The Brave installer finished with exit code "),
        (". Coba jalankan lagi, atau pasang manual dari file di folder temp.", ". Try running it again, or install manually from the file in the temp folder."),
        ("Gagal menjalankan installer Brave. Detail: ", "Failed to run the Brave installer. Detail: "),
        ("Mode uji di Linux: installer terdownload dan terverifikasi di ", "Linux test mode: the installer was downloaded and verified at "),
        (", tidak dijalankan karena ini bukan Windows.", ", not run because this is not Windows."),
        ("Unbloat sebelum perubahan", "Unbloat before changes"),
        ("versi konsumen", "consumer version"),
        ("(bawaan)", "(bundled)"),
        (" untuk ", " for "),
    ];
    let mut hasil = teks;
    for (id, en) in FRASA {
        if hasil.contains(id) {
            hasil = hasil.replace(id, en);
        }
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabel_katalog_english_lengkap_untuk_item_manual() {
        // Saklar global tidak diubah di test supaya test paralel
        // lain yang mengunci teks Indonesia tidak balapan.
        assert!(!english());
        assert_eq!(t("Remove", "Hapus"), "Hapus");
        for id in [
            "microsoft-edge",
            "webview2",
            "diagtrack",
            "dosvc",
            "numlock",
        ] {
            let (nama, desc) = katalog_english(id).unwrap();
            assert!(!nama.is_empty() && !desc.is_empty());
        }
        assert!(katalog_english("candy-crush").is_none());
    }
}

/// format! dua bahasa: pilih literal format sesuai bahasa aktif.
#[macro_export]
macro_rules! tf {
    ($en:expr, $id:expr $(, $arg:expr)*) => {
        if $crate::unbloat::lang::english() {
            format!($en $(, $arg)*)
        } else {
            format!($id $(, $arg)*)
        }
    };
}

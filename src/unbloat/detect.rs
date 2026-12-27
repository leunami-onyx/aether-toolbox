//! Deteksi aplikasi desktop yang terpasang di laptop.
//!
//! Memindai daftar uninstall di registry (HKLM 64-bit, WOW6432Node,
//! dan HKCU) dan menampilkan semuanya: yang dikenal sebagai bloat
//! atau trialware tampil duluan dengan badge tier-nya, aplikasi yang
//! dipasang pengguna sendiri berlabel netral, komponen sistem di
//! paling bawah dengan peringatan. Tidak ada yang dihapus otomatis,
//! pengguna yang mencentang sendiri.

use crate::unbloat::actions::Tier;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppGroup {
    /// Dikenal sebagai bloat atau trialware, tampil duluan per tier.
    Bloat,
    /// Aplikasi yang dipasang pengguna sendiri, label netral.
    Pengguna,
    /// Runtime, driver, dan komponen sistem, paling bawah.
    Sistem,
}

impl AppGroup {
    pub fn label(self) -> &'static str {
        match self {
            AppGroup::Bloat => crate::unbloat::lang::t("Known bloat", "Dikenal sebagai bloat"),
            AppGroup::Pengguna => crate::unbloat::lang::t("Your apps", "Aplikasi kamu"),
            AppGroup::Sistem => {
                crate::unbloat::lang::t("System component, caution", "Komponen sistem, hati-hati")
            }
        }
    }
    fn urutan(self) -> u8 {
        match self {
            AppGroup::Bloat => 0,
            AppGroup::Pengguna => 1,
            AppGroup::Sistem => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DetectedApp {
    pub name: String,
    pub publisher: String,
    /// Ukuran perkiraan dari registry, dalam KB.
    pub size_kb: Option<u64>,
    pub uninstall_command: String,
    /// Path ikon dari nilai DisplayIcon registry, bila ada.
    pub icon_path: Option<String>,
    /// Folder instalasi dari nilai InstallLocation registry, bila
    /// ada. Dipakai mematikan proses aplikasi ini sebelum uninstall.
    pub install_location: Option<String>,
    pub tier: Tier,
    pub warning: String,
    pub group: AppGroup,
}

/// Format ukuran KB menjadi teks ringkas.
pub fn format_size(kb: u64) -> String {
    if kb < 1024 {
        format!("{} KB", kb)
    } else if kb < 1024 * 1024 {
        format!("{:.0} MB", kb as f64 / 1024.0)
    } else {
        format!("{:.1} GB", kb as f64 / (1024.0 * 1024.0))
    }
}

/// Pola nama, tier, dan peringatan singkat.
#[allow(dead_code)]
const PATTERNS: &[(&str, Tier, &str)] = &[
    ("wildtangent", Tier::Wajib, "Game sponsor OEM, aman dibuang."),
    ("mcafee", Tier::HatiHati, "Antivirus trial yang berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis."),
    ("norton", Tier::HatiHati, "Antivirus trial yang berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis."),
    ("avast", Tier::HatiHati, "Antivirus yang cukup berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis."),
    ("avg", Tier::HatiHati, "Antivirus yang cukup berat. Setelah dibuang, Windows Defender aktif lagi secara otomatis."),
    ("kaspersky", Tier::HatiHati, "Antivirus trial. Setelah dibuang, Windows Defender aktif lagi secara otomatis."),
    ("cyberlink", Tier::Disarankan, "Trialware multimedia OEM, jarang dipakai."),
    ("dropbox", Tier::Opsional, "Hanya hapus bila kamu tidak memakai Dropbox."),
    ("adobe", Tier::Opsional, "Hanya hapus bila ini trial dan kamu tidak memakainya."),
    ("microsoft 365", Tier::HatiHati, "Bisa jadi Office yang kamu pakai. Periksa dulu sebelum menghapus."),
    ("office", Tier::HatiHati, "Bisa jadi Office yang kamu pakai. Periksa dulu sebelum menghapus."),
    ("lenovo vantage", Tier::Opsional, "Utilitas OEM. Sebagian fungsi tombol khusus bisa hilang."),
    ("hp support assistant", Tier::Opsional, "Utilitas OEM, sering berjalan di latar."),
    ("dell supportassist", Tier::Opsional, "Utilitas OEM, sering berjalan di latar."),
    ("myasus", Tier::Opsional, "Utilitas OEM. Sebagian fungsi tombol khusus bisa hilang."),
    ("armoury crate", Tier::HatiHati, "Mengatur kipas dan pencahayaan di sebagian laptop ASUS. Hapus hanya bila tidak dibutuhkan."),
    ("acer care", Tier::Opsional, "Utilitas OEM, sering berjalan di latar."),
    ("booking", Tier::Disarankan, "Aplikasi sponsor."),
    ("amazon", Tier::Disarankan, "Aplikasi sponsor."),
    ("netflix", Tier::Disarankan, "Aplikasi sponsor."),
    ("spotify", Tier::Disarankan, "Hanya hapus bila kamu tidak memakai Spotify."),
    ("tiktok", Tier::Wajib, "Aplikasi sponsor, aman dibuang."),
    ("candy crush", Tier::Wajib, "Game sponsor, aman dibuang."),
    ("solitaire", Tier::Disarankan, "Game bawaan dengan iklan."),
    ("skype", Tier::Disarankan, "Jarang dipakai, berjalan di latar."),
    ("teams", Tier::Wajib, "Berat dan berjalan di latar. Hapus bila tidak dipakai untuk kerja atau sekolah."),
    ("clipchamp", Tier::Wajib, "Editor video bawaan yang berat untuk laptop dual core."),
    ("onedrive", Tier::HatiHati, "Sinkronisasi file. Menghapusnya menghentikan sinkronisasi, file lokal tetap ada."),
];

#[allow(dead_code)]
pub fn classify(name: &str) -> Option<(Tier, String)> {
    let rendah = name.to_lowercase();
    // OneDrive dan Office harus dicek sebelum pola umum lain.
    for (pola, tier, peringatan) in PATTERNS {
        if rendah.contains(pola) {
            return Some((*tier, peringatan.to_string()));
        }
    }
    None
}

/// Pola komponen sistem: runtime, driver, dan update. Ditampilkan
/// paling bawah dengan peringatan, tidak disembunyikan diam-diam.
const SYSTEM_PATTERNS: &[&str] = &[
    "visual c++",
    "microsoft .net",
    ".net runtime",
    ".net framework",
    "asp.net",
    "webview2",
    "windows driver",
    "driver package",
    "security update",
    "update for microsoft",
    "hotfix",
    "microsoft update health",
    "windows sdk",
    "directx",
    "vulkan runtime",
    "openal",
    "microsoft edge update",
];

/// Klasifikasi lebar untuk semua aplikasi terpasang: bloat yang
/// dikenal, komponen sistem, atau aplikasi pengguna sendiri.
#[allow(dead_code)]
pub fn classify_wide(name: &str) -> (AppGroup, Tier, String) {
    let rendah = name.to_lowercase();
    if SYSTEM_PATTERNS.iter().any(|p| rendah.contains(p))
        || rendah.contains(" driver")
        || rendah.ends_with("driver")
    {
        return (
            AppGroup::Sistem,
            Tier::HatiHati,
            "Komponen sistem atau runtime. Menghapusnya bisa membuat aplikasi lain berhenti bekerja."
                .to_string(),
        );
    }
    if let Some((tier, warning)) = classify(name) {
        return (AppGroup::Bloat, tier, warning);
    }
    (
        AppGroup::Pengguna,
        Tier::Opsional,
        "Aplikasi yang kamu pasang sendiri. Hapus hanya bila sudah tidak dipakai.".to_string(),
    )
}

#[allow(dead_code)]
pub fn build_uninstall_command(quiet: &str, normal: &str) -> Option<String> {
    let quiet = quiet.trim();
    if !quiet.is_empty() {
        return Some(quiet.to_string());
    }
    let normal = normal.trim();
    if normal.is_empty() {
        return None;
    }
    let rendah = normal.to_lowercase();
    if rendah.contains("msiexec") {
        // Ubah /I menjadi /X dan buat senyap.
        let mut cmd = normal.to_string();
        cmd = cmd.replace("/I", "/X").replace("/i", "/X");
        if !rendah.contains("/qn") && !rendah.contains("/quiet") {
            cmd.push_str(" /qn /norestart");
        }
        return Some(cmd);
    }
    Some(normal.to_string())
}

/// DisplayIcon biasanya berbentuk "C:\\path\\app.exe,0" atau path .ico.
/// Ambil path-nya saja.
pub fn bersihkan_icon_path(mentah: &str) -> Option<String> {
    let t = mentah.trim().trim_matches('"').trim();
    if t.is_empty() {
        return None;
    }
    let tanpa_indeks = match t.rfind(',') {
        Some(i) if t[i + 1..].trim().parse::<i32>().is_ok() => &t[..i],
        _ => t,
    };
    let hasil = tanpa_indeks.trim().trim_matches('"').trim();
    if hasil.is_empty() {
        None
    } else {
        Some(hasil.to_string())
    }
}

/// Parse keluaran pemindaian: tiap baris Nama TAB Publisher TAB
/// EstimatedSizeKB TAB DisplayIcon TAB InstallLocation TAB
/// QuietUninstall TAB Uninstall. Semua aplikasi
/// dengan perintah uninstall ditampilkan, bukan hanya bloat.
#[allow(dead_code)]
pub fn parse_detected(output: &str) -> Vec<DetectedApp> {
    let mut hasil: Vec<DetectedApp> = Vec::new();
    for baris in output.lines() {
        let kolom: Vec<&str> = baris.split('\t').collect();
        if kolom.len() < 7 {
            continue;
        }
        let name = kolom[0].trim().to_string();
        if name.is_empty() {
            continue;
        }
        let publisher = kolom[1].trim().to_string();
        let size_kb = kolom[2].trim().parse::<u64>().ok().filter(|n| *n > 0);
        let icon_path = bersihkan_icon_path(kolom[3]);
        let install_location = {
            let t = kolom[4]
                .trim()
                .trim_matches('"')
                .trim()
                .trim_end_matches('\\');
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };
        let uninstall = kolom[6..].join("\t");
        let Some(cmd) = build_uninstall_command(kolom[5], &uninstall) else {
            continue;
        };
        if hasil.iter().any(|a: &DetectedApp| a.name == name) {
            continue;
        }
        let (group, tier, warning) = classify_wide(&name);
        hasil.push(DetectedApp {
            name,
            publisher,
            size_kb,
            uninstall_command: cmd,
            icon_path,
            install_location,
            tier,
            warning,
            group,
        });
    }
    hasil.sort_by(|a, b| {
        a.group
            .urutan()
            .cmp(&b.group.urutan())
            .then_with(|| a.tier.urutan().cmp(&b.tier.urutan()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    hasil
}

/// Skrip PowerShell pemindaian aplikasi terpasang. Dijalankan
/// langsung sebagai argumen -Command, bukan lewat cmd.exe /C,
/// karena cmd.exe merusak quoting dan skrip hanya tercetak
/// sebagai string tanpa pernah dieksekusi.
pub fn scan_script() -> String {
    "Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*' -ErrorAction SilentlyContinue | Where-Object DisplayName | ForEach-Object { \"$($_.DisplayName)`t$($_.Publisher)`t$($_.EstimatedSize)`t$($_.DisplayIcon)`t$($_.InstallLocation)`t$($_.QuietUninstallString)`t$($_.UninstallString)\" }"
        .to_string()
}

/// Pindai aplikasi terpasang. Hanya berjalan di Windows.
pub fn scan_installed() -> Result<Vec<DetectedApp>, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &scan_script(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Gagal memindai aplikasi terpasang. Detail: {}", e))?;
        let teks = String::from_utf8_lossy(&out.stdout);
        Ok(parse_detected(&teks))
    }
    #[cfg(not(windows))]
    {
        Err("Pemindaian hanya bisa berjalan di Windows. Di mode uji ini, daftar aplikasi sponsor di bawah tetap bisa dilihat dan dicentang untuk pratinjau.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klasifikasi_tier() {
        assert_eq!(classify("McAfee LiveSafe").unwrap().0, Tier::HatiHati);
        assert_eq!(classify("WildTangent Games").unwrap().0, Tier::Wajib);
        assert_eq!(classify("Microsoft Teams").unwrap().0, Tier::Wajib);
        assert_eq!(classify("Dropbox").unwrap().0, Tier::Opsional);
        assert!(classify("Mozilla Firefox").is_none());
        assert!(classify("Brave").is_none());
        assert!(classify("Visual Studio Code").is_none());
    }

    #[test]
    fn skrip_pindai_tanpa_escape_kutip() {
        // Skrip dijalankan langsung sebagai argumen -Command, jadi
        // tanda kutip di dalamnya harus polos, bukan \" warisan
        // jalur cmd.exe /C yang membuat skrip tidak tereksekusi.
        let skrip = scan_script();
        assert!(skrip.contains("Get-ItemProperty"));
        assert!(!skrip.contains("\\\""));
        assert!(skrip.contains("UninstallString"));
        assert!(skrip.contains("InstallLocation"));
    }

    #[test]
    fn perintah_uninstall() {
        assert_eq!(
            build_uninstall_command("\"C:\\app\\unins.exe\" /S", "").unwrap(),
            "\"C:\\app\\unins.exe\" /S"
        );
        let msi = build_uninstall_command("", "MsiExec.exe /I{1234-ABCD}").unwrap();
        assert!(msi.contains("/X{1234-ABCD}"));
        assert!(msi.contains("/qn"));
        assert!(build_uninstall_command("", "").is_none());
    }

    #[test]
    fn parse_dan_urut_tier() {
        // Format: Nama, Publisher, EstimatedSizeKB, DisplayIcon,
        // InstallLocation, Quiet, Uninstall.
        let contoh = "Brave\tBrave Software\t512000\tC:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe,0\tC:\\Program Files\\BraveSoftware\\Brave-Browser\\\t\t\"C:\\Brave\\uninstall.exe\"\nDropbox\tDropbox, Inc.\t204800\t\t\t\t\"C:\\Dropbox\\uninstall.exe\"\nMcAfee LiveSafe\tMcAfee\t\t\t\t\tMsiExec.exe /I{AAAA}\nWildTangent Games\tWildTangent\t10240\t\t\t\t\"C:\\WT\\unins.exe\"\nMicrosoft Visual C++ 2015-2022 Redistributable (x64)\tMicrosoft\t25600\t\t\t\tMsiExec.exe /I{BBBB}\nBrave\tBrave Software\t512000\t\t\t\t\"C:\\Brave\\uninstall.exe\"\nTanpa Uninstall\tX\t100\t\t\t\t\n";
        let hasil = parse_detected(contoh);
        // Semua aplikasi tampil, duplikat dan yang tanpa uninstall dibuang.
        assert_eq!(hasil.len(), 5);
        // Bloat duluan per tier: Wajib, Opsional, Hati-hati.
        assert_eq!(hasil[0].name, "WildTangent Games");
        assert_eq!(hasil[0].group, AppGroup::Bloat);
        assert_eq!(hasil[1].name, "Dropbox");
        assert_eq!(hasil[2].name, "McAfee LiveSafe");
        // Lalu aplikasi pengguna, komponen sistem paling bawah.
        assert_eq!(hasil[3].name, "Brave");
        assert_eq!(hasil[3].group, AppGroup::Pengguna);
        assert_eq!(hasil[3].publisher, "Brave Software");
        assert_eq!(hasil[3].size_kb, Some(512000));
        assert_eq!(
            hasil[3].icon_path.as_deref(),
            Some("C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe")
        );
        assert_eq!(
            hasil[3].install_location.as_deref(),
            Some("C:\\Program Files\\BraveSoftware\\Brave-Browser")
        );
        assert_eq!(hasil[1].install_location, None);
        assert_eq!(hasil[4].group, AppGroup::Sistem);
        assert_eq!(hasil[4].tier, Tier::HatiHati);
    }

    #[test]
    fn bersihkan_path_ikon() {
        assert_eq!(
            bersihkan_icon_path("\"C:\\App\\app.exe\",0").as_deref(),
            Some("C:\\App\\app.exe")
        );
        assert_eq!(
            bersihkan_icon_path("C:\\App\\icon.ico").as_deref(),
            Some("C:\\App\\icon.ico")
        );
        assert_eq!(bersihkan_icon_path(""), None);
        assert_eq!(bersihkan_icon_path("  "), None);
    }

    #[test]
    fn klasifikasi_lebar_dan_ukuran() {
        assert_eq!(classify_wide("Spotify").0, AppGroup::Bloat);
        assert_eq!(classify_wide("Visual Studio Code").0, AppGroup::Pengguna);
        assert_eq!(
            classify_wide("Microsoft .NET Runtime 8.0").0,
            AppGroup::Sistem
        );
        assert_eq!(classify_wide("Realtek Audio Driver").0, AppGroup::Sistem);
        assert_eq!(format_size(512), "512 KB");
        assert_eq!(format_size(512000), "500 MB");
        assert_eq!(format_size(2 * 1024 * 1024), "2.0 GB");
    }
}

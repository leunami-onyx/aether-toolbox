//! Katalog aksi Unbloat.
//!
//! Setiap tweak adalah data: id, kategori, nama dan deskripsi bahasa
//! Indonesia, label risiko, bisa dibalikkan atau tidak, dan perintah
//! persis yang akan dijalankan. Tidak ada perubahan tersembunyi, semua
//! perintah bisa dilihat di pratinjau sebelum diterapkan.

use crate::unbloat::lang::{english, katalog_english, t};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Bloatware,
    PihakKetiga,
    Update,
    Privasi,
    Layanan,
    Explorer,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Bloatware => "Bloatware",
            Category::PihakKetiga => t("Third-Party Apps", "Aplikasi Pihak Ketiga"),
            Category::Update => "Windows Update",
            Category::Privasi => t("Privacy and Telemetry", "Privasi dan Telemetri"),
            Category::Layanan => t("Services", "Layanan"),
            Category::Explorer => t("Explorer Tweaks", "Tweak Explorer"),
        }
    }
    /// Nama pendek untuk tombol Terapkan per kategori, supaya
    /// lebar tombol tidak berubah-ubah antar kategori.
    pub fn label_singkat(self) -> &'static str {
        match self {
            Category::Bloatware => "Bloatware",
            Category::PihakKetiga => t("Third-Party", "Pihak Ketiga"),
            Category::Update => "Windows Update",
            Category::Privasi => t("Privacy", "Privasi"),
            Category::Layanan => t("Services", "Layanan"),
            Category::Explorer => "Explorer",
        }
    }
    pub fn all() -> [Category; 6] {
        [
            Category::Bloatware,
            Category::PihakKetiga,
            Category::Update,
            Category::Privasi,
            Category::Layanan,
            Category::Explorer,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risk {
    Aman,
    Opsional,
    HatiHati,
}

impl Risk {
    pub fn label(self) -> &'static str {
        match self {
            Risk::Aman => t("Safe", "Aman"),
            Risk::Opsional => t("Optional", "Opsional"),
            Risk::HatiHati => t("Caution", "Hati-hati"),
        }
    }
}

/// Tier aplikasi: seberapa berat dan seberapa wajib di-debloat.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Tier {
    Wajib,
    Disarankan,
    Opsional,
    HatiHati,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Tier::Wajib => t("Must debloat", "Wajib debloat"),
            Tier::Disarankan => t("Recommended", "Disarankan"),
            Tier::Opsional => t("Optional", "Opsional"),
            Tier::HatiHati => t("Caution", "Hati-hati"),
        }
    }
    pub fn urutan(self) -> u8 {
        match self {
            Tier::Wajib => 0,
            Tier::Disarankan => 1,
            Tier::Opsional => 2,
            Tier::HatiHati => 3,
        }
    }
}

fn tier_for(id: &str, risk: Risk) -> Tier {
    match id {
        // Berat, berjalan di latar, aman dibuang.
        "teams-consumer" | "clipchamp" | "widgets" | "copilot-app" | "dev-home" | "office-hub"
        | "skype" | "spotify-stub" | "tiktok" | "solitaire" | "bing-news" | "diagtrack"
        | "sysmain" | "cortana-app" => Tier::Wajib,
        "spooler" | "xbox-overlay" | "xbox-services" | "wsearch" | "background-apps" => {
            Tier::HatiHati
        }
        "whatsapp" | "plex" | "dropbox" => Tier::Opsional,
        _ => match risk {
            Risk::Opsional => Tier::Opsional,
            Risk::HatiHati => Tier::HatiHati,
            Risk::Aman => Tier::Disarankan,
        },
    }
}

#[derive(Clone, Debug)]
pub struct Action {
    pub id: &'static str,
    pub category: Category,
    pub name: String,
    pub desc: String,
    pub risk: Risk,
    pub tier: Tier,
    pub reversible: bool,
    pub win11_only: bool,
    pub commands: Vec<String>,
}

impl Action {
    /// Item penghapusan aplikasi mendapat tombol Uninstall sendiri
    /// di barisnya. Tweak privasi, layanan, Explorer, dan Windows
    /// Update bukan penghapusan aplikasi, jadi tetap checkbox saja.
    pub fn is_app_removal(&self) -> bool {
        matches!(self.category, Category::Bloatware | Category::PihakKetiga)
    }

    /// Nama aplikasi tanpa awalan "Hapus ", untuk dialog konfirmasi.
    pub fn nama_aplikasi(&self) -> &str {
        self.name
            .strip_prefix("Hapus ")
            .or_else(|| self.name.strip_prefix("Remove "))
            .unwrap_or(&self.name)
    }
}

fn ps(script: &str) -> String {
    // Frasa log di dalam skrip ikut bahasa terpilih.
    let script = crate::unbloat::lang::terjemahkan_log(script.to_string());
    format!(
        "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"{}\"",
        script
    )
}

fn reg_dword(key: &str, value: &str, data: u32) -> String {
    format!(
        "reg.exe add \"{}\" /v {} /t REG_DWORD /d {} /f",
        key, value, data
    )
}

/// Proses yang tidak boleh pernah dimatikan langkah
/// matikan-proses-dulu: komponen inti Windows, Unbloat sendiri,
/// dan Brave (browser pengganti yang justru disiapkan aplikasi
/// ini). Explorer hanya dimulai ulang lewat langkah terencana
/// yang sudah ada, tidak pernah dimatikan di sini.
pub const PROSES_TERLINDUNGI: &[&str] = &[
    "explorer",
    "csrss",
    "lsass",
    "svchost",
    "dwm",
    "services",
    "winlogon",
    "smss",
    "wininit",
    "fontdrvhost",
    "sihost",
    "ctfmon",
    "conhost",
    "dllhost",
    "runtimebroker",
    "searchhost",
    "startmenuexperiencehost",
    "shellexperiencehost",
    "taskhostw",
    "spoolsv",
    "audiodg",
    "registry",
    "system",
    "idle",
    "powershell",
    "pwsh",
    "unbloat",
    "brave",
];

/// True bila nama proses (dengan atau tanpa akhiran .exe) masuk
/// daftar terlindung.
pub fn proses_terlindung(nama: &str) -> bool {
    let bersih = nama.trim().to_lowercase();
    let bersih = bersih.strip_suffix(".exe").unwrap_or(&bersih);
    PROSES_TERLINDUNGI.contains(&bersih)
}

/// Nama proses yang dikenal untuk aplikasi katalog, supaya
/// prosesnya bisa dimatikan dulu sebelum paketnya dihapus.
/// Aplikasi yang nama prosesnya tidak dikenal atau tidak yakin
/// dikosongkan saja, tidak ditebak liar.
fn proses_aplikasi(id: &str) -> &'static [&'static str] {
    match id {
        "spotify-stub" => &["Spotify"],
        "clipchamp" => &["Clipchamp"],
        "teams-consumer" => &["ms-teams", "Teams"],
        "get-help" => &["GetHelp"],
        "skype" => &["SkypeApp", "Skype"],
        "movies-tv" => &["Video.UI"],
        "groove" => &["Music.UI"],
        "widgets" => &["Widgets", "WidgetService"],
        "copilot-app" => &["Copilot"],
        "dev-home" => &["DevHome"],
        "paint-3d" => &["Paint3D"],
        "viewer-3d" => &["3DViewer"],
        "mixed-reality" => &["MixedRealityPortal"],
        "cortana-app" => &["Cortana"],
        "outlook-new" => &["olk"],
        "quick-assist" => &["QuickAssist"],
        "xbox-app" => &["XboxPcApp"],
        "xbox-overlay" => &["GameBar", "GameBarFTServer"],
        "phone-link" => &["PhoneExperienceHost"],
        "sound-recorder" => &["SoundRecorder", "VoiceRecorder"],
        "camera" => &["WindowsCamera"],
        "paint-new" => &["mspaint"],
        "whatsapp" => &["WhatsApp"],
        _ => &[],
    }
}

/// Perintah PowerShell mematikan proses aplikasi sebelum aplikasi
/// itu dihapus, lengkap dengan baris log bahasa Indonesia.
/// Nama proses terlindung selalu disaring keluar. None bila tidak
/// ada proses aman yang tersisa untuk dimatikan.
pub fn perintah_matikan_proses(nama_tampil: &str, proses: &[&str]) -> Option<String> {
    let aman: Vec<&str> = proses
        .iter()
        .copied()
        .filter(|p| !p.trim().is_empty() && !proses_terlindung(p))
        .collect();
    if aman.is_empty() {
        return None;
    }
    let nama = nama_tampil.replace('\'', "");
    let daftar = aman
        .iter()
        .map(|p| format!("'{}'", p.replace('\'', "")))
        .collect::<Vec<_>>()
        .join(",");
    Some(ps(&format!(
        "Write-Output 'Menghentikan proses {nama} sebelum dihapus.'; \
         foreach ($nama in @({daftar})) {{ \
         $p = Get-Process -Name $nama -ErrorAction SilentlyContinue; \
         if ($p) {{ Write-Output ('  Proses ' + $nama + ' dihentikan (' + @($p).Count + ' proses).'); \
         Stop-Process -Name $nama -Force -ErrorAction SilentlyContinue }} \
         else {{ Write-Output ('  Proses ' + $nama + ' tidak berjalan.') }} }}"
    )))
}

/// Nama keluarga paket (PackageFamilyName) dari nama paket penuh:
/// segmen pertama (nama) digabung garis bawah dengan segmen
/// terakhir (publisher id). Contoh nama penuh
/// Microsoft.MicrosoftOfficeHub_2025.1022.313.0_neutral_~_8wekyb3d8bbwe
/// menjadi Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe. Nama paket
/// tidak boleh mengandung garis bawah, jadi pemisahan ini aman,
/// termasuk resource id kosong yang menghasilkan garis bawah
/// ganda. Di skrip PowerShell aturan yang sama ditulis sebagai
/// $bagian[0] + '_' + $bagian[-1] karena nama paket lengkap baru
/// diketahui saat aplikasi berjalan di Windows pengguna. Fungsi
/// ini acuan aturan itu dan diuji unit test.
#[allow(dead_code)]
pub fn nama_keluarga_paket(nama_paket_penuh: &str) -> Option<String> {
    let bagian: Vec<&str> = nama_paket_penuh.split('_').collect();
    let pertama = bagian.first().copied().unwrap_or("");
    let terakhir = bagian.last().copied().unwrap_or("");
    if bagian.len() < 2 || pertama.is_empty() || terakhir.is_empty() {
        return None;
    }
    Some(format!("{}_{}", pertama, terakhir))
}

fn appx_commands(patterns: &[&str]) -> Vec<String> {
    // Penghapusan AppX harus tahan error DISM dan bisa ditelusuri
    // dari log. Pelajaran run nyata 0.3.1: Office Hub gagal di
    // paket provisioned tetapi pesan error aslinya tertelan catch
    // generik, dan Windows Camera kena COMException 0x80070002
    // (paket setengah terhapus) di Remove-AppxPackage -AllUsers.
    // Jadi sekarang: tiap paket terpasang dicoba dihapus per
    // PackageFullName untuk semua pengguna lalu pengguna ini,
    // paket provisioned dihapus per PackageName eksplisit satu
    // per satu dengan jalur cadangan dism.exe, setiap catch
    // mencatat pesan exception aslinya, dan keberhasilan tetap
    // dinilai dari pengecekan ulang. Error 0x80070002 tidak
    // dihitung gagal selama cek ulang menunjukkan paketnya
    // sudah tidak ada.
    //
    // Pelajaran run nyata 0.3.2: Office Hub ternyata paket
    // provisioned hantu. Paket terpasangnya sudah hilang, tetapi
    // entri provisioned-nya masih terdaftar sementara berkas
    // paketnya sudah tidak ada, jadi Remove-AppxProvisionedPackage
    // gagal dengan "The system cannot find the path specified"
    // dan dism.exe pun selesai dengan kode keluar 3. Untuk sisa
    // seperti itu ada jalur pembersihan entri hantu yang berlaku
    // generik untuk semua aplikasi AppX: tulis kunci registry
    // AppxAllUserStore\Deprovisioned\<nama keluarga> supaya
    // Windows tidak memasangnya lagi untuk pengguna baru (kunci
    // yang sama yang ditulis Windows sendiri setelah deprovision
    // berhasil), lalu hapus entri sisa persis milik paket itu di
    // AppxAllUserStore\InboxApplications dan \Staged bila ada.
    // Hanya kunci yang namanya persis paket target yang disentuh,
    // dan setiap perubahan registry dicatat ke log. Hasil akhir:
    // entri provisioned hilang berarti berhasil; entri masih
    // terdaftar tetapi paket terpasang sudah tidak ada dan kunci
    // Deprovisioned terverifikasi ada berarti berhasil dengan
    // catatan jujur, karena sisanya hanya catatan registry tanpa
    // berkas paket dan tidak bisa terpasang lagi. Paket terpasang
    // yang masih ada tetap dihitung gagal.
    patterns
        .iter()
        .map(|p| {
            ps(&format!(
                "function Catat-Error($konteks, $pesan) {{ Write-Output ('Catatan: ' + $konteks + ' error: ' + $pesan); if ($pesan -match '0x80070002') {{ Write-Output 'Catatan: error 0x80070002 biasanya berarti paket sudah setengah terhapus, hasil akhir ditentukan cek ulang di bawah.' }} }}; \
                 foreach ($paket in @(Get-AppxPackage -AllUsers *{p}* -ErrorAction SilentlyContinue)) {{ try {{ Remove-AppxPackage -Package $paket.PackageFullName -AllUsers -ErrorAction Stop }} catch {{ Catat-Error ('hapus paket terpasang ' + $paket.PackageFullName + ' untuk semua pengguna') $_.Exception.Message }} }}; \
                 foreach ($paket in @(Get-AppxPackage *{p}* -ErrorAction SilentlyContinue)) {{ try {{ Remove-AppxPackage -Package $paket.PackageFullName -ErrorAction Stop }} catch {{ Catat-Error ('hapus paket terpasang ' + $paket.PackageFullName + ' untuk pengguna ini') $_.Exception.Message }} }}; \
                 $prov = @(); try {{ $prov = @(Get-AppxProvisionedPackage -Online -ErrorAction Stop | Where-Object DisplayName -like '*{p}*') }} catch {{ Catat-Error 'baca daftar paket provisioned saat memeriksa {p}' $_.Exception.Message }}; \
                 foreach ($paket in $prov) {{ try {{ Remove-AppxProvisionedPackage -Online -PackageName $paket.PackageName -ErrorAction Stop | Out-Null }} catch {{ Catat-Error ('hapus paket provisioned ' + $paket.PackageName) $_.Exception.Message; Write-Output ('Catatan: mencoba jalur cadangan dism.exe untuk ' + $paket.PackageName + '.'); & dism.exe /Online /Remove-ProvisionedAppxPackage ('/PackageName:' + $paket.PackageName) | Out-Null; Write-Output ('Catatan: dism.exe selesai dengan kode keluar ' + $LASTEXITCODE + '.') }} }}; \
                 $sisaProvAwal = @(); if ($prov.Count -gt 0) {{ try {{ $sisaProvAwal = @(Get-AppxProvisionedPackage -Online -ErrorAction Stop | Where-Object DisplayName -like '*{p}*') }} catch {{ Catat-Error 'cek paket provisioned tersisa {p}' $_.Exception.Message }} }}; \
                 $hantuBersih = @(); \
                 foreach ($paket in $sisaProvAwal) {{ \
                 $bagian = $paket.PackageName -split '_'; $keluarga = $bagian[0] + '_' + $bagian[-1]; \
                 Write-Output ('Catatan: paket provisioned ' + $paket.PackageName + ' masih terdaftar padahal penghapusan gagal, berkas paketnya diduga sudah hilang. Entri sisanya dibersihkan dari registry.'); \
                 $akarReg = 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Appx\\AppxAllUserStore'; \
                 $kunciDep = $akarReg + '\\Deprovisioned\\' + $keluarga; \
                 try {{ New-Item -Path $kunciDep -Force -ErrorAction Stop | Out-Null; Write-Output ('Catatan: kunci Deprovisioned ditulis untuk ' + $keluarga + ', Windows tidak akan memasang paket ini lagi untuk pengguna baru.') }} catch {{ Catat-Error ('tulis kunci Deprovisioned ' + $keluarga) $_.Exception.Message }}; \
                 foreach ($sub in @('InboxApplications','Staged')) {{ $kunciSisa = $akarReg + '\\' + $sub + '\\' + $paket.PackageName; if (Test-Path $kunciSisa) {{ try {{ Remove-Item -Path $kunciSisa -Recurse -Force -ErrorAction Stop; Write-Output ('Catatan: entri registry sisa ' + $sub + ' untuk ' + $paket.PackageName + ' dihapus.') }} catch {{ Catat-Error ('hapus entri registry ' + $sub + ' ' + $paket.PackageName) $_.Exception.Message }} }} }}; \
                 if (Test-Path $kunciDep) {{ $hantuBersih += $paket.PackageName }} }}; \
                 $sisa = @(Get-AppxPackage -AllUsers *{p}* -ErrorAction SilentlyContinue); \
                 $sisaProv = @(); if ($prov.Count -gt 0) {{ try {{ $sisaProv = @(Get-AppxProvisionedPackage -Online -ErrorAction Stop | Where-Object DisplayName -like '*{p}*') }} catch {{ Catat-Error 'cek ulang paket provisioned {p}' $_.Exception.Message; $sisaProv = $prov }} }}; \
                 $sisaProvNyata = @($sisaProv | Where-Object {{ $hantuBersih -notcontains $_.PackageName }}); \
                 if ($sisa.Count -gt 0 -or $sisaProvNyata.Count -gt 0) {{ if ($sisa.Count -gt 0) {{ Write-Output ('Paket terpasang {p} masih ada: ' + (($sisa | ForEach-Object {{ $_.PackageFullName }}) -join ', ') + '.') }}; if ($sisaProvNyata.Count -gt 0) {{ Write-Output ('Paket provisioned {p} masih ada: ' + (($sisaProvNyata | ForEach-Object {{ $_.PackageName }}) -join ', ') + '.') }}; exit 1 }} elseif ($sisaProv.Count -gt 0) {{ Write-Output 'Paket {p} sudah terhapus. Entri provisioned yang tersisa hanya catatan registry tanpa berkas paket dan tidak bisa terpasang lagi karena kunci Deprovisioned sudah ditulis.' }} else {{ Write-Output 'Paket {p} sudah tidak ada.' }}"
            ))
        })
        .collect()
}

/// Perintah best-effort: dijalankan, kegagalannya dicatat sebagai
/// catatan di log tetapi tidak membuat item dihitung gagal.
/// Dipakai untuk nilai yang dilindungi Windows padahal cara
/// utamanya sudah diterapkan lewat jalur lain.
fn best_effort(perintah: &str, catatan: &str) -> String {
    ps(&format!(
        "{perintah} 2>$null; if ($LASTEXITCODE -ne 0) {{ Write-Output '{catatan}' }}; exit 0"
    ))
}

#[allow(clippy::too_many_arguments)]
fn appx(id: &'static str, name: &str, patterns: &[&str], risk: Risk) -> Action {
    // Proses aplikasi dimatikan dulu tepat sebelum paketnya
    // dihapus, supaya tidak ada yang bandel karena masih berjalan
    // di latar. Berlaku sama di tombol Uninstall tunggal dan
    // rencana batch per kategori, karena perintahnya menempel di
    // item aplikasinya sendiri.
    let mut commands = Vec::new();
    if let Some(matikan) = perintah_matikan_proses(name, proses_aplikasi(id)) {
        commands.push(matikan);
    }
    commands.extend(appx_commands(patterns));
    // Nama aplikasi diterjemahkan seperlunya: kata keterangan
    // Indonesia di nama tampilan diganti padanan English-nya.
    let nama_en = name
        .replace("(bawaan)", "(bundled)")
        .replace("(sponsor)", "(sponsored)")
        .replace("versi konsumen", "consumer version")
        .replace("Outlook baru", "New Outlook")
        .replace("dan overlay", "and overlay")
        .replace("X atau Twitter", "X or Twitter")
        .replace("Tips dan Get Started", "Tips and Get Started")
        .replace("Widgets dan Web Experience", "Widgets and Web Experience")
        .replace("Aplikasi Copilot", "Copilot app");
    Action {
        id,
        category: Category::Bloatware,
        name: if english() {
            format!("Remove {}", nama_en)
        } else {
            format!("Hapus {}", name)
        },
        tier: tier_for(id, risk),
        desc: t(
            "Removes the app for all users along with its bundled package, so it does not come back for new users. It can be reinstalled from the Microsoft Store.",
            "Menghapus aplikasi untuk semua pengguna dan paket bawaannya, supaya tidak muncul lagi untuk pengguna baru. Bisa dipasang lagi dari Microsoft Store.",
        )
        .to_string(),
        risk,
        reversible: true,
        win11_only: false,
        commands,
    }
}

fn simple(
    id: &'static str,
    category: Category,
    name: &str,
    desc: &str,
    risk: Risk,
    reversible: bool,
    win11_only: bool,
    commands: Vec<String>,
) -> Action {
    // Nama dan deskripsi English diambil dari tabel bahasa
    // bila item ini punya terjemahannya.
    let (name, desc) = if english() {
        match katalog_english(id) {
            Some((n, d)) => (n.to_string(), d.to_string()),
            None => (name.to_string(), desc.to_string()),
        }
    } else {
        (name.to_string(), desc.to_string())
    };
    Action {
        id,
        category,
        name,
        desc,
        risk,
        tier: tier_for(id, risk),
        reversible,
        win11_only,
        commands,
    }
}

/// Perintah menghapus Microsoft Edge. Penanda cek-berkas dipakai
/// deteksi status: berkas ada berarti belum didebloat.
///
/// Urutannya diperkeras setelah run nyata di laptop pemilik gagal:
/// proses Edge dan layanan update dimatikan dulu sebelum uninstaller
/// jalan, folder versi tertinggi yang berisi Installer\setup.exe
/// yang dipilih, kode keluar setup.exe dicatat ke log, dan bila
/// msedge.exe masih ada percobaan diulang sekali. Paket AppX Edge
/// juga dihapus. WebView2 tidak disentuh, itu item terpisah.
///
/// Di Windows hasil install ulang, setup.exe Edge langsung keluar
/// kode 93 dan menolak uninstall. Kunci AllowUninstall dibuka dulu
/// di kedua cabang registry dan percobaan terakhir memakai varian
/// argumen --msedge, tetapi tes Windows asli 12 Desember 2026
/// menunjukkan kode 93 tetap muncul. Karena itu entri Uninstall
/// Edge dinetralkan dan status klien EdgeUpdate untuk Edge dihapus
/// sebelum uninstaller, dan bila setup tetap menolak, jalur paksa
/// terakhir menghapus berkas Edge dan EdgeUpdate langsung setelah
/// mengambil alih kepemilikan foldernya. WebView2 tidak disentuh
/// di semua jalur ini.
pub fn edge_commands() -> Vec<String> {
    // 1. Matikan proses dan layanan update SEBELUM uninstaller,
    //    proses yang masih berjalan membuat setup.exe gagal diam-diam.
    //    Sekalian buka kunci AllowUninstall, tanpa itu setup.exe
    //    Edge di Windows baru menolak dengan kode keluar 93.
    let matikan_dulu = ps(concat!(
        "Write-Output 'Edge: menghentikan proses dan layanan update sebelum uninstall.'; ",
        "foreach ($nama in @('msedge','msedgewebview2','MicrosoftEdgeUpdate')) { ",
        "$p = Get-Process -Name $nama -ErrorAction SilentlyContinue; ",
        "if ($p) { Write-Output ('Edge: mematikan proses ' + $nama + ' (' + @($p).Count + ' proses).'); ",
        "Stop-Process -Name $nama -Force -ErrorAction SilentlyContinue } ",
        "else { Write-Output ('Edge: proses ' + $nama + ' tidak berjalan.') } }; ",
        "foreach ($layanan in @('edgeupdate','edgeupdatem')) { ",
        "Stop-Service -Name $layanan -Force -ErrorAction SilentlyContinue; ",
        "Set-Service -Name $layanan -StartupType Disabled -ErrorAction SilentlyContinue; ",
        "$kunciSvc = 'HKLM:\\SYSTEM\\CurrentControlSet\\Services\\' + $layanan; ",
        "if (Test-Path $kunciSvc) { Set-ItemProperty -Path $kunciSvc -Name Start -Value 4 -ErrorAction SilentlyContinue } }; ",
        "Write-Output 'Edge: layanan edgeupdate dan edgeupdatem dihentikan dan dinonaktifkan.'; ",
        "foreach ($kunci in @('HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdateDev','HKLM:\\SOFTWARE\\Microsoft\\EdgeUpdateDev')) { ",
        "try { if (-not (Test-Path $kunci)) { New-Item -Path $kunci -Force -ErrorAction Stop | Out-Null }; ",
        "New-ItemProperty -Path $kunci -Name AllowUninstall -Value 1 -PropertyType DWord -Force -ErrorAction Stop | Out-Null; ",
        "Write-Output ('Edge: AllowUninstall dibuka di ' + $kunci + '.') } ",
        "catch { Write-Output ('Edge: gagal membuka AllowUninstall di ' + $kunci + ': ' + $_.Exception.Message) } }"
    ));
    // 2. Netralkan entri yang membuat Edge dianggap komponen
    //    sistem: nilai SystemComponent dan NoRemove pada kunci
    //    Uninstall Microsoft Edge dimatikan, dan status klien
    //    EdgeUpdate khusus Edge stable (GUID 56EB18F8) dihapus.
    //    GUID WebView2 berbeda dan tidak disentuh. Semua yang
    //    diubah dicatat ke log.
    let netralkan = ps(concat!(
        "foreach ($regKey in @('HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Microsoft Edge','HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Microsoft Edge')) { ",
        "if (Test-Path $regKey) { ",
        "New-ItemProperty -Path $regKey -Name SystemComponent -Value 0 -PropertyType DWord -Force -ErrorAction SilentlyContinue | Out-Null; ",
        "New-ItemProperty -Path $regKey -Name NoRemove -Value 0 -PropertyType DWord -Force -ErrorAction SilentlyContinue | Out-Null; ",
        "Write-Output ('Edge: entri Uninstall dinetralkan di ' + $regKey + '.') } ",
        "else { Write-Output ('Edge: entri Uninstall tidak ditemukan di ' + $regKey + '.') } }; ",
        "foreach ($regKey in @('HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\ClientState\\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}','HKLM:\\SOFTWARE\\Microsoft\\EdgeUpdate\\ClientState\\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}')) { ",
        "if (Test-Path $regKey) { Remove-Item -Path $regKey -Recurse -Force -ErrorAction SilentlyContinue; ",
        "Write-Output ('Edge: status klien EdgeUpdate untuk Edge dihapus di ' + $regKey + '.') } ",
        "else { Write-Output ('Edge: status klien EdgeUpdate untuk Edge tidak ditemukan di ' + $regKey + '.') } }"
    ));
    // 3. Uninstaller resmi dari folder versi tertinggi, kode keluar
    //    dicatat, satu kali percobaan ulang bila msedge.exe tersisa.
    //    Skrip keluar dengan kode 1 bila msedge.exe masih ada di
    //    akhir, supaya item ini jujur tercatat gagal, bukan berhasil.
    let uninstaller = ps(concat!(
        "$akar = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft\\Edge\\Application'; ",
        "$msedge = Join-Path $akar 'msedge.exe'; ",
        "function Cari-Setup { Get-ChildItem $akar -Directory -ErrorAction SilentlyContinue | ",
        "Where-Object { $_.Name -match '^\\d+(\\.\\d+)+$' -and (Test-Path (Join-Path $_.FullName 'Installer\\setup.exe')) } | ",
        "Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1 }; ",
        "function Matikan-Proses { foreach ($nama in @('msedge','msedgewebview2','MicrosoftEdgeUpdate')) { ",
        "Stop-Process -Name $nama -Force -ErrorAction SilentlyContinue } }; ",
        "foreach ($percobaan in 1..3) { ",
        "if (-not (Test-Path $msedge)) { Write-Output 'Edge: msedge.exe sudah tidak ada, uninstaller tidak perlu dijalankan.'; break }; ",
        "$folder = Cari-Setup; ",
        "if (-not $folder) { Write-Output 'Edge: folder versi dengan Installer\\setup.exe tidak ditemukan, uninstaller tidak bisa dijalankan.'; break }; ",
        "$setup = Join-Path $folder.FullName 'Installer\\setup.exe'; ",
        "Write-Output ('Edge: percobaan ' + $percobaan + ', memakai setup versi ' + $folder.Name + ' di ' + $setup + '.'); ",
        "Matikan-Proses; Start-Sleep -Milliseconds 500; ",
        "$argumen = if ($percobaan -eq 3) { '--uninstall --msedge --system-level --verbose-logging --force-uninstall' } else { '--uninstall --system-level --verbose-logging --force-uninstall' }; ",
        "if ($percobaan -eq 3) { Write-Output 'Edge: jalur cadangan, memakai varian argumen --msedge.' }; ",
        "$proses = Start-Process $setup -ArgumentList $argumen -Wait -PassThru; ",
        "$kode = $proses.ExitCode; if ($null -eq $kode) { $kode = 'tidak terbaca' }; ",
        "Write-Output ('Edge: setup.exe selesai dengan kode keluar ' + $kode + '.'); ",
        "if ($kode -eq 93) { Write-Output 'Edge: kode 93 berarti uninstaller menolak, biasanya kunci AllowUninstall belum terbuka atau Edge dianggap komponen sistem.' }; ",
        "Start-Sleep -Seconds 2; ",
        "if (-not (Test-Path $msedge)) { Write-Output 'Edge: msedge.exe sudah terhapus.'; break }; ",
        "Write-Output 'Edge: msedge.exe masih ada setelah percobaan ini.'; ",
        "if ($percobaan -lt 3) { Write-Output 'Edge: mematikan proses lagi lalu mencoba sekali lagi.' } }; ",
        // Jalur paksa terakhir: uninstaller resmi menolak terus
        // (kode 93 di tes Windows asli), jadi berkas Edge dan
        // EdgeUpdate dihapus langsung. Folder WebView2 dan Brave
        // tidak masuk daftar ini.
        "if (Test-Path $msedge) { ",
        "Write-Output 'Edge: uninstaller resmi menolak, jalur paksa dipakai untuk menghapus berkas Edge langsung.'; ",
        "Matikan-Proses; ",
        "foreach ($svcName in @('edgeupdate','edgeupdatem')) { ",
        "Stop-Service -Name $svcName -Force -ErrorAction SilentlyContinue; ",
        "& sc.exe delete $svcName | Out-Null; ",
        "Write-Output ('Edge: layanan update dihapus: ' + $svcName + '.') }; ",
        "$msFolder = Split-Path (Split-Path $akar -Parent) -Parent; ",
        "foreach ($folderPath in @((Join-Path $msFolder 'Edge'),(Join-Path $msFolder 'EdgeUpdate'),(Join-Path $msFolder 'EdgeCore'),(Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft\\Edge'))) { ",
        "if (Test-Path $folderPath) { ",
        "Write-Output ('Edge: mengambil alih kepemilikan folder ' + $folderPath + '.'); ",
        "& takeown.exe /F $folderPath /R /D Y | Out-Null; ",
        "& icacls.exe $folderPath /grant 'Administrators:F' /T /C /Q | Out-Null; ",
        "Remove-Item -Path $folderPath -Recurse -Force -ErrorAction SilentlyContinue; ",
        "if (Test-Path $folderPath) { Write-Output ('Edge: folder masih ada setelah jalur paksa: ' + $folderPath + '.') } ",
        "else { Write-Output ('Edge: folder dihapus: ' + $folderPath + '.') } } }; ",
        "foreach ($regKey in @('HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Microsoft Edge','HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Microsoft Edge','HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\ClientState\\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}','HKLM:\\SOFTWARE\\Microsoft\\EdgeUpdate\\ClientState\\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}','HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\msedge.exe','HKCU:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\msedge.exe')) { ",
        "if (Test-Path $regKey) { Remove-Item -Path $regKey -Recurse -Force -ErrorAction SilentlyContinue; ",
        "Write-Output ('Edge: entri registry dibersihkan: ' + $regKey + '.') } }; ",
        "foreach ($lnkPath in @(($env:PUBLIC + '\\Desktop\\Microsoft Edge.lnk'),($env:USERPROFILE + '\\Desktop\\Microsoft Edge.lnk'),($env:ProgramData + '\\Microsoft\\Windows\\Start Menu\\Programs\\Microsoft Edge.lnk'),($env:APPDATA + '\\Microsoft\\Windows\\Start Menu\\Programs\\Microsoft Edge.lnk'),($env:APPDATA + '\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar\\Microsoft Edge.lnk'))) { ",
        "if (Test-Path $lnkPath) { Remove-Item -Path $lnkPath -Force -ErrorAction SilentlyContinue; ",
        "Write-Output ('Edge: pintasan dihapus: ' + $lnkPath + '.') } }; ",
        "Get-ScheduledTask -TaskName 'MicrosoftEdgeUpdate*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue; ",
        "Write-Output 'Edge: jalur paksa selesai, verifikasi akhir msedge.exe.' }; ",
        "if (Test-Path $msedge) { Write-Output 'Edge: GAGAL, msedge.exe masih ada di akhir. Kirim log ini untuk ditelusuri.'; exit 1 }; ",
        "Write-Output 'Edge: selesai, msedge.exe tidak ditemukan lagi.' ",
        "# cek-berkas:C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe"
    ));
    // 4. Paket AppX Edge dari Store, untuk semua pengguna dan
    //    paket provisioned-nya, pola tahan error yang sama
    //    seperti bloatware lain.
    let appx = appx_commands(&["Microsoft.MicrosoftEdge.Stable"])
        .into_iter()
        .next()
        .unwrap();
    // Layanan bisa sudah terhapus jalur paksa, jadi langkah
    // terakhir ini tidak boleh tercatat gagal karenanya.
    let layanan_akhir = |svc: &str| {
        ps(&format!(
            "if (Get-Service -Name {svc} -ErrorAction SilentlyContinue) {{ & sc.exe config {svc} start= disabled | Out-Null; Write-Output 'Edge: layanan {svc} dinonaktifkan.' }} else {{ Write-Output 'Edge: layanan {svc} sudah tidak ada, dilewati.' }}"
        ))
    };
    vec![
        matikan_dulu,
        netralkan,
        uninstaller,
        appx,
        ps("Get-ScheduledTask -TaskName 'MicrosoftEdgeUpdate*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue; Write-Output 'Edge: scheduled task MicrosoftEdgeUpdate dibersihkan.'"),
        layanan_akhir("edgeupdate"),
        layanan_akhir("edgeupdatem"),
    ]
}

/// Perintah menghapus WebView2 Runtime. Terpisah dari Edge karena
/// banyak aplikasi bergantung padanya.
pub fn webview2_commands() -> Vec<String> {
    let mut commands = Vec::new();
    if let Some(matikan) = perintah_matikan_proses("WebView2 Runtime", &["msedgewebview2"]) {
        commands.push(matikan);
    }
    commands.push(ps(
        "$akar = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft\\EdgeWebView\\Application'; $folder = Get-ChildItem $akar -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^\\d+(\\.\\d+)+$' -and (Test-Path (Join-Path $_.FullName 'Installer\\setup.exe')) } | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1; if ($folder) { $setup = Join-Path $folder.FullName 'Installer\\setup.exe'; Write-Output ('WebView2: memakai setup versi ' + $folder.Name + ' di ' + $setup + '.'); $proses = Start-Process $setup -ArgumentList '--uninstall --msedgewebview --system-level --force-uninstall' -Wait -PassThru; Write-Output ('WebView2: setup.exe selesai dengan kode keluar ' + $proses.ExitCode + '.') } else { Write-Output 'WebView2: folder versi dengan Installer\\setup.exe tidak ditemukan.' } # cek-berkas:C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application",
    ));
    commands
}

fn disable_service(service: &str) -> Vec<String> {
    vec![
        ps(&format!(
            "Stop-Service -Name {} -Force -ErrorAction SilentlyContinue",
            service
        )),
        format!("sc.exe config {} start= disabled", service),
        // Cadangan registry: sebagian layanan, misalnya DoSvc,
        // menolak sc.exe config. Start=4 berarti disabled. Hanya
        // ditulis bila kunci layanannya memang ada, dan lewat
        // PowerShell supaya tidak ikut terbaca deteksi status.
        ps(&format!(
            "$kunci = 'HKLM:\\SYSTEM\\CurrentControlSet\\Services\\{}'; \
             if (Test-Path $kunci) {{ Set-ItemProperty -Path $kunci -Name Start -Value 4 -ErrorAction SilentlyContinue; \
             Write-Output 'Layanan {} dinonaktifkan lewat registry (Start=4).' }} \
             else {{ Write-Output 'Kunci registry layanan {} tidak ditemukan, dilewati.' }}",
            service, service, service
        )),
    ]
}

pub fn catalog() -> Vec<Action> {
    let mut v: Vec<Action> = Vec::new();

    // ---------- Bloatware ----------
    // Semua manual: tidak ada yang tercentang saat aplikasi dibuka,
    // badge tier yang menjadi panduan rekomendasi.
    v.push(appx(
        "candy-crush",
        "Candy Crush Saga",
        &["king.com.CandyCrushSaga"],
        Risk::Aman,
    ));
    v.push(appx(
        "candy-soda",
        "Candy Crush Soda Saga",
        &["king.com.CandyCrushSodaSaga"],
        Risk::Aman,
    ));
    v.push(appx(
        "bubble-witch",
        "Bubble Witch 3 Saga",
        &["king.com.BubbleWitch3Saga"],
        Risk::Aman,
    ));
    v.push(appx(
        "spotify-stub",
        "Spotify (bawaan)",
        &["SpotifyAB.SpotifyMusic"],
        Risk::Aman,
    ));
    v.push(appx("tiktok", "TikTok (bawaan)", &["TikTok"], Risk::Aman));
    v.push(appx(
        "clipchamp",
        "Clipchamp",
        &["Clipchamp.Clipchamp"],
        Risk::Aman,
    ));
    v.push(appx(
        "teams-consumer",
        "Microsoft Teams versi konsumen",
        &["MicrosoftTeams", "MSTeams"],
        Risk::Aman,
    ));
    v.push(appx(
        "solitaire",
        "Solitaire Collection",
        &["Microsoft.MicrosoftSolitaireCollection"],
        Risk::Aman,
    ));
    v.push(appx(
        "bing-news",
        "Bing News",
        &["Microsoft.BingNews"],
        Risk::Aman,
    ));
    v.push(appx(
        "bing-weather",
        "Bing Weather",
        &["Microsoft.BingWeather"],
        Risk::Aman,
    ));
    v.push(appx(
        "get-help",
        "Get Help",
        &["Microsoft.GetHelp"],
        Risk::Aman,
    ));
    v.push(appx(
        "tips",
        "Tips dan Get Started",
        &["Microsoft.Getstarted"],
        Risk::Aman,
    ));
    v.push(appx(
        "office-hub",
        "Office Hub",
        &["Microsoft.MicrosoftOfficeHub"],
        Risk::Aman,
    ));
    v.push(appx("people", "People", &["Microsoft.People"], Risk::Aman));
    v.push(appx("skype", "Skype", &["Microsoft.SkypeApp"], Risk::Aman));
    v.push(appx(
        "maps",
        "Windows Maps",
        &["Microsoft.WindowsMaps"],
        Risk::Aman,
    ));
    v.push(appx(
        "movies-tv",
        "Movies and TV",
        &["Microsoft.ZuneVideo"],
        Risk::Aman,
    ));
    v.push(appx(
        "groove",
        "Groove Music",
        &["Microsoft.ZuneMusic"],
        Risk::Aman,
    ));
    v.push(appx(
        "widgets",
        "Widgets dan Web Experience",
        &["MicrosoftWindows.Client.WebExperience"],
        Risk::Aman,
    ));
    v.push(appx(
        "copilot-app",
        "Aplikasi Copilot",
        &["Microsoft.Copilot", "Microsoft.Windows.Copilot"],
        Risk::Aman,
    ));
    v.push(appx(
        "dev-home",
        "Dev Home",
        &["Microsoft.Windows.DevHome"],
        Risk::Aman,
    ));
    v.push(appx(
        "feedback-hub",
        "Feedback Hub",
        &["Microsoft.WindowsFeedbackHub"],
        Risk::Aman,
    ));
    v.push(appx(
        "paint-3d",
        "Paint 3D",
        &["Microsoft.MSPaint"],
        Risk::Aman,
    ));
    v.push(appx(
        "viewer-3d",
        "3D Viewer",
        &["Microsoft.Microsoft3DViewer"],
        Risk::Aman,
    ));
    v.push(appx(
        "mixed-reality",
        "Mixed Reality Portal",
        &["Microsoft.MixedReality.Portal"],
        Risk::Aman,
    ));
    v.push(appx(
        "cortana-app",
        "Cortana",
        &["Microsoft.549981C3F5F10"],
        Risk::Aman,
    ));
    v.push(appx(
        "outlook-new",
        "Outlook baru",
        &["Microsoft.OutlookForWindows"],
        Risk::Aman,
    ));
    v.push(appx(
        "power-automate",
        "Power Automate",
        &["Microsoft.PowerAutomateDesktop"],
        Risk::Aman,
    ));
    v.push(appx(
        "quick-assist",
        "Quick Assist",
        &["MicrosoftCorporationII.QuickAssist"],
        Risk::Aman,
    ));
    // Opsional: hanya bila pengguna memang tidak membutuhkannya.
    v.push(appx(
        "xbox-app",
        "Xbox Gaming App",
        &["Microsoft.GamingApp"],
        Risk::Opsional,
    ));
    v.push(appx(
        "xbox-overlay",
        "Xbox Game Bar dan overlay",
        &["Microsoft.XboxGamingOverlay", "Microsoft.XboxGameOverlay"],
        Risk::Opsional,
    ));
    v.push(appx(
        "phone-link",
        "Phone Link",
        &["Microsoft.YourPhone"],
        Risk::Opsional,
    ));
    v.push(appx(
        "onenote",
        "OneNote (bawaan)",
        &["Microsoft.Office.OneNote"],
        Risk::Opsional,
    ));
    v.push(appx(
        "todo",
        "Microsoft To Do",
        &["Microsoft.Todos"],
        Risk::Opsional,
    ));
    v.push(appx(
        "sound-recorder",
        "Sound Recorder",
        &[
            "Microsoft.WindowsSoundRecorder",
            "Microsoft.WindowsVoiceRecorder",
        ],
        Risk::Opsional,
    ));
    v.push(appx(
        "sticky-notes",
        "Sticky Notes",
        &["Microsoft.MicrosoftStickyNotes"],
        Risk::Opsional,
    ));
    v.push(appx(
        "alarms-clock",
        "Alarms and Clock",
        &["Microsoft.WindowsAlarms"],
        Risk::Opsional,
    ));
    v.push(appx(
        "camera",
        "Windows Camera",
        &["Microsoft.WindowsCamera"],
        Risk::Opsional,
    ));
    v.push(appx(
        "paint-new",
        "Paint",
        &["Microsoft.Paint"],
        Risk::Opsional,
    ));
    // Edge: hati-hati, manual saja.
    v.push(simple(
        "microsoft-edge",
        Category::Bloatware,
        "Hapus Microsoft Edge",
        "Menghapus Microsoft Edge beserta layanan update-nya. Peringatan: sebagian fitur Windows bisa terganggu atau beralih ke cadangan, misalnya Widgets, Search highlights, dan pembuka PDF bawaan. Windows Update juga bisa memasang Edge lagi. Pastikan Brave sudah terpasang dulu lewat tab Download Brave sebelum menghapus Edge. WebView2 Runtime tidak ikut dihapus.",
        Risk::HatiHati,
        true,
        false,
        edge_commands(),
    ));
    v.push(simple(
        "webview2",
        Category::Bloatware,
        "Hapus WebView2 Runtime",
        "Menghapus Microsoft Edge WebView2 Runtime. Peringatan: banyak aplikasi memakai WebView2 untuk menampilkan konten web di dalam aplikasi, aplikasi itu bisa error atau tidak bisa dibuka. Hanya hapus bila yakin tidak ada aplikasi yang membutuhkannya. Ini terpisah dari penghapusan Edge.",
        Risk::HatiHati,
        true,
        false,
        webview2_commands(),
    ));

    // ---------- Aplikasi pihak ketiga (sponsor, tidak pernah otomatis) ----------
    // Kategori ini juga manual penuh. Pengguna memilih sendiri.
    for (id, nama, pola) in [
        ("netflix", "Netflix (sponsor)", &["Netflix"][..]),
        ("disney", "Disney+ (sponsor)", &["Disney"][..]),
        (
            "prime-video",
            "Amazon Prime Video (sponsor)",
            &["PrimeVideo"][..],
        ),
        ("linkedin", "LinkedIn (sponsor)", &["LinkedIn"][..]),
        ("facebook", "Facebook (sponsor)", &["Facebook.Facebook"][..]),
        ("instagram", "Instagram (sponsor)", &["Instagram"][..]),
        (
            "messenger",
            "Messenger (sponsor)",
            &["Facebook.Messenger"][..],
        ),
        ("whatsapp", "WhatsApp (bawaan)", &["WhatsApp"][..]),
        ("iheart", "iHeartRadio (sponsor)", &["iHeartRadio"][..]),
        ("plex", "Plex (sponsor)", &["Plex"][..]),
        ("hulu", "Hulu (sponsor)", &["Hulu"][..]),
        ("pandora", "Pandora (sponsor)", &["Pandora"][..]),
        ("twitter", "X atau Twitter (sponsor)", &["Twitter"][..]),
        ("booking", "Booking.com (sponsor)", &["Booking"][..]),
        ("amazon-app", "Amazon (sponsor)", &["Amazon.com.Amazon"][..]),
    ] {
        let mut a = appx(id, nama, pola, Risk::Aman);
        a.category = Category::PihakKetiga;
        if id == "whatsapp" || id == "plex" {
            a.risk = Risk::Opsional;
            a.tier = Tier::Opsional;
        }
        v.push(a);
    }

    // ---------- Privasi dan Telemetri ----------
    v.push(simple(
        "diagtrack",
        Category::Privasi,
        "Matikan layanan telemetri DiagTrack",
        "Menghentikan dan menonaktifkan layanan Connected User Experiences and Telemetry.",
        Risk::Aman,
        true,
        false,
        disable_service("DiagTrack"),
    ));
    v.push(simple(
        "dmwappush",
        Category::Privasi,
        "Matikan layanan dmwappushservice",
        "Menghentikan dan menonaktifkan layanan push pesan WAP yang dipakai telemetri.",
        Risk::Aman,
        true,
        false,
        disable_service("dmwappushservice"),
    ));
    v.push(simple(
        "allow-telemetry", Category::Privasi,
        "Telemetri ke tingkat minimum",
        "Mengatur AllowTelemetry ke 0 lewat kebijakan, tingkat terendah yang diizinkan edisi Windows ini.",
        Risk::Aman, true, false,
        vec![
            reg_dword(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0),
            reg_dword(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection", "AllowTelemetry", 0),
        ],
    ));
    v.push(simple(
        "advertising-id",
        Category::Privasi,
        "Matikan ID iklan",
        "Aplikasi tidak lagi memakai ID iklan untuk iklan yang dipersonalisasi.",
        Risk::Aman,
        true,
        false,
        vec![reg_dword(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            "Enabled",
            0,
        )],
    ));
    v.push(simple(
        "activity-history",
        Category::Privasi,
        "Matikan riwayat aktivitas",
        "Windows berhenti menerbitkan dan mengunggah riwayat aktivitas pengguna.",
        Risk::Aman,
        true,
        false,
        vec![
            reg_dword(
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System",
                "PublishUserActivities",
                0,
            ),
            reg_dword(
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System",
                "UploadUserActivities",
                0,
            ),
            reg_dword(
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System",
                "EnableActivityFeed",
                0,
            ),
        ],
    ));
    v.push(simple(
        "app-launch-tracking",
        Category::Privasi,
        "Matikan pelacakan peluncuran aplikasi",
        "Windows berhenti mencatat aplikasi yang sering dibuka untuk saran di Start.",
        Risk::Aman,
        true,
        false,
        vec![reg_dword(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            "Start_TrackProgs",
            0,
        )],
    ));
    v.push(simple(
        "tailored-experiences",
        Category::Privasi,
        "Matikan pengalaman yang disesuaikan",
        "Saran dan tips berbasis data diagnostik dimatikan.",
        Risk::Aman,
        true,
        false,
        vec![
            reg_dword(
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy",
                "TailoredExperiencesWithDiagnosticDataEnabled",
                0,
            ),
            reg_dword(
                r"HKCU\Software\Policies\Microsoft\Windows\CloudContent",
                "DisableTailoredExperiencesWithDiagnosticData",
                1,
            ),
        ],
    ));
    v.push(simple(
        "copilot-off",
        Category::Privasi,
        "Matikan Copilot",
        "Copilot dimatikan lewat kebijakan dan tombolnya disembunyikan dari taskbar.",
        Risk::Aman,
        true,
        false,
        vec![
            reg_dword(
                r"HKCU\Software\Policies\Microsoft\Windows\WindowsCopilot",
                "TurnOffWindowsCopilot",
                1,
            ),
            reg_dword(
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot",
                "TurnOffWindowsCopilot",
                1,
            ),
            reg_dword(
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "ShowCopilotButton",
                0,
            ),
        ],
    ));
    v.push(simple(
        "recall-off", Category::Privasi,
        "Matikan Recall",
        "Analisis data AI untuk Recall dimatikan lewat kebijakan dan fitur opsionalnya dinonaktifkan. Khusus Windows 11.",
        Risk::Aman, true, true,
        vec![
            reg_dword(r"HKCU\Software\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1),
            reg_dword(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1),
            ps("Disable-WindowsOptionalFeature -Online -FeatureName Recall -NoRestart -ErrorAction SilentlyContinue | Out-Null"),
        ],
    ));
    v.push(simple(
        "cortana-off",
        Category::Privasi,
        "Matikan Cortana",
        "Cortana dimatikan lewat kebijakan Windows Search.",
        Risk::Aman,
        true,
        false,
        vec![reg_dword(
            r"HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search",
            "AllowCortana",
            0,
        )],
    ));
    v.push(simple(
        "bing-search-off",
        Category::Privasi,
        "Matikan pencarian web Bing di Start",
        "Pencarian di menu Start hanya mencari file dan aplikasi lokal, tanpa hasil web Bing.",
        Risk::Aman,
        true,
        false,
        vec![
            reg_dword(
                r"HKCU\Software\Policies\Microsoft\Windows\Explorer",
                "DisableSearchBoxSuggestions",
                1,
            ),
            reg_dword(
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search",
                "BingSearchEnabled",
                0,
            ),
        ],
    ));
    v.push(simple(
        "consumer-features", Category::Privasi,
        "Matikan fitur konsumen dan aplikasi saran",
        "Mencegah aplikasi sponsor dan saran terpasang sendiri lagi setelah dibersihkan. Ini pasangan penting untuk pembersihan bloatware.",
        Risk::Aman, true, false,
        vec![
            reg_dword(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", 1),
            reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0),
            reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 0),
            reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", 0),
            reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353698Enabled", 0),
            reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SilentInstalledAppsEnabled", 0),
        ],
    ));

    v.push(simple(
        "game-dvr", Category::Privasi,
        "Matikan perekaman latar Game DVR",
        "Perekaman latar untuk Game Bar dimatikan, mengurangi beban CPU dan disk di laptop dual core. Efek visual Windows tidak diubah.",
        Risk::Aman, true, false,
        vec![
            reg_dword(r"HKCU\System\GameConfigStore", "GameDVR_Enabled", 0),
            reg_dword(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", 0),
        ],
    ));
    v.push(simple(
        "background-apps", Category::Privasi,
        "Matikan aplikasi berjalan di latar",
        "Aplikasi Store tidak berjalan di latar belakang. Peringatan: notifikasi dari aplikasi tersebut bisa berhenti.",
        Risk::Opsional, true, false,
        vec![reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1)],
    ));

    // ---------- Layanan ----------
    v.push(simple(
        "sysmain", Category::Layanan,
        "Matikan SysMain",
        "Layanan prefetch SysMain dimatikan. Di SSD modern manfaatnya kecil dan kadang membebani disk.",
        Risk::Aman, true, false,
        disable_service("SysMain"),
    ));
    v.push(simple(
        "fax",
        Category::Layanan,
        "Matikan layanan Fax",
        "Layanan faks dimatikan, hampir tidak pernah dipakai.",
        Risk::Aman,
        true,
        false,
        disable_service("Fax"),
    ));
    v.push(simple(
        "remote-registry",
        Category::Layanan,
        "Matikan Remote Registry",
        "Akses registry dari jarak jauh dimatikan, lebih aman.",
        Risk::Aman,
        true,
        false,
        disable_service("RemoteRegistry"),
    ));
    let mut xbox_cmds = Vec::new();
    for s in [
        "XblAuthManager",
        "XblGameSave",
        "XboxGipSvc",
        "XboxNetApiSvc",
    ] {
        xbox_cmds.extend(disable_service(s));
    }
    v.push(simple(
        "xbox-services", Category::Layanan,
        "Matikan layanan Xbox",
        "Empat layanan Xbox dimatikan. Game dari Microsoft Store yang butuh Xbox Live bisa terganggu.",
        Risk::Opsional, true, false,
        xbox_cmds,
    ));
    v.push(simple(
        "spooler", Category::Layanan,
        "Matikan Print Spooler",
        "Hanya bila kamu tidak punya printer sama sekali. Tanpa layanan ini, mencetak tidak bisa sama sekali.",
        Risk::HatiHati, true, false,
        disable_service("Spooler"),
    ));
    v.push(simple(
        "wsearch",
        Category::Layanan,
        "Matikan pengindeksan Windows Search",
        "Pencarian file jadi lebih lambat, tapi beban disk dan CPU di latar belakang berkurang.",
        Risk::Opsional,
        true,
        false,
        disable_service("WSearch"),
    ));

    v.push(simple(
        "wer", Category::Layanan,
        "Matikan Windows Error Reporting",
        "Layanan pelaporan error di latar belakang dimatikan, mengurangi proses latar di laptop RAM terbatas.",
        Risk::Aman, true, false,
        disable_service("WerSvc"),
    ));
    v.push(simple(
        "dosvc", Category::Layanan,
        "Matikan Delivery Optimization",
        "Berbagi update antar PC di jaringan dimatikan, mengurangi pemakaian jaringan dan disk di latar.",
        Risk::Opsional, true, false,
        disable_service("DoSvc"),
    ));

    // ---------- Tweak Explorer ----------
    v.push(simple(
        "show-extensions",
        Category::Explorer,
        "Tampilkan ekstensi file",
        "Ekstensi seperti .exe, .pdf, dan .docx selalu terlihat di Explorer.",
        Risk::Aman,
        true,
        false,
        vec![reg_dword(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            "HideFileExt",
            0,
        )],
    ));
    v.push(simple(
        "classic-menu", Category::Explorer,
        "Menu klik kanan klasik",
        "Klik kanan langsung menampilkan menu lengkap gaya Windows 10, tanpa klik tambahan. Khusus Windows 11.",
        Risk::Aman, true, true,
        vec![r#"reg.exe add "HKCU\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32" /ve /t REG_SZ /d "" /f"#.to_string()],
    ));
    v.push(simple(
        "end-task",
        Category::Explorer,
        "End Task dari klik kanan taskbar",
        "Klik kanan ikon aplikasi di taskbar menampilkan opsi End Task. Khusus Windows 11.",
        Risk::Aman,
        true,
        true,
        vec![reg_dword(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\TaskbarDeveloperSettings",
            "TaskbarEndTask",
            1,
        )],
    ));
    v.push(simple(
        "widgets-taskbar", Category::Explorer,
        "Sembunyikan Widgets dan berita di taskbar",
        "Widgets dan berita di taskbar dimatikan lewat kebijakan AllowNewsAndInterests, cara utama yang berlaku di Windows 10 dan 11.",
        Risk::Aman, true, false,
        vec![
            reg_dword(r"HKLM\SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", 0),
            // TaskbarDa dilindungi di sebagian Windows 10 (Access
            // is denied di run nyata), jadi best-effort saja:
            // kegagalannya tidak membuat item ini gagal.
            best_effort(
                "reg.exe add 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced' /v TaskbarDa /t REG_DWORD /d 0 /f",
                "Catatan: nilai TaskbarDa ditolak Windows, dilewati karena kebijakan AllowNewsAndInterests sudah diterapkan.",
            ),
        ],
    ));
    v.push(simple(
        "taskbar-left",
        Category::Explorer,
        "Ikon taskbar rata kiri",
        "Ikon taskbar pindah ke kiri seperti Windows 10. Khusus Windows 11.",
        Risk::Opsional,
        true,
        true,
        vec![reg_dword(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            "TaskbarAl",
            0,
        )],
    ));
    v.push(simple(
        "numlock", Category::Explorer,
        "NumLock menyala saat masuk Windows",
        "Tombol NumLock otomatis aktif setiap kali masuk ke Windows.",
        Risk::Opsional, true, false,
        vec![r#"reg.exe add "HKCU\Control Panel\Keyboard" /v InitialKeyboardIndicators /t REG_SZ /d 2 /f"#.to_string()],
    ));

    v
}

// ---------- Windows Update ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateMode {
    /// Bawaan Windows, driver ikut otomatis.
    Normal,
    /// Update jalan, driver tidak otomatis, upgrade besar bebas.
    RecommendedHalf,
    /// Update keamanan/kualitas jalan, driver tidak otomatis,
    /// upgrade besar diblokir.
    RecommendedFull,
    /// Tanpa update otomatis: kebijakan NoAutoUpdate, driver dan
    /// upgrade besar diblokir, Store tidak auto-download, tetapi
    /// layanan update tetap hidup untuk cek manual.
    NoAutoUpdate,
    /// Windows Update mati total, bisa dibalikkan ke Normal.
    FullyOff,
}

impl UpdateMode {
    pub fn label(self) -> &'static str {
        match self {
            UpdateMode::Normal => "Normal",
            UpdateMode::RecommendedHalf => t("Recommended Half", "Rekomendasi Half"),
            UpdateMode::RecommendedFull => t("Recommended Full", "Rekomendasi Full"),
            UpdateMode::NoAutoUpdate => t("No Auto Update", "Tanpa Update Otomatis"),
            UpdateMode::FullyOff => t("Fully Off", "Full mati"),
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            UpdateMode::Normal => t("Windows defaults. Updates and drivers download automatically, major upgrades are free. Applying this removes every Windows Update policy this app set.", "Bawaan Windows. Update dan driver terunduh otomatis, upgrade besar bebas. Menerapkan mode ini menghapus semua kebijakan Windows Update yang dipasang aplikasi ini."),
            UpdateMode::RecommendedHalf => t("Windows updates still run, but drivers are not downloaded automatically. Major upgrades stay free. Install drivers manually from the Driver module.", "Update Windows tetap jalan, tapi driver tidak terunduh otomatis. Upgrade besar tetap bebas. Pasang driver manual dari modul Driver."),
            UpdateMode::RecommendedFull => t("Security and quality updates still run, drivers are not downloaded automatically, and major upgrades such as Windows 10 to 11 are blocked by locking the target version. Install drivers manually from the Driver module.", "Update keamanan dan kualitas tetap jalan, driver tidak terunduh otomatis, dan upgrade besar seperti Windows 10 ke 11 diblokir dengan mengunci versi target. Pasang driver manual dari modul Driver."),
            UpdateMode::NoAutoUpdate => t("Nothing updates automatically: Windows Update automatic updates are off by policy, drivers and major upgrades are blocked, and Microsoft Store apps do not auto-download. Update services stay alive, so you can still check manually in Settings. Warning, security patches only arrive when you check yourself. Fully reversible by applying Normal.", "Tidak ada yang terupdate otomatis: update otomatis Windows Update dimatikan lewat kebijakan, driver dan upgrade besar diblokir, dan aplikasi Microsoft Store tidak terunduh otomatis. Layanan update tetap hidup, jadi kamu tetap bisa cek manual di Settings. Perhatian, patch keamanan hanya datang kalau kamu cek sendiri. Bisa dibalikkan penuh dengan menerapkan Normal."),
            UpdateMode::FullyOff => t("Windows Update is fully off: update services disabled and automatic updates turned off through policy. Warning, no updates means no security patches. Fully reversible by applying Normal.", "Windows Update mati total: layanan update dinonaktifkan dan update otomatis dimatikan lewat kebijakan. Perhatian, tanpa update berarti tidak ada patch keamanan. Bisa dibalikkan penuh dengan menerapkan Normal."),
        }
    }
    pub fn all() -> [UpdateMode; 5] {
        [
            UpdateMode::Normal,
            UpdateMode::RecommendedHalf,
            UpdateMode::RecommendedFull,
            UpdateMode::NoAutoUpdate,
            UpdateMode::FullyOff,
        ]
    }
}

const AU_KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
pub const WU_KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const DRIVER_SEARCH_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\DriverSearching";
pub const STORE_KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore";

fn remove_policy_value(value: &str) -> String {
    remove_value_ps(
        r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU",
        value,
    )
}

fn remove_value_ps(path: &str, value: &str) -> String {
    // Cek keberadaan dulu: menghapus nilai yang memang belum ada
    // membuat PowerShell keluar dengan kode bukan 0 dan item
    // tercatat gagal, padahal keadaan akhirnya sudah benar.
    ps(&format!(
        "$ada = Get-ItemProperty -Path '{}' -Name {} -ErrorAction SilentlyContinue; \
         if ($null -ne $ada) {{ Remove-ItemProperty -Path '{}' -Name {} -ErrorAction SilentlyContinue; \
         Write-Output 'Nilai {} dihapus.' }} \
         else {{ Write-Output 'Nilai {} memang tidak ada, dilewati.' }}",
        path, value, path, value, value, value
    ))
}

/// Versi Windows yang sedang terpasang, untuk mengunci upgrade besar.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowsVersion {
    /// "Windows 10" atau "Windows 11".
    pub product: String,
    /// Misalnya "22H2" atau "23H2".
    pub display: String,
    pub build: u32,
}

impl WindowsVersion {
    pub fn label(&self) -> String {
        format!("{} {}", self.product, self.display)
    }
}

/// Parse keluaran reg.exe query CurrentVersion.
pub fn parse_windows_version(teks: &str) -> Option<WindowsVersion> {
    let mut display: Option<String> = None;
    let mut build: Option<u32> = None;
    for baris in teks.lines() {
        let kolom: Vec<&str> = baris.split_whitespace().collect();
        if kolom.len() < 3 {
            continue;
        }
        match kolom[0] {
            "DisplayVersion" => display = Some(kolom[2..].join(" ")),
            "CurrentBuild" => build = kolom[2].parse().ok(),
            _ => {}
        }
    }
    let build = build?;
    // ProductName di Windows 11 sering masih tertulis Windows 10,
    // jadi produk ditentukan dari nomor build.
    let product = if build >= 22000 {
        "Windows 11"
    } else {
        "Windows 10"
    }
    .to_string();
    Some(WindowsVersion {
        product,
        display: display.unwrap_or_else(|| build.to_string()),
        build,
    })
}

/// Deteksi versi Windows terpasang. None di luar Windows.
pub fn detect_windows_version() -> Option<WindowsVersion> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("reg.exe")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        parse_windows_version(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn reg_sz(key: &str, value: &str, data: &str) -> String {
    format!(
        "reg.exe add \"{}\" /v {} /t REG_SZ /d \"{}\" /f",
        key, value, data
    )
}

fn layanan_update_hidup() -> Vec<String> {
    vec![
        "sc.exe config wuauserv start= demand".to_string(),
        "sc.exe config UsoSvc start= auto".to_string(),
        best_effort(
            "sc.exe config WaaSMedicSvc start= demand",
            "Catatan: WaaSMedicSvc menolak sc.exe karena dilindungi Windows, nilai Start di registry yang jadi penentu.",
        ),
        reg_dword(
            r"HKLM\SYSTEM\CurrentControlSet\Services\WaaSMedicSvc",
            "Start",
            3,
        ),
        remove_policy_value("NoAutoUpdate"),
        remove_policy_value("AUOptions"),
        remove_value_ps(
            r"HKLM:\SOFTWARE\Policies\Microsoft\WindowsStore",
            "AutoDownload",
        ),
    ]
}

fn lepas_kunci_upgrade() -> Vec<String> {
    let wu = r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
    vec![
        remove_value_ps(wu, "TargetReleaseVersion"),
        remove_value_ps(wu, "TargetReleaseVersionInfo"),
        remove_value_ps(wu, "ProductVersion"),
        remove_value_ps(wu, "DisableOSUpgrade"),
    ]
}

fn blokir_driver_wu() -> Vec<String> {
    vec![
        reg_dword(WU_KEY, "ExcludeWUDriversInQualityUpdate", 1),
        reg_dword(DRIVER_SEARCH_KEY, "SearchOrderConfig", 0),
    ]
}

fn kunci_upgrade_besar(versi: Option<&WindowsVersion>) -> Vec<String> {
    let mut cmds = Vec::new();
    match versi {
        Some(v) => {
            cmds.push(reg_dword(WU_KEY, "TargetReleaseVersion", 1));
            cmds.push(reg_sz(WU_KEY, "TargetReleaseVersionInfo", &v.display));
            cmds.push(reg_sz(WU_KEY, "ProductVersion", &v.product));
        }
        None => {
            cmds.push(ps("$cv = Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; $produk = if ([int]$cv.CurrentBuild -ge 22000) { 'Windows 11' } else { 'Windows 10' }; $wu = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate'; New-Item -Path $wu -Force | Out-Null; Set-ItemProperty -Path $wu -Name TargetReleaseVersion -Value 1; Set-ItemProperty -Path $wu -Name TargetReleaseVersionInfo -Value $cv.DisplayVersion; Set-ItemProperty -Path $wu -Name ProductVersion -Value $produk"));
        }
    }
    cmds.push(reg_dword(WU_KEY, "DisableOSUpgrade", 1));
    cmds
}

pub fn update_commands(mode: UpdateMode, versi: Option<&WindowsVersion>) -> Vec<String> {
    match mode {
        UpdateMode::Normal => {
            let mut cmds = layanan_update_hidup();
            cmds.extend(lepas_kunci_upgrade());
            cmds.push(remove_value_ps(
                r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
                "ExcludeWUDriversInQualityUpdate",
            ));
            cmds.push(remove_value_ps(
                r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DriverSearching",
                "SearchOrderConfig",
            ));
            cmds.push(ps(
                "Start-Service -Name wuauserv -ErrorAction SilentlyContinue",
            ));
            cmds
        }
        UpdateMode::RecommendedHalf => {
            let mut cmds = layanan_update_hidup();
            cmds.extend(lepas_kunci_upgrade());
            cmds.extend(blokir_driver_wu());
            cmds
        }
        UpdateMode::RecommendedFull => {
            let mut cmds = kunci_upgrade_besar(versi);
            cmds.extend(blokir_driver_wu());
            cmds.extend(layanan_update_hidup());
            cmds
        }
        UpdateMode::NoAutoUpdate => {
            let mut cmds = kunci_upgrade_besar(versi);
            cmds.extend(blokir_driver_wu());
            // Layanan tetap hidup (beda dari FullyOff); ini juga
            // membersihkan AUOptions. NoAutoUpdate dan kebijakan
            // Store dipasang sesudahnya supaya tidak ikut terhapus.
            cmds.extend(layanan_update_hidup());
            cmds.push(reg_dword(AU_KEY, "NoAutoUpdate", 1));
            cmds.push(reg_dword(STORE_KEY, "AutoDownload", 2));
            cmds
        }
        UpdateMode::FullyOff => {
            let mut cmds = Vec::new();
            for s in ["wuauserv", "UsoSvc", "WaaSMedicSvc"] {
                cmds.push(ps(&format!(
                    "Stop-Service -Name {} -Force -ErrorAction SilentlyContinue",
                    s
                )));
                if s == "WaaSMedicSvc" {
                    cmds.push(best_effort(
                        "sc.exe config WaaSMedicSvc start= disabled",
                        "Catatan: WaaSMedicSvc menolak sc.exe karena dilindungi Windows, nilai Start di registry yang jadi penentu.",
                    ));
                } else {
                    cmds.push(format!("sc.exe config {} start= disabled", s));
                }
            }
            cmds.push(reg_dword(
                r"HKLM\SYSTEM\CurrentControlSet\Services\WaaSMedicSvc",
                "Start",
                4,
            ));
            cmds.push(reg_dword(AU_KEY, "NoAutoUpdate", 1));
            cmds.push(reg_dword(AU_KEY, "AUOptions", 1));
            cmds
        }
    }
}

pub fn restore_point_command() -> String {
    ps("Enable-ComputerRestore -Drive $env:SystemDrive -ErrorAction SilentlyContinue; Checkpoint-Computer -Description 'Unbloat sebelum perubahan' -RestorePointType MODIFY_SETTINGS")
}

pub fn explorer_restart_command() -> String {
    "taskkill.exe /f /im explorer.exe & start explorer.exe".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn katalog_tidak_kosong_dan_id_unik() {
        let cat = catalog();
        assert!(cat.len() >= 40, "katalog terlalu kecil: {}", cat.len());
        let mut ids: Vec<&str> = cat.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), cat.len(), "ada id aksi yang duplikat");
    }

    #[test]
    fn tidak_ada_penghapusan_terlarang() {
        // Store, Defender, dan Terminal tidak boleh pernah dihapus.
        // Edge boleh, khusus lewat item Hati-hati manual di bawah.
        let terlarang = [
            "WindowsStore",
            "WindowsDefender",
            "WindowsTerminal",
            "Microsoft.WindowsStore",
        ];
        for a in catalog() {
            for c in &a.commands {
                for t in terlarang {
                    assert!(
                        !c.contains(t),
                        "aksi {} mengandung penghapusan terlarang {}",
                        a.id,
                        t
                    );
                }
            }
        }
    }

    #[test]
    fn edge_hati_hati_manual_saja() {
        let cat = catalog();
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        assert_eq!(edge.tier, Tier::HatiHati);
        let semua = edge.commands.join("\n");
        assert!(semua.contains("--force-uninstall"));
        assert!(semua.contains("edgeupdate"));
        assert!(semua.contains("MicrosoftEdgeUpdate"));
        // WebView2 tidak ikut terhapus bersama Edge.
        assert!(!semua.contains("EdgeWebView"));
        let webview = cat.iter().find(|a| a.id == "webview2").unwrap();
        assert_eq!(webview.tier, Tier::HatiHati);
    }

    #[test]
    fn edge_diperkeras_urutan_dan_log() {
        // Run nyata pertama gagal menghapus Edge, jadi urutannya
        // dikunci di sini: matikan proses dan layanan dulu, baru
        // uninstaller, lalu paket AppX, terakhir sisa cleanup.
        let cmds = edge_commands();
        assert_eq!(cmds.len(), 7);
        let semua = cmds.join("\n");
        let posisi = |pola: &str| {
            semua
                .find(pola)
                .unwrap_or_else(|| panic!("tidak ada: {}", pola))
        };
        // Proses dan layanan update dimatikan sebelum uninstaller.
        assert!(posisi("Stop-Process -Name $nama") < posisi("--force-uninstall"));
        assert!(
            posisi("foreach ($layanan in @('edgeupdate','edgeupdatem'))")
                < posisi("--force-uninstall")
        );
        for proses in ["'msedge'", "'msedgewebview2'", "'MicrosoftEdgeUpdate'"] {
            assert!(
                cmds[0].contains(proses),
                "proses {} tidak dimatikan",
                proses
            );
        }
        // Folder versi tertinggi yang berisi setup.exe, bukan asal
        // folder pertama.
        assert!(semua.contains("Sort-Object { [version]$_.Name } -Descending"));
        assert!(semua.contains("Installer\\setup.exe"));
        assert!(!semua.contains("Select-Object -First 1; if ($setup)"));
        // Kode keluar dicatat, ada percobaan ulang, dan kegagalan
        // jujur keluar dengan kode 1.
        assert!(semua.contains("-Wait -PassThru"));
        assert!(semua.contains("$proses.ExitCode"));
        assert!(semua.contains("foreach ($percobaan in 1..3)"));
        // Windows install ulang: setup.exe menolak kode 93 bila
        // AllowUninstall belum dibuka, jadi kunci itu ditulis
        // sebelum uninstaller dan varian --msedge jadi cadangan.
        assert!(posisi("AllowUninstall") < posisi("--force-uninstall"));
        assert!(semua.contains("WOW6432Node\\Microsoft\\EdgeUpdateDev"));
        assert!(semua.contains("'HKLM:\\SOFTWARE\\Microsoft\\EdgeUpdateDev'"));
        assert!(semua.contains("--uninstall --msedge --system-level"));
        assert!(semua.contains("kode 93 berarti uninstaller menolak"));
        assert!(semua.contains("exit 1"));
        // Tes Windows asli 12 Desember 2026: AllowUninstall saja
        // tidak cukup, kode 93 tetap muncul. Entri Uninstall dan
        // status klien EdgeUpdate dinetralkan sebelum uninstaller,
        // lalu jalur paksa menghapus berkas langsung bila setup
        // tetap menolak. WebView2 dan Brave tidak disentuh.
        assert!(posisi("entri Uninstall dinetralkan") < posisi("--force-uninstall"));
        assert!(posisi("ClientState") < posisi("--force-uninstall"));
        assert!(semua.contains("{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}"));
        assert!(posisi("--uninstall --msedge --system-level") < posisi("jalur paksa dipakai"));
        assert!(posisi("jalur paksa dipakai") < posisi("takeown.exe"));
        assert!(posisi("takeown.exe") < posisi("Remove-Item -Path $folderPath"));
        assert!(semua.contains("sc.exe delete $svcName"));
        assert!(semua.contains("App Paths"));
        assert!(!semua.contains("EdgeWebView"));
        assert!(!semua.contains("Brave"));
        // Skrip PowerShell bebas kutip ganda di dalamnya, kutip
        // pembungkus -Command hanya sepasang.
        for c in &cmds {
            if c.starts_with("powershell.exe") {
                assert_eq!(c.matches('"').count(), 2, "kutip ganda nyasar di: {}", c);
            }
        }
        // Bug variabel null dari log yang sama: penerjemah log
        // mengganti kata di dalam nama variabel lama sehingga
        // penugasan dan Test-Path beda nama. Nama baru aman dan
        // hasil terjemahan English tidak mengubah variabel.
        assert!(!semua.contains("kunciLayanan"));
        let english = crate::unbloat::lang::terjemahkan_log_bahasa(semua.clone(), true);
        assert!(english.contains("Test-Path $kunciSvc"), "{}", english);
        assert!(!english.contains("$kunciService"));
        // Setiap variabel yang dicek Test-Path harus ditugaskan
        // atau jadi variabel loop di skrip yang sama.
        for potong in semua.split("Test-Path $").skip(1) {
            let var: String = potong
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            assert!(
                semua.contains(&format!("${} =", var))
                    || semua.contains(&format!("foreach (${} in", var)),
                "variabel Test-Path ${} tidak pernah ditugaskan",
                var
            );
        }
        // Log per langkah berbahasa Indonesia supaya log berikutnya
        // konklusif.
        for baris in [
            "menghentikan proses dan layanan update sebelum uninstall",
            "memakai setup versi",
            "setup.exe selesai dengan kode keluar",
            "msedge.exe masih ada",
            "GAGAL, msedge.exe masih ada di akhir",
        ] {
            assert!(semua.contains(baris), "baris log hilang: {}", baris);
        }
        // Paket AppX Edge ikut dihapus, pola sama seperti bloatware.
        assert!(semua.contains("Get-AppxPackage -AllUsers *Microsoft.MicrosoftEdge.Stable*"));
        assert!(semua.contains("Remove-AppxPackage -Package $paket.PackageFullName -AllUsers"));
        assert!(semua.contains("Remove-AppxProvisionedPackage -Online"));
        assert!(posisi("Microsoft.MicrosoftEdge.Stable") > posisi("--force-uninstall"));
        // Cleanup lama tetap ada dan jalan setelah uninstaller.
        assert!(semua.contains("Unregister-ScheduledTask"));
        assert!(posisi("sc.exe config edgeupdate start= disabled") > posisi("--force-uninstall"));
        assert!(posisi("sc.exe config edgeupdatem start= disabled") > posisi("--force-uninstall"));
        // Penanda status tetap, WebView2 sebagai paket tidak disentuh.
        assert!(semua.contains(
            "# cek-berkas:C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe"
        ));
        assert!(!semua.contains("EdgeWebView"));
        assert!(!semua.contains("--msedgewebview"));
        // Skrip PowerShell tidak boleh mengandung tanda kutip ganda
        // di dalamnya, itu yang merusak quoting perintah.
        for c in cmds.iter().filter(|c| c.starts_with("powershell.exe")) {
            assert_eq!(c.matches('"').count(), 2, "kutip ganda nyasar di: {}", c);
        }
    }

    #[test]
    fn matikan_proses_dulu_sebelum_hapus_aplikasi() {
        let cat = catalog();
        // Aplikasi yang nama prosesnya dikenal: langkah matikan
        // proses adalah perintah pertama, sebelum paket dihapus.
        for (id, proses) in [
            ("spotify-stub", "'Spotify'"),
            ("clipchamp", "'Clipchamp'"),
            ("teams-consumer", "'ms-teams'"),
            ("widgets", "'WidgetService'"),
            ("whatsapp", "'WhatsApp'"),
            ("outlook-new", "'olk'"),
            ("webview2", "'msedgewebview2'"),
        ] {
            let a = cat.iter().find(|a| a.id == id).unwrap();
            assert!(
                a.commands[0].contains("Menghentikan proses"),
                "{} tidak mematikan proses dulu",
                id
            );
            assert!(a.commands[0].contains(proses), "{} prosesnya salah", id);
            assert!(a.commands[0].contains("Stop-Process"));
        }
        // Yang nama prosesnya tidak dikenal dilewati diam-diam,
        // tidak ditebak liar.
        let candy = cat.iter().find(|a| a.id == "candy-crush").unwrap();
        assert_eq!(candy.commands.len(), 1);
        assert!(candy.commands[0].contains("Remove-AppxPackage"));
        // Di semua item penghapusan aplikasi, langkah matikan
        // proses selalu mendahului penghapusan paketnya.
        for a in cat.iter().filter(|a| a.is_app_removal()) {
            let semua = a.commands.join("\n");
            if let (Some(matikan), Some(hapus)) =
                (semua.find("Stop-Process"), semua.find("Remove-AppxPackage"))
            {
                assert!(
                    matikan < hapus,
                    "{} menghapus sebelum mematikan proses",
                    a.id
                );
            }
        }
    }

    #[test]
    fn proses_terlindung_tidak_pernah_dimatikan() {
        // Penyaring umum membuang semua nama terlindung.
        assert!(perintah_matikan_proses(
            "Contoh",
            &["explorer", "csrss", "lsass", "svchost", "dwm", "services", "winlogon"]
        )
        .is_none());
        assert!(perintah_matikan_proses("Contoh", &["unbloat.exe", "brave"]).is_none());
        let campuran =
            perintah_matikan_proses("Contoh", &["explorer", "Spotify", "brave"]).unwrap();
        assert!(campuran.contains("'Spotify'"));
        assert!(!campuran.contains("'explorer'"));
        assert!(!campuran.contains("'brave'"));
        // Pemetaan katalog tidak ada yang menunjuk proses terlindung.
        for a in catalog() {
            for p in proses_aplikasi(a.id) {
                assert!(
                    !proses_terlindung(p),
                    "{} memetakan proses terlindung {}",
                    a.id,
                    p
                );
            }
        }
        assert!(proses_terlindung("Explorer.EXE"));
        assert!(proses_terlindung("unbloat"));
        assert!(!proses_terlindung("Spotify"));
    }

    #[test]
    fn temuan_log_nyata_031() {
        let cat = catalog();
        // 1. Path env dalam kutip tunggal tidak pernah mengembang
        //    di PowerShell, itu akar gagalnya Edge di run nyata.
        for a in &cat {
            for c in &a.commands {
                assert!(
                    !c.contains("'${env:"),
                    "aksi {} masih memakai path env kutip tunggal: {}",
                    a.id,
                    c
                );
            }
        }
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        assert!(edge
            .commands
            .join("\n")
            .contains("[Environment]::GetFolderPath('ProgramFilesX86')"));
        let webview = cat.iter().find(|a| a.id == "webview2").unwrap();
        assert!(webview
            .commands
            .join("\n")
            .contains("[Environment]::GetFolderPath('ProgramFilesX86')"));
        // 2. AppX tahan error DISM: try/catch, provisioned hanya
        //    bila ada, keberhasilan dari pengecekan ulang.
        let office = cat.iter().find(|a| a.id == "office-hub").unwrap();
        let perintah = office.commands.last().unwrap();
        assert!(perintah.contains(
            "foreach ($paket in @(Get-AppxPackage -AllUsers *Microsoft.MicrosoftOfficeHub*"
        ));
        assert!(perintah
            .contains("Remove-AppxProvisionedPackage -Online -PackageName $paket.PackageName"));
        assert!(
            perintah.contains("$sisa = @(Get-AppxPackage -AllUsers *Microsoft.MicrosoftOfficeHub*")
        );
        assert!(perintah.contains("sudah tidak ada"));
        assert!(perintah.contains("exit 1"));
        // 3. Widgets: kebijakan Dsh cara utama, TaskbarDa best-effort.
        let widgets = cat.iter().find(|a| a.id == "widgets-taskbar").unwrap();
        assert!(widgets.commands[0].contains("AllowNewsAndInterests"));
        assert!(widgets.commands[0].contains("Policies\\Microsoft\\Dsh"));
        assert!(widgets.commands[1].contains("TaskbarDa"));
        assert!(widgets.commands[1].contains("exit 0"));
        assert!(widgets.commands[1].contains("dilewati karena kebijakan"));
        // 4. WaaSMedicSvc best-effort di semua mode, registry tetap.
        for mode in UpdateMode::all() {
            let cmds = update_commands(mode, None).join("\n");
            assert!(cmds.contains("sc.exe config WaaSMedicSvc"), "{:?}", mode);
            assert!(
                cmds.contains("menolak sc.exe karena dilindungi"),
                "{:?}",
                mode
            );
            assert!(
                cmds.contains("Services\\WaaSMedicSvc\" /v Start"),
                "{:?}",
                mode
            );
        }
    }

    #[test]
    fn temuan_log_nyata_032() {
        let cat = catalog();
        // 1. Office Hub gagal di provisioned dan pesan errornya
        //    tertelan: sekarang setiap catch mencatat pesan
        //    exception asli, provisioned dihapus per PackageName
        //    eksplisit satu per satu, ada jalur cadangan dism.exe,
        //    dan paket terpasang dicoba per PackageFullName untuk
        //    semua pengguna lalu pengguna ini.
        let office = cat.iter().find(|a| a.id == "office-hub").unwrap();
        let perintah = office.commands.last().unwrap();
        assert!(perintah.contains("$_.Exception.Message"));
        assert!(perintah.contains("function Catat-Error"));
        assert!(perintah.contains(
            "Remove-AppxPackage -Package $paket.PackageFullName -AllUsers -ErrorAction Stop"
        ));
        assert!(perintah
            .contains("Remove-AppxPackage -Package $paket.PackageFullName -ErrorAction Stop"));
        assert!(perintah.contains("foreach ($paket in $prov)"));
        assert!(perintah
            .contains("Remove-AppxProvisionedPackage -Online -PackageName $paket.PackageName"));
        assert!(perintah.contains("dism.exe /Online /Remove-ProvisionedAppxPackage"));
        assert!(perintah.contains("'/PackageName:' + $paket.PackageName"));
        // Cek ulang membedakan paket terpasang dan provisioned,
        // dan hanya gagal bila paketnya benar-benar masih ada.
        assert!(perintah.contains("Paket terpasang Microsoft.MicrosoftOfficeHub masih ada:"));
        assert!(perintah.contains("Paket provisioned Microsoft.MicrosoftOfficeHub masih ada:"));
        assert!(perintah.contains("Paket Microsoft.MicrosoftOfficeHub sudah tidak ada."));
        // 2. Windows Camera kena 0x80070002: dicatat jelas dan
        //    hasil akhir ditentukan cek ulang, bukan errornya.
        let kamera = cat.iter().find(|a| a.id == "camera").unwrap();
        let perintah_kamera = kamera.commands.last().unwrap();
        assert!(perintah_kamera.contains("0x80070002"));
        assert!(perintah_kamera.contains("hasil akhir ditentukan cek ulang"));
        assert!(perintah_kamera.contains("sudah tidak ada"));
        // 3. Set-Service tidak menerima array nama di Windows
        //    PowerShell 5.1: tidak boleh ada pola itu di katalog,
        //    Edge memakai loop per layanan.
        for a in &cat {
            for c in &a.commands {
                assert!(
                    !c.contains("Set-Service -Name edgeupdate,"),
                    "aksi {} masih memakai Set-Service array: {}",
                    a.id,
                    c
                );
            }
        }
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        let semua_edge = edge.commands.join("\n");
        assert!(semua_edge.contains("foreach ($layanan in @('edgeupdate','edgeupdatem'))"));
        assert!(semua_edge.contains("Set-Service -Name $layanan -StartupType Disabled"));
        // Skrip AppX baru tetap bebas kutip ganda di dalamnya.
        for c in office
            .commands
            .iter()
            .filter(|c| c.starts_with("powershell.exe"))
        {
            assert_eq!(c.matches('"').count(), 2, "kutip ganda nyasar di: {}", c);
        }
    }

    #[test]
    fn nama_keluarga_dari_nama_paket_penuh() {
        // Kasus nyata Office Hub dari log run 0.3.2.
        assert_eq!(
            nama_keluarga_paket(
                "Microsoft.MicrosoftOfficeHub_2025.1022.313.0_neutral_~_8wekyb3d8bbwe"
            )
            .as_deref(),
            Some("Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe")
        );
        // Paket netral biasa.
        assert_eq!(
            nama_keluarga_paket("Microsoft.BingWeather_4.53.33420.0_neutral_~_8wekyb3d8bbwe")
                .as_deref(),
            Some("Microsoft.BingWeather_8wekyb3d8bbwe")
        );
        // Resource id kosong menghasilkan garis bawah ganda, nama
        // keluarga tetap segmen pertama dan terakhir.
        assert_eq!(
            nama_keluarga_paket("king.com.CandyCrushSaga_1.270.900.0_x86__kgqvnymyfvs32")
                .as_deref(),
            Some("king.com.CandyCrushSaga_kgqvnymyfvs32")
        );
        // Masukan tidak masuk akal tidak menghasilkan nama keluarga.
        assert_eq!(nama_keluarga_paket("TanpaGarisBawah"), None);
        assert_eq!(nama_keluarga_paket("_8wekyb3d8bbwe"), None);
        assert_eq!(nama_keluarga_paket("Microsoft.BingWeather_"), None);
        assert_eq!(nama_keluarga_paket(""), None);
    }

    #[test]
    fn temuan_log_nyata_033() {
        let cat = catalog();
        // Office Hub adalah paket provisioned hantu: entri
        // provisioned masih terdaftar tetapi berkas paketnya sudah
        // hilang, Remove-AppxProvisionedPackage gagal path tidak
        // ditemukan dan dism.exe selesai kode keluar 3. Jalur
        // pembersihan entri hantu harus ada di perintahnya.
        let office = cat.iter().find(|a| a.id == "office-hub").unwrap();
        let perintah = office.commands.last().unwrap();
        // Perintah DISM cadangan sintaksnya benar: /Online,
        // /Remove-ProvisionedAppxPackage, /PackageName:<nama penuh>.
        assert!(perintah.contains(
            "& dism.exe /Online /Remove-ProvisionedAppxPackage ('/PackageName:' + $paket.PackageName)"
        ));
        // Nama keluarga diturunkan dari nama paket penuh dengan
        // aturan yang sama seperti nama_keluarga_paket.
        assert!(perintah.contains("$bagian = $paket.PackageName -split '_'"));
        assert!(perintah.contains("$keluarga = $bagian[0] + '_' + $bagian[-1]"));
        // Kunci Deprovisioned ditulis di AppxAllUserStore dengan
        // nama keluarga, dan dicatat ke log.
        assert!(perintah.contains(
            "'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Appx\\AppxAllUserStore'"
        ));
        assert!(perintah.contains("$kunciDep = $akarReg + '\\Deprovisioned\\' + $keluarga"));
        assert!(perintah.contains("New-Item -Path $kunciDep -Force"));
        assert!(perintah.contains("kunci Deprovisioned ditulis untuk"));
        // Entri sisa persis milik paket itu dibersihkan dari
        // InboxApplications dan Staged, tidak menyentuh paket lain.
        assert!(perintah.contains("@('InboxApplications','Staged')"));
        assert!(
            perintah.contains("$kunciSisa = $akarReg + '\\' + $sub + '\\' + $paket.PackageName")
        );
        assert!(perintah.contains("Remove-Item -Path $kunciSisa -Recurse -Force"));
        // Keberhasilan hantu hanya bila kunci Deprovisioned
        // terverifikasi ada, dan catatan akhirnya jujur.
        assert!(
            perintah.contains("if (Test-Path $kunciDep) { $hantuBersih += $paket.PackageName }")
        );
        assert!(perintah.contains("$hantuBersih -notcontains $_.PackageName"));
        assert!(perintah.contains(
            "Entri provisioned yang tersisa hanya catatan registry tanpa berkas paket dan tidak bisa terpasang lagi karena kunci Deprovisioned sudah ditulis."
        ));
        // Paket terpasang yang masih ada tetap gagal.
        assert!(perintah.contains("Paket terpasang Microsoft.MicrosoftOfficeHub masih ada:"));
        assert!(perintah.contains("exit 1"));
        // Skrip tetap bebas kutip ganda di dalamnya.
        for c in office
            .commands
            .iter()
            .filter(|c| c.starts_with("powershell.exe"))
        {
            assert_eq!(c.matches('"').count(), 2, "kutip ganda nyasar di: {}", c);
        }
        // Jalur hantu berlaku generik: setiap perintah yang
        // menghapus paket provisioned juga membawa pembersihan
        // entri hantu, bukan hanya Office Hub.
        for a in &cat {
            for c in &a.commands {
                if c.contains("Remove-AppxProvisionedPackage -Online -PackageName") {
                    assert!(
                        c.contains("\\Deprovisioned\\"),
                        "aksi {} menghapus provisioned tanpa jalur hantu: {}",
                        a.id,
                        c
                    );
                    assert!(
                        c.contains("InboxApplications"),
                        "aksi {} tanpa pembersihan InboxApplications: {}",
                        a.id,
                        c
                    );
                }
            }
        }
    }

    #[test]
    fn perintah_appx_benar() {
        let cat = catalog();
        let candy = cat.iter().find(|a| a.id == "candy-crush").unwrap();
        assert_eq!(candy.commands.len(), 1);
        let c = &candy.commands[0];
        assert!(c.contains("Get-AppxPackage -AllUsers *king.com.CandyCrushSaga*"));
        assert!(c.contains("Remove-AppxPackage -Package $paket.PackageFullName -AllUsers"));
        assert!(c.contains("Remove-AppxProvisionedPackage -Online"));
    }

    #[test]
    fn panduan_tier_manual() {
        // Tidak ada preset dan tidak ada centang otomatis: badge
        // tier adalah satu-satunya panduan rekomendasi, pengguna
        // mencentang sendiri. Tier harus selalu terisi masuk akal.
        let cat = catalog();
        for tier in [
            Tier::Wajib,
            Tier::Disarankan,
            Tier::Opsional,
            Tier::HatiHati,
        ] {
            assert!(cat.iter().any(|a| a.tier == tier), "tier {:?} kosong", tier);
        }
        // Print Spooler hati-hati, Xbox opsional.
        let spooler = cat.iter().find(|a| a.id == "spooler").unwrap();
        assert_eq!(spooler.tier, Tier::HatiHati);
        assert_eq!(spooler.risk, Risk::HatiHati);
        let xbox = cat.iter().find(|a| a.id == "xbox-app").unwrap();
        assert_eq!(xbox.tier, Tier::Opsional);
    }

    #[test]
    fn perintah_update_per_mode() {
        // Normal melepas semua kebijakan kita dan menghidupkan layanan.
        let normal = update_commands(UpdateMode::Normal, None).join("\n");
        assert!(normal.contains("Remove-ItemProperty"));
        assert!(normal.contains("TargetReleaseVersion"));
        assert!(normal.contains("DisableOSUpgrade"));
        assert!(normal.contains("ExcludeWUDriversInQualityUpdate"));
        assert!(normal.contains("SearchOrderConfig"));
        assert!(normal.contains("sc.exe config UsoSvc start= auto"));
        assert!(!normal.contains("start= disabled"));

        // Half: driver diblokir, kunci upgrade dilepas.
        let half = update_commands(UpdateMode::RecommendedHalf, None).join("\n");
        assert!(half.contains("ExcludeWUDriversInQualityUpdate /t REG_DWORD /d 1"));
        assert!(half.contains("SearchOrderConfig"));
        assert!(half.contains("Remove-ItemProperty"));
        assert!(half.contains("TargetReleaseVersion"));
        assert!(!half.contains("TargetReleaseVersion /t REG_DWORD /d 1"));
        assert!(!half.contains("start= disabled"));

        // Full: kunci versi terdeteksi, DisableOSUpgrade, blokir driver.
        let versi = WindowsVersion {
            product: "Windows 10".to_string(),
            display: "22H2".to_string(),
            build: 19045,
        };
        let full = update_commands(UpdateMode::RecommendedFull, Some(&versi)).join("\n");
        assert!(full.contains("TargetReleaseVersion /t REG_DWORD /d 1"));
        assert!(full.contains("TargetReleaseVersionInfo /t REG_SZ /d \"22H2\""));
        assert!(full.contains("ProductVersion /t REG_SZ /d \"Windows 10\""));
        assert!(full.contains("DisableOSUpgrade /t REG_DWORD /d 1"));
        assert!(full.contains("ExcludeWUDriversInQualityUpdate"));
        assert!(full.contains("SearchOrderConfig"));
        assert!(!full.contains("start= disabled"));
        assert!(!full.contains("NoAutoUpdate /t"));
        // Full membersihkan kebijakan mode Tanpa Update Otomatis.
        assert!(full.contains("AutoDownload"));
        assert!(normal.contains("AutoDownload"));
        assert!(half.contains("AutoDownload"));

        // Tanpa Update Otomatis: kebijakan lengkap, layanan hidup.
        let noauto = update_commands(UpdateMode::NoAutoUpdate, Some(&versi)).join("\n");
        assert!(noauto.contains("NoAutoUpdate /t REG_DWORD /d 1"));
        assert!(noauto.contains("ExcludeWUDriversInQualityUpdate /t REG_DWORD /d 1"));
        assert!(noauto.contains("SearchOrderConfig"));
        assert!(noauto.contains("TargetReleaseVersion /t REG_DWORD /d 1"));
        assert!(noauto.contains("TargetReleaseVersionInfo"));
        assert!(noauto.contains("ProductVersion"));
        assert!(noauto.contains("DisableOSUpgrade /t REG_DWORD /d 1"));
        assert!(noauto.contains("WindowsStore"));
        assert!(noauto.contains("AutoDownload /t REG_DWORD /d 2"));
        assert!(!noauto.contains("start= disabled"));
        assert!(noauto.contains("sc.exe config UsoSvc start= auto"));

        // Fully Off: layanan mati dan kebijakan NoAutoUpdate.
        let off = update_commands(UpdateMode::FullyOff, None).join("\n");
        assert!(off.contains("sc.exe config wuauserv start= disabled"));
        assert!(off.contains("sc.exe config UsoSvc start= disabled"));
        assert!(off.contains("sc.exe config WaaSMedicSvc start= disabled"));
        assert!(off.contains("NoAutoUpdate"));
        assert!(off.contains("/d 1"));
    }

    #[test]
    fn parse_versi_windows() {
        let win10 = "    ProductName    REG_SZ    Windows 10 Pro\r\n    DisplayVersion    REG_SZ    22H2\r\n    CurrentBuild    REG_SZ    19045\r\n";
        let v = parse_windows_version(win10).unwrap();
        assert_eq!(v.product, "Windows 10");
        assert_eq!(v.display, "22H2");
        assert_eq!(v.label(), "Windows 10 22H2");
        // Windows 11: ProductName bisa masih Windows 10, build penentu.
        let win11 = "    ProductName    REG_SZ    Windows 10 Pro\r\n    DisplayVersion    REG_SZ    23H2\r\n    CurrentBuild    REG_SZ    22631\r\n";
        let v = parse_windows_version(win11).unwrap();
        assert_eq!(v.product, "Windows 11");
        assert_eq!(v.display, "23H2");
        assert!(parse_windows_version("kosong").is_none());
    }

    #[test]
    fn layanan_dan_nilai_registry_tahan_keadaan_awal() {
        // DoSvc menolak sc.exe config di run nyata, jadi ada
        // cadangan registry Start=4 yang hanya menulis bila
        // kunci layanannya ada.
        let cmds = disable_service("DoSvc");
        let semua = cmds.join("\n");
        assert!(semua.contains("sc.exe config DoSvc start= disabled"));
        assert!(semua.contains("CurrentControlSet\\Services\\DoSvc"));
        assert!(semua.contains("-Name Start -Value 4"));
        assert!(semua.contains("Test-Path $kunci"));
        // Nilai AU yang belum ada tidak boleh tercatat gagal:
        // keberadaannya dicek dulu sebelum dihapus.
        let hapus = remove_policy_value("NoAutoUpdate");
        assert!(hapus.contains("Get-ItemProperty"));
        assert!(hapus.contains("memang tidak ada, dilewati"));
        assert!(
            hapus.find("Get-ItemProperty").unwrap() < hapus.find("Remove-ItemProperty").unwrap()
        );
    }

    #[test]
    fn semua_aksi_punya_perintah() {
        for a in catalog() {
            assert!(!a.commands.is_empty(), "aksi {} tanpa perintah", a.id);
            assert!(!a.name.is_empty() && !a.desc.is_empty());
        }
    }

    #[test]
    fn tier_dan_pihak_ketiga() {
        let cat = catalog();
        let teams = cat.iter().find(|a| a.id == "teams-consumer").unwrap();
        assert_eq!(teams.tier, Tier::Wajib);
        let spooler = cat.iter().find(|a| a.id == "spooler").unwrap();
        assert_eq!(spooler.tier, Tier::HatiHati);
        // Pihak ketiga manual penuh seperti kategori lain.
        assert!(cat.iter().any(|a| a.category == Category::PihakKetiga));
        assert!(cat.iter().any(|a| a.id == "netflix"));
    }

    #[test]
    fn tombol_uninstall_hanya_untuk_penghapusan_aplikasi() {
        let cat = catalog();
        for a in &cat {
            let harapan = matches!(a.category, Category::Bloatware | Category::PihakKetiga);
            assert_eq!(a.is_app_removal(), harapan, "aksi {}", a.id);
        }
        // Edge dan aplikasi sponsor termasuk, tweak tidak.
        for id in [
            "microsoft-edge",
            "webview2",
            "candy-crush",
            "netflix",
            "whatsapp",
        ] {
            let a = cat.iter().find(|a| a.id == id).unwrap();
            assert!(a.is_app_removal(), "{}", id);
        }
        for id in [
            "diagtrack",
            "sysmain",
            "spooler",
            "show-extensions",
            "cortana-off",
        ] {
            let a = cat.iter().find(|a| a.id == id).unwrap();
            assert!(!a.is_app_removal(), "{}", id);
        }
    }

    #[test]
    fn nama_aplikasi_tanpa_awalan_hapus() {
        let cat = catalog();
        let candy = cat.iter().find(|a| a.id == "candy-crush").unwrap();
        assert_eq!(candy.nama_aplikasi(), "Candy Crush Saga");
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        assert_eq!(edge.nama_aplikasi(), "Microsoft Edge");
    }

    #[test]
    fn efek_visual_tidak_disentuh() {
        // Pengguna menegaskan efek visual jangan dimatikan.
        for a in catalog() {
            for c in &a.commands {
                let rendah = c.to_lowercase();
                assert!(!rendah.contains("visualfx"), "{}", a.id);
                assert!(!rendah.contains("enabletransparency"), "{}", a.id);
                assert!(!rendah.contains("taskbaranimations"), "{}", a.id);
                assert!(!rendah.contains("disableanimations"), "{}", a.id);
            }
        }
    }
}

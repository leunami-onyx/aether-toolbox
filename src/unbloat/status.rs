//! Deteksi status debloat: mana yang sudah didebloat, mana yang belum.
//!
//! Spesifikasi deteksi diturunkan dari perintah persis di katalog aksi,
//! jadi status selalu sejalan dengan yang akan dijalankan tombol Terapkan.
//! Klasifikasi adalah fungsi murni atas snapshot keadaan sistem, sehingga
//! bisa diuji dengan fixture tanpa Windows asli. Pemindaian di Windows
//! memakai panggilan batch: satu PowerShell untuk daftar AppX, satu untuk
//! paket provisioned, satu untuk semua layanan, satu untuk semua nilai
//! registry yang dibutuhkan. Ringan untuk laptop dual core.

use crate::unbloat::actions::{catalog, Action, UpdateMode};
use crate::unbloat::detect::DetectedApp;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemStatus {
    /// Keadaan target sudah tercapai.
    Sudah,
    /// Aplikasi masih terpasang, layanan masih aktif, atau tweak belum diterapkan.
    Belum,
    /// Aplikasi tidak ada sama sekali. Dianggap bersih.
    TidakTerpasang,
    /// Deteksi gagal atau bukan di Windows.
    TidakDiketahui,
}

impl ItemStatus {
    pub fn label(self) -> &'static str {
        match self {
            ItemStatus::Sudah => crate::unbloat::lang::t("Already debloated", "Sudah didebloat"),
            ItemStatus::Belum => crate::unbloat::lang::t("Not debloated yet", "Belum didebloat"),
            ItemStatus::TidakTerpasang => {
                crate::unbloat::lang::t("Not installed", "Tidak terpasang")
            }
            ItemStatus::TidakDiketahui => {
                crate::unbloat::lang::t("Status unknown", "Status tidak diketahui")
            }
        }
    }
    /// Sudah bersih, tidak perlu dipilih lagi.
    pub fn is_done(self) -> bool {
        matches!(self, ItemStatus::Sudah | ItemStatus::TidakTerpasang)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RegTarget {
    Dword(u32),
    Sz(String),
    /// Nilai harus ada, isinya apa pun (untuk menu klik kanan klasik).
    Ada,
}

#[derive(Clone, Debug)]
pub struct RegCheck {
    pub key: String,
    pub value: String,
    pub target: RegTarget,
}

/// Apa yang harus dicek untuk menentukan status satu aksi.
#[derive(Clone, Debug, Default)]
pub struct DetectSpec {
    pub appx_patterns: Vec<String>,
    pub services: Vec<String>,
    pub registry: Vec<RegCheck>,
    /// Berkas atau folder yang keberadaannya berarti belum didebloat,
    /// misalnya msedge.exe untuk Microsoft Edge.
    pub berkas: Vec<String>,
}

impl DetectSpec {
    pub fn is_empty(&self) -> bool {
        self.appx_patterns.is_empty()
            && self.services.is_empty()
            && self.registry.is_empty()
            && self.berkas.is_empty()
    }
}

/// Turunkan spesifikasi deteksi dari perintah katalog aksi.
/// Perintah yang dikenali: Get-AppxPackage *pola*, sc.exe config nama
/// start= disabled, dan reg.exe add. Perintah PowerShell lain (misalnya
/// Disable-WindowsOptionalFeature untuk Recall) tidak dicek sendiri,
/// bagian registry-nya yang menjadi penentu.
pub fn detect_spec(action: &Action) -> DetectSpec {
    let mut spec = DetectSpec::default();
    for cmd in &action.commands {
        if let Some(pola) = parse_appx_pattern(cmd) {
            if !spec.appx_patterns.contains(&pola) {
                spec.appx_patterns.push(pola);
            }
        }
        if let Some(layanan) = parse_sc_disabled(cmd) {
            if !spec.services.contains(&layanan) {
                spec.services.push(layanan);
            }
        }
        if let Some(cek) = parse_reg_add(cmd) {
            spec.registry.push(cek);
        }
        if let Some(path) = parse_berkas_marker(cmd) {
            if !spec.berkas.contains(&path) {
                spec.berkas.push(path);
            }
        }
    }
    spec
}

/// Penanda di akhir perintah PowerShell: "# cek-berkas:<path>".
fn parse_berkas_marker(cmd: &str) -> Option<String> {
    let awal = cmd.find("# cek-berkas:")? + "# cek-berkas:".len();
    let path = cmd[awal..].trim().trim_end_matches('"').trim();
    if path.is_empty() {
        None
    } else {
        Some(path.to_string())
    }
}

fn parse_appx_pattern(cmd: &str) -> Option<String> {
    let penanda = "Get-AppxPackage -AllUsers *";
    let awal = cmd.find(penanda)? + penanda.len();
    let sisa = &cmd[awal..];
    let akhir = sisa.find("* ")?;
    let pola = sisa[..akhir].trim();
    if pola.is_empty() {
        None
    } else {
        Some(pola.to_string())
    }
}

fn parse_sc_disabled(cmd: &str) -> Option<String> {
    let sisa = cmd.strip_prefix("sc.exe config ")?;
    let (nama, rest) = sisa.split_once(' ')?;
    if rest.trim() == "start= disabled" {
        Some(nama.to_string())
    } else {
        None
    }
}

fn parse_reg_add(cmd: &str) -> Option<RegCheck> {
    let sisa = cmd.strip_prefix("reg.exe add \"")?;
    let (key, rest) = sisa.split_once('"')?;
    let rest = rest.trim();
    if let Some(after_ve) = rest.strip_prefix("/ve") {
        // Nilai default, targetnya cukup ada.
        if after_ve.contains("REG_SZ") {
            return Some(RegCheck {
                key: key.to_string(),
                value: "(default)".to_string(),
                target: RegTarget::Ada,
            });
        }
        return None;
    }
    let after_v = rest.strip_prefix("/v ")?;
    let (value, rest) = after_v.split_once(' ')?;
    let rest = rest.trim();
    if let Some(after_t) = rest.strip_prefix("/t REG_DWORD /d ") {
        let angka = after_t.split_whitespace().next()?;
        return Some(RegCheck {
            key: key.to_string(),
            value: value.to_string(),
            target: RegTarget::Dword(angka.parse().ok()?),
        });
    }
    if let Some(after_t) = rest.strip_prefix("/t REG_SZ /d ") {
        let data = after_t.split_whitespace().next()?;
        return Some(RegCheck {
            key: key.to_string(),
            value: value.to_string(),
            target: RegTarget::Sz(data.trim_matches('"').to_string()),
        });
    }
    None
}

/// Snapshot keadaan sistem. None berarti bagian itu gagal dipindai.
#[derive(Clone, Debug, Default)]
pub struct SystemState {
    /// Nama paket AppX terpasang, huruf kecil semua.
    pub appx: Option<HashSet<String>>,
    /// Nama paket AppX provisioned, huruf kecil semua.
    pub provisioned: Option<HashSet<String>>,
    /// Nama keluarga paket di kunci registry Deprovisioned, huruf
    /// kecil semua. Paket yang ada di sini tidak akan dipasang
    /// Windows untuk pengguna baru, jadi entri provisioned hantu
    /// yang tersisa tidak lagi dihitung belum didebloat.
    pub deprovisioned: Option<HashSet<String>>,
    /// Nama layanan huruf kecil ke start mode huruf kecil (auto/manual/disabled).
    pub services: Option<HashMap<String, String>>,
    /// (key, value) ke isi nilai sebagai teks. None di dalam berarti
    /// key atau nilai tidak ada. Map luar None berarti pemindaian gagal.
    pub registry: Option<HashMap<(String, String), Option<String>>>,
    /// Nama paket AppX huruf kecil ke folder instalasinya, untuk ikon.
    pub appx_locations: HashMap<String, String>,
    /// Path berkas ke ada atau tidak. None berarti gagal dipindai.
    pub berkas: Option<HashMap<String, bool>>,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hasil {
    Lulus,
    Gagal,
    TidakAda,
    TidakTahu,
}

fn cek_appx(pola: &[String], state: &SystemState) -> Hasil {
    let Some(terpasang) = &state.appx else {
        return Hasil::TidakTahu;
    };
    let cocok = |daftar: &HashSet<String>| {
        pola.iter().any(|p| {
            let p = p.to_lowercase();
            daftar.iter().any(|nama| nama.contains(&p))
        })
    };
    if cocok(terpasang) {
        return Hasil::Gagal;
    }
    match &state.provisioned {
        Some(prov) if cocok(prov) => {
            // Entri provisioned hantu: paketnya sudah tidak
            // terpasang dan kunci Deprovisioned sudah ditulis,
            // jadi sisanya hanya catatan registry tanpa berkas
            // paket dan tidak bisa terpasang lagi untuk pengguna
            // baru. Itu bersih, bukan belum didebloat.
            match &state.deprovisioned {
                Some(dep) if cocok(dep) => Hasil::TidakAda,
                _ => Hasil::Gagal,
            }
        }
        // Provisioned tidak diketahui: aplikasi tidak terpasang, itu
        // cukup untuk dianggap bersih, catatan pemindaian menjelaskan
        // bila cek provisioned gagal.
        _ => Hasil::TidakAda,
    }
}

fn cek_layanan(services: &[String], state: &SystemState) -> Hasil {
    let Some(daftar) = &state.services else {
        return Hasil::TidakTahu;
    };
    for nama in services {
        match daftar.get(&nama.to_lowercase()) {
            // Layanan tidak ada berarti sudah bersih.
            None => {}
            Some(mode) if mode == "disabled" => {}
            Some(_) => return Hasil::Gagal,
        }
    }
    Hasil::Lulus
}

fn cek_registry(checks: &[RegCheck], state: &SystemState) -> Hasil {
    let Some(daftar) = &state.registry else {
        return Hasil::TidakTahu;
    };
    for cek in checks {
        let kunci = (cek.key.clone(), cek.value.clone());
        let Some(isi) = daftar.get(&kunci) else {
            // Pasangan ini tidak ikut dipindai, tidak bisa disimpulkan.
            return Hasil::TidakTahu;
        };
        let cocok = match (&cek.target, isi) {
            (RegTarget::Ada, Some(_)) => true,
            (RegTarget::Ada, None) => false,
            (RegTarget::Dword(target), Some(teks)) => teks
                .trim()
                .parse::<u32>()
                .map(|n| n == *target)
                .unwrap_or(false),
            (RegTarget::Sz(target), Some(teks)) => teks.trim() == target.as_str(),
            (_, None) => false,
        };
        if !cocok {
            return Hasil::Gagal;
        }
    }
    Hasil::Lulus
}

fn cek_berkas(paths: &[String], state: &SystemState) -> Hasil {
    let Some(daftar) = &state.berkas else {
        return Hasil::TidakTahu;
    };
    for path in paths {
        match daftar.get(path) {
            // Berkas masih ada berarti belum didebloat.
            Some(true) => return Hasil::Gagal,
            Some(false) => {}
            None => return Hasil::TidakTahu,
        }
    }
    // Semua berkas tidak ada: target tercapai.
    Hasil::Lulus
}

/// Semua path berkas yang perlu dicek keberadaannya.
pub fn berkas_paths() -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for action in catalog() {
        for path in detect_spec(&action).berkas {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

/// Parse baris "path TAB True/False" dari cek Test-Path.
pub fn parse_berkas(teks: &str) -> HashMap<String, bool> {
    let mut hasil = HashMap::new();
    for baris in teks.lines() {
        if let Some((path, nilai)) = baris.rsplit_once('\t') {
            let ada = nilai.trim().eq_ignore_ascii_case("true");
            hasil.insert(path.trim().to_string(), ada);
        }
    }
    hasil
}

/// Tentukan status satu aksi dari snapshot keadaan sistem.
pub fn classify(action: &Action, state: &SystemState) -> ItemStatus {
    let spec = detect_spec(action);
    if spec.is_empty() {
        return ItemStatus::TidakDiketahui;
    }
    let mut hasil: Vec<Hasil> = Vec::new();
    if !spec.appx_patterns.is_empty() {
        hasil.push(cek_appx(&spec.appx_patterns, state));
    }
    if !spec.services.is_empty() {
        hasil.push(cek_layanan(&spec.services, state));
    }
    if !spec.registry.is_empty() {
        hasil.push(cek_registry(&spec.registry, state));
    }
    if !spec.berkas.is_empty() {
        hasil.push(cek_berkas(&spec.berkas, state));
    }
    if hasil.contains(&Hasil::Gagal) {
        return ItemStatus::Belum;
    }
    if hasil.contains(&Hasil::TidakTahu) {
        return ItemStatus::TidakDiketahui;
    }
    if hasil.iter().all(|h| *h == Hasil::TidakAda) {
        return ItemStatus::TidakTerpasang;
    }
    ItemStatus::Sudah
}

/// Semua pasangan registry yang perlu dipindai, termasuk kebijakan
/// Windows Update untuk mendeteksi mode aktif.
pub fn registry_pairs() -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for action in catalog() {
        for cek in detect_spec(&action).registry {
            let pasangan = (cek.key, cek.value);
            if !pairs.contains(&pasangan) {
                pairs.push(pasangan);
            }
        }
    }
    for value in [
        "TargetReleaseVersion",
        "TargetReleaseVersionInfo",
        "ProductVersion",
        "ExcludeWUDriversInQualityUpdate",
        "DisableOSUpgrade",
    ] {
        let pasangan = (
            r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate".to_string(),
            value.to_string(),
        );
        if !pairs.contains(&pasangan) {
            pairs.push(pasangan);
        }
    }
    pairs.push((
        r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore".to_string(),
        "AutoDownload".to_string(),
    ));
    for value in ["NoAutoUpdate", "AUOptions"] {
        let pasangan = (
            r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU".to_string(),
            value.to_string(),
        );
        if !pairs.contains(&pasangan) {
            pairs.push(pasangan);
        }
    }
    pairs
}

fn nilai_wu(state: &SystemState, value: &str) -> Option<Option<String>> {
    let daftar = state.registry.as_ref()?;
    let kunci = (
        r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate".to_string(),
        value.to_string(),
    );
    daftar.get(&kunci).cloned()
}

/// Kunci upgrade besar aktif: TargetReleaseVersion = 1.
pub fn pin_upgrade_aktif(state: &SystemState) -> bool {
    matches!(nilai_wu(state, "TargetReleaseVersion"), Some(Some(ref t)) if t.trim() == "1")
}

/// Blokir driver lewat Windows Update aktif.
pub fn driver_diblokir(state: &SystemState) -> bool {
    matches!(nilai_wu(state, "ExcludeWUDriversInQualityUpdate"), Some(Some(ref t)) if t.trim() == "1")
}

/// Deteksi mode Windows Update yang sedang aktif dari snapshot.
/// None berarti kustom / tidak diketahui: registry tidak cocok
/// persis dengan satu mode pun, dan UI harus bilang begitu.
pub fn detect_update_mode(state: &SystemState) -> Option<UpdateMode> {
    let services = state.services.as_ref()?;
    let mode_layanan = |nama: &str| services.get(nama).map(|s| s.as_str());
    let reg = |key: &str, value: &str| -> Option<Option<u32>> {
        let daftar = state.registry.as_ref()?;
        let kunci = (key.to_string(), value.to_string());
        match daftar.get(&kunci) {
            Some(Some(teks)) => Some(teks.trim().parse().ok()),
            Some(None) => Some(None),
            None => None,
        }
    };
    let au_key = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
    let no_auto = reg(au_key, "NoAutoUpdate")?;
    let au_options = reg(au_key, "AUOptions")?;
    // Pasangan Store mungkin belum ada di snapshot lama; anggap
    // tidak terpasang, deteksi mode lain tetap jalan.
    let store_auto = reg(
        r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore",
        "AutoDownload",
    )
    .unwrap_or(None);
    let pin = pin_upgrade_aktif(state);
    let driver = driver_diblokir(state);
    let wua_mati = mode_layanan("wuauserv") == Some("disabled");
    if wua_mati && no_auto == Some(1) {
        return Some(UpdateMode::FullyOff);
    }
    // Tanpa Update Otomatis: layanan hidup, NoAutoUpdate=1,
    // pin upgrade + blokir driver, Store AutoDownload=2.
    if !wua_mati
        && no_auto == Some(1)
        && au_options.is_none()
        && pin
        && driver
        && store_auto == Some(2)
    {
        return Some(UpdateMode::NoAutoUpdate);
    }
    // Kebijakan AU/Store lain atau layanan mati tanpa
    // NoAutoUpdate: bukan salah satu mode kita.
    if wua_mati || no_auto.is_some() || au_options.is_some() || store_auto.is_some() {
        return None;
    }
    match (pin, driver) {
        (true, true) => Some(UpdateMode::RecommendedFull),
        (false, true) => Some(UpdateMode::RecommendedHalf),
        (false, false) => Some(UpdateMode::Normal),
        // Kunci upgrade tanpa blokir driver: kustom.
        (true, false) => None,
    }
}

/// Hitung (sudah bersih, total) dari daftar status.
pub fn summary<'a>(statuses: impl Iterator<Item = &'a ItemStatus>) -> (usize, usize) {
    let mut bersih = 0;
    let mut total = 0;
    for s in statuses {
        total += 1;
        if s.is_done() {
            bersih += 1;
        }
    }
    (bersih, total)
}

// ---------- Parsing keluaran pemindaian ----------

pub fn parse_appx_list(teks: &str) -> HashSet<String> {
    teks.lines()
        .map(|b| b.trim().to_lowercase())
        .filter(|b| !b.is_empty())
        .collect()
}

/// Parse baris "Nama TAB InstallLocation" dari Get-AppxPackage.
pub fn parse_appx_locations(teks: &str) -> (HashSet<String>, HashMap<String, String>) {
    let mut daftar = HashSet::new();
    let mut lokasi = HashMap::new();
    for baris in teks.lines() {
        let mut bagian = baris.splitn(2, '\t');
        let nama = bagian.next().unwrap_or("").trim().to_lowercase();
        if nama.is_empty() {
            continue;
        }
        daftar.insert(nama.clone());
        if let Some(folder) = bagian.next() {
            let folder = folder.trim();
            if !folder.is_empty() {
                lokasi.insert(nama, folder.to_string());
            }
        }
    }
    (daftar, lokasi)
}

/// Baris: Nama TAB StartMode TAB State.
pub fn parse_services(teks: &str) -> HashMap<String, String> {
    let mut hasil = HashMap::new();
    for baris in teks.lines() {
        let kolom: Vec<&str> = baris.split('\t').collect();
        if kolom.len() < 2 {
            continue;
        }
        let nama = kolom[0].trim().to_lowercase();
        let mode = kolom[1].trim().to_lowercase();
        if !nama.is_empty() && !mode.is_empty() {
            hasil.insert(nama, mode);
        }
    }
    hasil
}

/// Baris: Key TAB Value TAB Isi, atau Key TAB Value TAB <missing>.
pub fn parse_registry(teks: &str) -> HashMap<(String, String), Option<String>> {
    let mut hasil = HashMap::new();
    for baris in teks.lines() {
        let mut kolom = baris.splitn(3, '\t');
        let (Some(key), Some(value), Some(isi)) = (kolom.next(), kolom.next(), kolom.next()) else {
            continue;
        };
        let isi = if isi == "<missing>" {
            None
        } else {
            Some(isi.to_string())
        };
        hasil.insert((key.to_string(), value.to_string()), isi);
    }
    hasil
}

// ---------- Pemindaian ----------

pub struct ScanResult {
    pub statuses: HashMap<String, ItemStatus>,
    pub update_detected: Option<UpdateMode>,
    /// Hasil pindai ulang aplikasi pihak ketiga, bila diminta.
    pub detected: Option<Result<Vec<DetectedApp>, String>>,
    /// Folder instalasi paket AppX untuk ikon.
    pub appx_locations: HashMap<String, String>,
    /// Kunci upgrade besar dan blokir driver sudah aktif atau belum.
    pub pin_aktif: bool,
    pub driver_diblokir: bool,
    pub notes: Vec<String>,
}

#[cfg(windows)]
fn jalankan_powershell(script: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn registry_script(pairs: &[(String, String)]) -> String {
    let mut script = String::from("$pairs = @(");
    for (i, (key, value)) in pairs.iter().enumerate() {
        if i > 0 {
            script.push(',');
        }
        // HKLM\... menjadi HKLM:\... untuk provider registry PowerShell.
        let ps_key = match key.split_once('\\') {
            Some((hive, sisa)) => format!("{}:\\{}", hive, sisa),
            None => key.clone(),
        };
        script.push_str(&format!(
            "@('{}','{}')",
            ps_key.replace('\'', "''"),
            value.replace('\'', "''")
        ));
    }
    script.push_str(
        "); foreach ($p in $pairs) { $v = Get-ItemProperty -Path $p[0] -Name $p[1] -ErrorAction SilentlyContinue; if ($null -ne $v) { \"$($p[0])`t$($p[1])`t$($v.($p[1]))\" } else { \"$($p[0])`t$($p[1])`t<missing>\" } }",
    );
    script
}

/// Kunci registry dari hasil pindai memakai bentuk HKLM:\..., kembalikan
/// ke bentuk katalog HKLM\... supaya cocok saat klasifikasi.
#[cfg(windows)]
fn normalisasi_kunci_registry(
    mentah: HashMap<(String, String), Option<String>>,
) -> HashMap<(String, String), Option<String>> {
    mentah
        .into_iter()
        .map(|((key, value), isi)| {
            let key = match key.split_once(":\\") {
                Some((hive, sisa)) => format!("{}\\{}", hive, sisa),
                None => key,
            };
            ((key, value), isi)
        })
        .collect()
}

/// Pindai keadaan sistem. Panggil dari thread latar. Di luar Windows
/// semua status tidak diketahui.
pub fn scan_system(pindai_pihak_ketiga: bool) -> ScanResult {
    let mut state = SystemState::default();
    #[cfg(windows)]
    {
        // AppX terpasang: coba semua pengguna, jatuh ke pengguna saat
        // ini bila belum administrator.
        let semua = jalankan_powershell(
            "Get-AppxPackage -AllUsers | ForEach-Object { \"$($_.Name)`t$($_.InstallLocation)\" }",
        );
        match semua {
            Some(teks) if !teks.trim().is_empty() => {
                let (daftar, lokasi) = parse_appx_locations(&teks);
                state.appx = Some(daftar);
                state.appx_locations = lokasi;
            }
            _ => {
                match jalankan_powershell(
                    "Get-AppxPackage | ForEach-Object { \"$($_.Name)`t$($_.InstallLocation)\" }",
                ) {
                    Some(teks) => {
                        let (daftar, lokasi) = parse_appx_locations(&teks);
                        state.appx = Some(daftar);
                        state.appx_locations = lokasi;
                        state.notes.push(
                            "Daftar AppX hanya untuk pengguna saat ini karena belum administrator."
                                .to_string(),
                        );
                    }
                    None => state.notes.push(
                        "Pemindaian AppX gagal, status aplikasi tidak diketahui.".to_string(),
                    ),
                }
            }
        }
        match jalankan_powershell(
            "Get-AppxProvisionedPackage -Online | Select-Object -ExpandProperty DisplayName",
        ) {
            Some(teks) => state.provisioned = Some(parse_appx_list(&teks)),
            None => state.notes.push(
                "Cek paket provisioned gagal (butuh administrator), status aplikasi dinilai dari yang terpasang saja."
                    .to_string(),
            ),
        }
        // Kunci Deprovisioned: nama keluarga paket yang tidak akan
        // dipasang lagi untuk pengguna baru. Kunci yang belum ada
        // menghasilkan daftar kosong, bukan kegagalan pindai.
        match jalankan_powershell(
            "Get-ChildItem 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Appx\\AppxAllUserStore\\Deprovisioned' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty PSChildName",
        ) {
            Some(teks) => state.deprovisioned = Some(parse_appx_list(&teks)),
            None => state.deprovisioned = None,
        }
        match jalankan_powershell(
            "Get-CimInstance Win32_Service | ForEach-Object { \"$($_.Name)`t$($_.StartMode)`t$($_.State)\" }",
        ) {
            Some(teks) => state.services = Some(parse_services(&teks)),
            None => state
                .notes
                .push("Pemindaian layanan gagal, status layanan tidak diketahui.".to_string()),
        }
        let paths = berkas_paths();
        if !paths.is_empty() {
            let daftar = paths
                .iter()
                .map(|p| format!("'{}'", p.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(",");
            let skrip = format!(
                "@({}) | ForEach-Object {{ \"$_`t$(Test-Path $_)\" }}",
                daftar
            );
            match jalankan_powershell(&skrip) {
                Some(teks) => state.berkas = Some(parse_berkas(&teks)),
                None => state
                    .notes
                    .push("Cek berkas Edge gagal, statusnya tidak diketahui.".to_string()),
            }
        }
        let pairs = registry_pairs();
        match jalankan_powershell(&registry_script(&pairs)) {
            Some(teks) => {
                state.registry = Some(normalisasi_kunci_registry(parse_registry(&teks)));
            }
            None => state
                .notes
                .push("Pemindaian registry gagal, status tweak tidak diketahui.".to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        state.notes.push(
            "Status hanya bisa dipindai di Windows. Di mode uji ini semua status tidak diketahui."
                .to_string(),
        );
    }
    let statuses: HashMap<String, ItemStatus> = catalog()
        .iter()
        .map(|a| (a.id.to_string(), classify(a, &state)))
        .collect();
    let detected = if pindai_pihak_ketiga {
        Some(crate::unbloat::detect::scan_installed())
    } else {
        None
    };
    ScanResult {
        statuses,
        update_detected: detect_update_mode(&state),
        detected,
        appx_locations: state.appx_locations.clone(),
        pin_aktif: pin_upgrade_aktif(&state),
        driver_diblokir: driver_diblokir(&state),
        notes: state.notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unbloat::actions::Category;

    fn aksi(id: &str) -> Action {
        catalog().into_iter().find(|a| a.id == id).unwrap()
    }

    #[test]
    fn semua_aksi_punya_spesifikasi_deteksi() {
        for a in catalog() {
            assert!(
                !detect_spec(&a).is_empty(),
                "aksi {} tidak punya spesifikasi deteksi",
                a.id
            );
        }
    }

    #[test]
    fn parse_perintah_katalog() {
        let candy = detect_spec(&aksi("candy-crush"));
        assert_eq!(
            candy.appx_patterns,
            vec!["king.com.CandyCrushSaga".to_string()]
        );

        let sysmain = detect_spec(&aksi("sysmain"));
        assert_eq!(sysmain.services, vec!["SysMain".to_string()]);

        let xbox = detect_spec(&aksi("xbox-services"));
        assert_eq!(xbox.services.len(), 4);

        let ekstensi = detect_spec(&aksi("show-extensions"));
        assert_eq!(ekstensi.registry.len(), 1);
        assert_eq!(ekstensi.registry[0].value, "HideFileExt");
        assert_eq!(ekstensi.registry[0].target, RegTarget::Dword(0));

        let menu = detect_spec(&aksi("classic-menu"));
        assert_eq!(menu.registry[0].value, "(default)");
        assert_eq!(menu.registry[0].target, RegTarget::Ada);

        let numlock = detect_spec(&aksi("numlock"));
        assert_eq!(numlock.registry[0].target, RegTarget::Sz("2".to_string()));
    }

    #[test]
    fn parse_daftar_appx() {
        let daftar = parse_appx_list("king.com.CandyCrushSaga\r\nMicrosoft.BingNews\r\n\r\n");
        assert!(daftar.contains("king.com.candycrushsaga"));
        assert_eq!(daftar.len(), 2);
    }

    #[test]
    fn parse_layanan_dan_registry() {
        let layanan =
            parse_services("SysMain\tDisabled\tStopped\nwuauserv\tManual\tStopped\nBarisRusak\n");
        assert_eq!(layanan.get("sysmain").unwrap(), "disabled");
        assert_eq!(layanan.get("wuauserv").unwrap(), "manual");
        assert_eq!(layanan.len(), 2);

        let reg = parse_registry(
            "HKCU\\Software\\X\tEnabled\t0\nHKCU\\Software\\Y\tHilang\t<missing>\nHKCU\\Software\\Z\t(default)\t\n",
        );
        assert_eq!(
            reg.get(&("HKCU\\Software\\X".to_string(), "Enabled".to_string())),
            Some(&Some("0".to_string()))
        );
        assert_eq!(
            reg.get(&("HKCU\\Software\\Y".to_string(), "Hilang".to_string())),
            Some(&None)
        );
        assert_eq!(
            reg.get(&("HKCU\\Software\\Z".to_string(), "(default)".to_string())),
            Some(&Some(String::new()))
        );
    }

    fn state_contoh() -> SystemState {
        let mut state = SystemState::default();
        state.appx = Some(parse_appx_list(
            "king.com.CandyCrushSaga\nMicrosoft.BingNews\n",
        ));
        state.provisioned = Some(parse_appx_list("Microsoft.BingWeather\n"));
        state.services = Some(parse_services(
            "SysMain\tDisabled\tStopped\nDiagTrack\tAuto\tRunning\nwuauserv\tDisabled\tStopped\nUsoSvc\tDisabled\tStopped\nWaaSMedicSvc\tDisabled\tStopped\n",
        ));
        let mut reg = HashMap::new();
        reg.insert(
            (
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                "HideFileExt".to_string(),
            ),
            Some("0".to_string()),
        );
        reg.insert(
            (
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU".to_string(),
                "NoAutoUpdate".to_string(),
            ),
            Some("1".to_string()),
        );
        reg.insert(
            (
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU".to_string(),
                "AUOptions".to_string(),
            ),
            Some("1".to_string()),
        );
        state.registry = Some(reg);
        state
    }

    #[test]
    fn klasifikasi_status() {
        let state = state_contoh();
        // Masih terpasang.
        assert_eq!(classify(&aksi("candy-crush"), &state), ItemStatus::Belum);
        // Tidak terpasang tapi masih provisioned.
        assert_eq!(classify(&aksi("bing-weather"), &state), ItemStatus::Belum);
        // Tidak ada sama sekali.
        assert_eq!(
            classify(&aksi("clipchamp"), &state),
            ItemStatus::TidakTerpasang
        );
        // Layanan sudah nonaktif.
        assert_eq!(classify(&aksi("sysmain"), &state), ItemStatus::Sudah);
        // Layanan masih jalan.
        assert_eq!(classify(&aksi("diagtrack"), &state), ItemStatus::Belum);
        // Registry sudah sesuai target.
        assert_eq!(
            classify(&aksi("show-extensions"), &state),
            ItemStatus::Sudah
        );
        // Registry belum dipindai untuk aksi ini.
        assert_eq!(
            classify(&aksi("advertising-id"), &state),
            ItemStatus::TidakDiketahui
        );
    }

    #[test]
    fn klasifikasi_tanpa_data_tidak_diketahui() {
        let state = SystemState::default();
        assert_eq!(
            classify(&aksi("candy-crush"), &state),
            ItemStatus::TidakDiketahui
        );
        assert_eq!(
            classify(&aksi("sysmain"), &state),
            ItemStatus::TidakDiketahui
        );
        assert_eq!(
            classify(&aksi("show-extensions"), &state),
            ItemStatus::TidakDiketahui
        );
    }

    #[test]
    fn klasifikasi_provisioned_hantu() {
        // Kasus nyata Office Hub: paket terpasang sudah hilang,
        // entri provisioned masih terdaftar sebagai hantu, tetapi
        // kunci Deprovisioned sudah ditulis. Statusnya bersih,
        // bukan belum didebloat selamanya.
        let mut state = SystemState::default();
        state.appx = Some(parse_appx_list("Microsoft.BingNews\n"));
        state.provisioned = Some(parse_appx_list("Microsoft.MicrosoftOfficeHub\n"));
        state.deprovisioned = Some(parse_appx_list(
            "Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe\n",
        ));
        assert_eq!(
            classify(&aksi("office-hub"), &state),
            ItemStatus::TidakTerpasang
        );
        // Tanpa kunci Deprovisioned, entri provisioned yang sama
        // tetap belum didebloat.
        state.deprovisioned = Some(HashSet::new());
        assert_eq!(classify(&aksi("office-hub"), &state), ItemStatus::Belum);
        // Pindaian Deprovisioned gagal: perilaku lama dipertahankan.
        state.deprovisioned = None;
        assert_eq!(classify(&aksi("office-hub"), &state), ItemStatus::Belum);
        // Paket yang masih terpasang tetap belum, walau kunci
        // Deprovisioned ada.
        state.appx = Some(parse_appx_list("Microsoft.MicrosoftOfficeHub\n"));
        state.deprovisioned = Some(parse_appx_list(
            "Microsoft.MicrosoftOfficeHub_8wekyb3d8bbwe\n",
        ));
        assert_eq!(classify(&aksi("office-hub"), &state), ItemStatus::Belum);
    }

    #[test]
    fn deteksi_mode_update() {
        // Snapshot contoh: wuauserv mati + NoAutoUpdate = Fully Off.
        let state = state_contoh();
        assert_eq!(detect_update_mode(&state), Some(UpdateMode::FullyOff));

        let wu = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
        let au = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
        let buat = |pin: Option<&str>, driver: Option<&str>, au_opt: Option<&str>| {
            let mut st = SystemState::default();
            st.services = Some(parse_services(
                "wuauserv\tManual\tStopped\nUsoSvc\tAuto\tRunning\n",
            ));
            let mut reg = HashMap::new();
            reg.insert((au.to_string(), "NoAutoUpdate".to_string()), None);
            reg.insert(
                (au.to_string(), "AUOptions".to_string()),
                au_opt.map(|v| v.to_string()),
            );
            reg.insert(
                (wu.to_string(), "TargetReleaseVersion".to_string()),
                pin.map(|v| v.to_string()),
            );
            reg.insert(
                (
                    wu.to_string(),
                    "ExcludeWUDriversInQualityUpdate".to_string(),
                ),
                driver.map(|v| v.to_string()),
            );
            st.registry = Some(reg);
            st
        };
        assert_eq!(
            detect_update_mode(&buat(Some("1"), Some("1"), None)),
            Some(UpdateMode::RecommendedFull)
        );
        assert_eq!(
            detect_update_mode(&buat(None, Some("1"), None)),
            Some(UpdateMode::RecommendedHalf)
        );
        assert_eq!(
            detect_update_mode(&buat(None, None, None)),
            Some(UpdateMode::Normal)
        );
        // Pin tanpa blokir driver dan AUOptions manual: kustom.
        assert_eq!(detect_update_mode(&buat(Some("1"), None, None)), None);
        assert_eq!(detect_update_mode(&buat(None, None, Some("3"))), None);
        // Tanpa Update Otomatis terdeteksi persis, dan kombinasi
        // setengah jadi tetap kustom.
        let mut noauto = buat(Some("1"), Some("1"), None);
        if let Some(reg) = noauto.registry.as_mut() {
            reg.insert(
                (au.to_string(), "NoAutoUpdate".to_string()),
                Some("1".to_string()),
            );
            reg.insert(
                (
                    r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore".to_string(),
                    "AutoDownload".to_string(),
                ),
                Some("2".to_string()),
            );
        }
        assert_eq!(detect_update_mode(&noauto), Some(UpdateMode::NoAutoUpdate));
        let mut setengah = buat(Some("1"), Some("1"), None);
        if let Some(reg) = setengah.registry.as_mut() {
            reg.insert(
                (au.to_string(), "NoAutoUpdate".to_string()),
                Some("1".to_string()),
            );
        }
        assert_eq!(detect_update_mode(&setengah), None);
        assert!(pin_upgrade_aktif(&buat(Some("1"), Some("1"), None)));
        assert!(driver_diblokir(&buat(None, Some("1"), None)));
        assert_eq!(detect_update_mode(&SystemState::default()), None);
    }

    #[test]
    fn ringkasan_status() {
        let daftar = [
            ItemStatus::Sudah,
            ItemStatus::TidakTerpasang,
            ItemStatus::Belum,
            ItemStatus::TidakDiketahui,
        ];
        assert_eq!(summary(daftar.iter()), (2, 4));
    }
    #[test]
    fn deteksi_edge_dari_berkas() {
        let cat = catalog();
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        let spec = detect_spec(edge);
        assert_eq!(spec.berkas.len(), 1);
        assert!(spec.berkas[0].ends_with("msedge.exe"));
        // Paket AppX Edge juga ikut jadi penentu status sejak 0.3.1.
        assert_eq!(spec.appx_patterns, vec!["Microsoft.MicrosoftEdge.Stable"]);
        let mut state = SystemState::default();
        // Layanan update sudah tidak ada, paket AppX juga bersih.
        state.services = Some(HashMap::new());
        state.appx = Some(HashSet::new());
        state.provisioned = Some(HashSet::new());
        // Berkas belum dipindai: tidak diketahui.
        assert_eq!(classify(edge, &state), ItemStatus::TidakDiketahui);
        // msedge.exe masih ada: belum didebloat.
        let mut berkas = HashMap::new();
        berkas.insert(spec.berkas[0].clone(), true);
        state.berkas = Some(berkas);
        assert_eq!(classify(edge, &state), ItemStatus::Belum);
        // Berkas hilang: sudah didebloat.
        let mut berkas = HashMap::new();
        berkas.insert(spec.berkas[0].clone(), false);
        state.berkas = Some(berkas);
        assert_eq!(classify(edge, &state), ItemStatus::Sudah);
        // Parse keluaran Test-Path.
        let parsed = parse_berkas("C:\\Edge\\msedge.exe\tTrue\r\nC:\\Lain\tFalse\r\n");
        assert_eq!(parsed.get("C:\\Edge\\msedge.exe"), Some(&true));
        assert_eq!(parsed.get("C:\\Lain"), Some(&false));
    }

    #[test]
    fn parse_lokasi_appx() {
        let (daftar, lokasi) = parse_appx_locations(
            "Microsoft.BingNews\tC:\\Program Files\\WindowsApps\\Microsoft.BingNews_1\r\nking.com.CandyCrushSaga\t\r\n",
        );
        assert!(daftar.contains("microsoft.bingnews"));
        assert!(daftar.contains("king.com.candycrushsaga"));
        assert_eq!(
            lokasi.get("microsoft.bingnews").map(|s| s.as_str()),
            Some("C:\\Program Files\\WindowsApps\\Microsoft.BingNews_1")
        );
        assert!(!lokasi.contains_key("king.com.candycrushsaga"));
    }

    #[test]
    fn parse_tema_sistem() {
        let terang = "    AppsUseLightTheme    REG_DWORD    0x1\r\n";
        let gelap = "    AppsUseLightTheme    REG_DWORD    0x0\r\n";
        assert_eq!(parse_apps_use_light_theme(terang), Some(true));
        assert_eq!(parse_apps_use_light_theme(gelap), Some(false));
        assert_eq!(parse_apps_use_light_theme("tidak ada"), None);
    }
}

/// Parse keluaran reg.exe query AppsUseLightTheme: 1 terang, 0 gelap.
pub fn parse_apps_use_light_theme(teks: &str) -> Option<bool> {
    for baris in teks.lines() {
        if baris.contains("AppsUseLightTheme") {
            let terakhir = baris.split_whitespace().last()?;
            // reg.exe menampilkan DWORD sebagai 0x1 atau 0x0.
            let angka = terakhir.trim_start_matches("0x");
            return u32::from_str_radix(angka, 16).ok().map(|n| n != 0);
        }
    }
    None
}

/// Tema aplikasi Windows saat ini. None di luar Windows atau gagal baca.
pub fn system_light_theme() -> Option<bool> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("reg.exe")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        return parse_apps_use_light_theme(&String::from_utf8_lossy(&out.stdout));
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Pola AppX sebuah aksi, untuk mencocokkan folder instalasi ikon.
pub fn appx_patterns(action: &Action) -> Vec<String> {
    detect_spec(action).appx_patterns
}

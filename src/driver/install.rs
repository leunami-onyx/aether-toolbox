//! Download dan clean install satu driver dari Microsoft Update
//! Catalog, atas perintah Imanuel 2026-12-20 (membalik keputusan
//! 0.3.3 yang hanya menampilkan tautan).
//!
//! Alur per driver, satu per satu, tidak massal:
//! unduh paket resmi katalog dan verifikasi SHA256-nya, expand CAB,
//! ekspor paket driver lama sebagai cadangan pemulihan, buat restore
//! point, uninstall device dan paket driver lama dari store, install
//! paket baru, lalu verifikasi versi terpasang. Sukses hanya bila
//! versi terverifikasi persis versi target; pnputil yang keluar 0
//! tidak pernah cukup, pelajaran dari verdict sukses palsu 0.3.1 dan
//! kasus Realtek yang paket barunya masuk store tetapi tidak terpasang
//! karena bukan peringkat tertinggi. Clean install menghapus pesaing
//! peringkat itu lebih dulu. Bila install gagal sesudah uninstall,
//! driver lama dipasang kembali dari cadangan ekspor dan hasilnya
//! dilaporkan jujur.

use crate::driver::model::{
    compare_versions, installed_version_unknown, normalize_hwid, pick_signed_driver, Device,
    DeviceStatus, SignedDriver,
};
use std::cmp::Ordering;

/// Kelas device yang uninstall-nya bisa memutus layar, jaringan,
/// input, atau boot. Wajib peringatan keras dan konfirmasi eksplisit.
pub fn is_critical(class: &str, name: &str) -> bool {
    let class = class.trim().to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    matches!(
        class.as_str(),
        "display" | "net" | "hdc" | "scsiadapter" | "keyboard" | "mouse" | "system" | "usb"
    ) || name.contains("storage controller")
        || name.contains("nvme") || name.contains("nvm express")
        || name.contains("sata")
        || name.contains("chipset")
}

/// Verdict akhir: sukses hanya bila versi terpasang sesudah install
/// persis versi target katalog. Versi lama yang bertahan, versi
/// kosong, atau versi lain apa pun adalah gagal, bukan sukses.
pub fn verdict(target_version: &str, installed_after: &str) -> bool {
    !target_version.trim().is_empty()
        && !installed_after.trim().is_empty()
        && compare_versions(installed_after, target_version) == Ordering::Equal
}

/// Base64 standar untuk membandingkan SHA256 katalog.
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0] as u32,
            *chunk.get(1).unwrap_or(&0) as u32,
            *chunk.get(2).unwrap_or(&0) as u32,
        ];
        let n = (b[0] << 16) | (b[1] << 8) | b[2];
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

// ---------- Validasi paket INF sebelum uninstall ----------

/// Satu models section INF dari [Manufacturer], misalnya
/// ApoComponents.NTamd64.10.0...22000, beserta HWID model yang
/// didaftarkannya. Section bisa kosong: RealtekAPO.inf
/// 12.0.6000.1905 mendaftarkan section ...22000 yang kosong dan
/// model SWC\VEN_10EC&AID_0001 hanya di section ...16299,
/// jadi di Windows build 26300 paket itu hanya bisa distage
/// ke driver store, tidak pernah bisa bind ke component
/// (the test machine 2026-12-23). Katalog menawarkannya dari HWID
/// tanpa memeriksa dekorasi OS ini.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfModelsSection {
    /// Nama section huruf kecil, misalnya
    /// "apocomponents.ntamd64.10.0...22000".
    pub name: String,
    /// Dekorasi persis dari [Manufacturer], misalnya
    /// "NTamd64.10.0...22000"; kosong bila tanpa dekorasi.
    pub decoration: String,
    /// HWID model di section ini, ternormalisasi huruf besar.
    pub hwids: Vec<String>,
}

/// Hasil analisis satu berkas INF dari paket katalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfInfo {
    pub file_name: String,
    /// Versi dari DriverVer di [Version], bila ada.
    pub driver_ver: Option<String>,
    /// Null/placeholder INF: memasang "no driver" untuk
    /// menghilangkan tanda kuning, bukan driver fungsional.
    pub is_null: bool,
    pub has_copy_files: bool,
    pub has_add_service: bool,
    pub source_files: usize,
    /// Ada CatalogFile di [Version]: paket tertandatangani.
    /// Kandidat optimal wajib tertandatangani; INF fungsional
    /// tanpa katalog tanda tangan ditolak sebelum uninstall.
    pub has_catalog_file: bool,
    /// Models section dari [Manufacturer] untuk validasi
    /// aplikabilitas terhadap arsitektur dan build Windows.
    pub models: Vec<InfModelsSection>,
}

/// Decode isi INF: UTF-16LE/BE ber-BOM atau ANSI/UTF-8.
pub fn decode_inf_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Analisis satu INF. Aturan null deterministik, dari struktur
/// NULL_HECISystem_wF.inf asli di the test machine 2026-12-23
/// (DriverVer 9900.9.0.0, [SourceDisksFiles] kosong, install
/// section Needs_NO_DRV dengan Include=machine.inf Needs=NO_DRV,
/// tanpa CopyFiles dan tanpa AddService binary):
/// nama NULL_*.inf, atau Needs=NO_DRV, atau tidak ada berkas
/// sumber sama sekali dan tidak ada CopyFiles/AddService/
/// direktif install lain. INF komponen seperti DAL.inf
/// (CopyFiles dll/exe + AddService), driver normal (CopyFiles
/// .sys), dan INF ekstensi sah yang hanya AddReg/AddComponent
/// lolos; null INF tidak punya satu pun direktif itu.
pub fn analyze_inf(file_name: &str, text: &str) -> InfInfo {
    let mut driver_ver = None;
    let mut has_copy_files = false;
    let mut has_add_service = false;
    let mut has_catalog_file = false;
    let mut has_install_directive = false;
    let mut needs_no_drv = false;
    let mut source_files = 0usize;
    let mut section = String::new();
    // Semua section beserta barisnya, untuk membaca
    // [Manufacturer] dan models section sesudah loop.
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for raw_line in text.lines() {
        // Buang komentar ; di luar tanda kutip, cukup untuk
        // direktif yang dicari di sini.
        let line = raw_line.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            section = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_ascii_lowercase();
            if !sections.iter().any(|(name, _)| *name == section) {
                sections.push((section.clone(), Vec::new()));
            }
            continue;
        }
        if let Some((_, lines)) = sections.iter_mut().find(|(name, _)| *name == section) {
            lines.push(line.to_string());
        }
        let lower = line.to_ascii_lowercase();
        let key = lower.split('=').next().unwrap_or("").trim();
        match key {
            "driverver" if section == "version" => {
                if let Some((_, value)) = line.split_once('=') {
                    // Bentuk: mm/dd/yyyy,versi atau hanya versi.
                    let version = value
                        .rsplit(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    if !version.is_empty() {
                        driver_ver = Some(version);
                    }
                }
            }
            k if section == "version" && k.starts_with("catalogfile") => {
                has_catalog_file = true
            }
            "copyfiles" => has_copy_files = true,
            "addservice" => has_add_service = true,
            "addreg" | "addcomponent" | "addinterface" | "addproperty" | "addpower"
            | "delreg" | "delservice" | "delfiles" | "renfiles" | "inireg" => {
                has_install_directive = true
            }
            "needs" => {
                if lower.contains("no_drv") {
                    needs_no_drv = true;
                }
            }
            _ => {
                if section == "sourcedisksfiles" && line.contains('=') {
                    source_files += 1;
                }
                // Install section yang menunjuk Needs_NO_DRV,
                // misalnya %Desc%=Needs_NO_DRV,PCI\VEN_...
                if lower.contains("=needs_no_drv") || lower.contains("= needs_no_drv") {
                    needs_no_drv = true;
                }
            }
        }
    }
    let name_lower = file_name.to_ascii_lowercase();
    let is_null = name_lower.starts_with("null_")
        || needs_no_drv
        || (source_files == 0
            && !has_copy_files
            && !has_add_service
            && !has_install_directive);
    // Models section dari [Manufacturer]:
    // %Vendor%=BaseName,NTamd64.10.0...22000,NTx86
    // Section-nya BaseName.<dekorasi>; baris model berbentuk
    // %Desc%=InstallSection,HWID[,HWID...]. Section yang
    // dirujuk tetapi kosong/tidak ada tetap dicatat kosong,
    // karena section kosong yang lebih baru mengalahkan
    // section lama berisi model (kasus RealtekAPO).
    let mut models: Vec<InfModelsSection> = Vec::new();
    if let Some((_, lines)) = sections.iter().find(|(name, _)| name == "manufacturer") {
        for line in lines {
            let Some((_, rhs)) = line.split_once('=') else {
                continue;
            };
            let mut tokens = rhs.split(',').map(|t| t.trim().trim_matches('"'));
            let Some(base) = tokens.next().filter(|b| !b.is_empty()) else {
                continue;
            };
            let decorations: Vec<String> = tokens
                .filter(|t| !t.is_empty())
                .map(|t| t.to_string())
                .collect();
            let decorations = if decorations.is_empty() {
                vec![String::new()]
            } else {
                decorations
            };
            for decoration in decorations {
                let name = if decoration.is_empty() {
                    base.to_ascii_lowercase()
                } else {
                    format!("{}.{}", base, decoration).to_ascii_lowercase()
                };
                if models.iter().any(|m| m.name == name) {
                    continue;
                }
                let mut hwids = Vec::new();
                if let Some((_, model_lines)) =
                    sections.iter().find(|(section_name, _)| *section_name == name)
                {
                    for model_line in model_lines {
                        let Some((_, model_rhs)) = model_line.split_once('=') else {
                            continue;
                        };
                        for token in model_rhs.split(',').skip(1) {
                            let hwid = normalize_hwid(token.trim().trim_matches('"'));
                            if hwid.contains('\\') && !hwids.contains(&hwid) {
                                hwids.push(hwid);
                            }
                        }
                    }
                }
                models.push(InfModelsSection {
                    name,
                    decoration,
                    hwids,
                });
            }
        }
    }
    InfInfo {
        file_name: file_name.to_string(),
        driver_ver,
        is_null,
        has_copy_files,
        has_add_service,
        source_files,
        has_catalog_file,
        models,
    }
}

/// Dekorasi TargetOSVersion INF yang sudah diurai, misalnya
/// NTamd64, NTamd64.10.0, NTamd64.10.0...22000 (build minimum
/// 22000), atau NTamd64.10.0..22000 (build maksimum 22000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfDecoration {
    /// "amd64"/"arm64"/"x86"/"ia64"/"arm", None untuk NT
    /// generik atau tanpa dekorasi.
    pub arch: Option<String>,
    pub os_major: u32,
    pub os_minor: u32,
    pub min_build: Option<u32>,
    pub max_build: Option<u32>,
}

pub fn parse_decoration(decoration: &str) -> InfDecoration {
    let lower = decoration.trim().to_ascii_lowercase();
    let (arch, rest) = if let Some(rest) = lower.strip_prefix("ntamd64") {
        (Some("amd64".to_string()), rest)
    } else if let Some(rest) = lower.strip_prefix("ntarm64") {
        (Some("arm64".to_string()), rest)
    } else if let Some(rest) = lower.strip_prefix("ntia64") {
        (Some("ia64".to_string()), rest)
    } else if let Some(rest) = lower.strip_prefix("ntarm") {
        (Some("arm".to_string()), rest)
    } else if let Some(rest) = lower.strip_prefix("ntx86") {
        (Some("x86".to_string()), rest)
    } else if let Some(rest) = lower.strip_prefix("nt") {
        (None, rest)
    } else {
        (None, lower.as_str())
    };
    // Segmen sesudah arsitektur: .10.0...22000 terurai menjadi
    // ["", "10", "0", "", "", "22000"]; dua segmen kosong
    // sebelum build berarti build minimum (...build), satu
    // segmen kosong berarti build maksimum (..build), tanpa
    // segmen kosong (10.0.22000) diperlakukan build minimum.
    let segments: Vec<&str> = rest.split('.').collect();
    let number = |index: usize| -> u32 {
        segments
            .get(index)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let os_major = number(1);
    let os_minor = number(2);
    let mut min_build = None;
    let mut max_build = None;
    if segments.len() > 3 {
        if let Some(build) = segments
            .last()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|b| *b >= 1000)
        {
            let empties = segments[3..segments.len() - 1]
                .iter()
                .filter(|s| s.is_empty())
                .count();
            if empties == 1 {
                max_build = Some(build);
            } else {
                min_build = Some(build);
            }
        }
    }
    InfDecoration {
        arch,
        os_major,
        os_minor,
        min_build,
        max_build,
    }
}

impl InfDecoration {
    /// Berlaku untuk arsitektur dan build Windows ini?
    /// Windows 10/11 sama-sama OS 10.0; yang membedakan build.
    pub fn applies_to(&self, arch: &str, windows_build: u32) -> bool {
        if let Some(decoration_arch) = &self.arch {
            if decoration_arch != arch {
                return false;
            }
        }
        if self.os_major > 10 || (self.os_major == 10 && self.os_minor > 0) {
            return false;
        }
        if let Some(min) = self.min_build {
            if windows_build < min {
                return false;
            }
        }
        if let Some(max) = self.max_build {
            if windows_build > max {
                return false;
            }
        }
        true
    }

    /// Kekhususan dekorasi: section yang berlaku dengan rank
    /// tertinggi yang dipakai Windows, section kosong yang
    /// lebih baru mengalahkan section lama berisi model.
    fn rank(&self) -> (u32, u32, u32, u8) {
        (
            self.os_major,
            self.os_minor,
            self.min_build.or(self.max_build).unwrap_or(0),
            u8::from(self.arch.is_some()),
        )
    }
}

/// Putusan aplikabilitas satu INF untuk device dan OS ini.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applicability {
    /// HWID device ada di models section yang berlaku.
    Applicable(String),
    /// INF tidak punya models section, atau HWID device tidak
    /// diketahui: aplikabilitas tidak bisa dibuktikan dari INF,
    /// validasi lain yang menentukan.
    NoModels,
    /// Ada models section tetapi tidak ada model untuk device
    /// ini di arsitektur/build Windows saat ini.
    NotApplicable(String),
}

fn hwid_matches(model_hwid: &str, device_hwid: &str) -> bool {
    let model = normalize_hwid(model_hwid);
    let device = normalize_hwid(device_hwid);
    model == device
        || device
            .strip_prefix(&model)
            .map(|rest| rest.starts_with('&'))
            .unwrap_or(false)
        || model
            .strip_prefix(&device)
            .map(|rest| rest.starts_with('&'))
            .unwrap_or(false)
}

/// Tentukan apakah INF punya model untuk device ini di
/// arsitektur dan build Windows saat ini. Section dekorasi
/// tertinggi yang masih berlaku yang menentukan, persis
/// aturan Windows: RealtekAPO section ...22000 yang kosong
/// mengalahkan ...16299 berisi SWC\VEN_10EC&AID_0001 di
/// build 26300, tetapi di build di bawah 22000 section
/// ...16299 yang berlaku dan modelnya cocok.
pub fn inf_applicability(
    info: &InfInfo,
    device_hwids: &[String],
    arch: &str,
    windows_build: u32,
) -> Applicability {
    if info.models.is_empty() || device_hwids.is_empty() {
        return Applicability::NoModels;
    }
    let applicable: Vec<(&InfModelsSection, InfDecoration)> = info
        .models
        .iter()
        .map(|section| (section, parse_decoration(&section.decoration)))
        .filter(|(_, decoration)| decoration.applies_to(arch, windows_build))
        .collect();
    if applicable.is_empty() {
        let sections: Vec<&str> = info.models.iter().map(|m| m.name.as_str()).collect();
        return Applicability::NotApplicable(format!(
            "no models section in {} applies to {} Windows build {} (sections: {})",
            info.file_name,
            arch,
            windows_build,
            sections.join(", ")
        ));
    }
    let best_rank = applicable
        .iter()
        .map(|(_, decoration)| decoration.rank())
        .max()
        .unwrap();
    let winners: Vec<&InfModelsSection> = applicable
        .iter()
        .filter(|(_, decoration)| decoration.rank() == best_rank)
        .map(|(section, _)| *section)
        .collect();
    for section in &winners {
        if section
            .hwids
            .iter()
            .any(|model| device_hwids.iter().any(|device| hwid_matches(model, device)))
        {
            return Applicability::Applicable(section.name.clone());
        }
    }
    let names: Vec<&str> = winners.iter().map(|s| s.name.as_str()).collect();
    if winners.iter().all(|s| s.hwids.is_empty()) {
        Applicability::NotApplicable(format!(
            "models section {} in {} is empty, so the package has no model for this Windows build {}",
            names.join(", "),
            info.file_name,
            windows_build
        ))
    } else {
        Applicability::NotApplicable(format!(
            "models section {} in {} does not list this device ({}) for Windows build {}",
            names.join(", "),
            info.file_name,
            device_hwids.first().map(|s| s.as_str()).unwrap_or(""),
            windows_build
        ))
    }
}

/// Validasi semua INF paket terhadap versi target katalog,
/// tanpa konteks device/OS. Lihat validate_package_for_device
/// untuk aturan lengkap kandidat optimal.
pub fn validate_package(infs: &[InfInfo], target_version: &str) -> Result<Vec<usize>, String> {
    validate_package_for_device(infs, target_version, &[], "amd64", None)
}

/// Validasi paket sebagai kandidat optimal untuk device ini,
/// SEBELUM backup/uninstall: hanya INF fungsional (bukan null),
/// tertandatangani (ada CatalogFile), DriverVer persis versi
/// target katalog, dan punya model HWID device di models
/// section yang berlaku untuk arsitektur dan build Windows
/// saat ini yang boleh dipasang. Paket yang hanya bisa
/// distage ke driver store tanpa bisa bind, seperti
/// RealtekAPO 12.0.6000.1905 di build 26300, ditolak di sini
/// dengan alasan jujur dan driver lama tidak disentuh.
/// windows_build None berarti build tidak terbaca:
/// aplikabilitas dekorasi build tidak ditegakkan, dicatat
/// pemanggil di log.
pub fn validate_package_for_device(
    infs: &[InfInfo],
    target_version: &str,
    device_hwids: &[String],
    arch: &str,
    windows_build: Option<u32>,
) -> Result<Vec<usize>, String> {
    if infs.is_empty() {
        return Err("the downloaded package contains no INF".to_string());
    }
    let version_matches = |inf: &InfInfo| {
        inf.driver_ver
            .as_deref()
            .map(|v| compare_versions(v, target_version) == Ordering::Equal)
            .unwrap_or(false)
    };
    let applicability = |inf: &InfInfo| match windows_build {
        Some(build) => inf_applicability(inf, device_hwids, arch, build),
        None => Applicability::NoModels,
    };
    let accepted: Vec<usize> = infs
        .iter()
        .enumerate()
        .filter(|(_, inf)| {
            !inf.is_null
                && inf.has_catalog_file
                && version_matches(inf)
                && !matches!(applicability(inf), Applicability::NotApplicable(_))
        })
        .map(|(i, _)| i)
        .collect();
    if !accepted.is_empty() {
        return Ok(accepted);
    }
    if infs.iter().all(|inf| inf.is_null) {
        let names: Vec<&str> = infs.iter().map(|inf| inf.file_name.as_str()).collect();
        return Err(format!(
            "the catalog package is a null INF ({}) that installs no functional driver, only a placeholder to clear the warning icon. It is not an applicable update for this device. Clean install aborted before uninstall, the current driver was not touched.",
            names.join(", ")
        ));
    }
    // Fungsional dan versi cocok, tetapi tidak aplikabel untuk
    // OS ini: alasan spesifiknya yang dilaporkan, bukan
    // kegagalan verify sesudah uninstall seperti 0.4.3.
    let not_applicable: Vec<String> = infs
        .iter()
        .filter(|inf| !inf.is_null && inf.has_catalog_file && version_matches(inf))
        .filter_map(|inf| match applicability(inf) {
            Applicability::NotApplicable(reason) => Some(reason),
            _ => None,
        })
        .collect();
    if !not_applicable.is_empty() {
        return Err(format!(
            "the catalog package has no model for this Windows build{}: {}. It could only be staged in the driver store, never bound to this device, so it is not an applicable update. Clean install aborted before uninstall, the current driver was not touched.",
            windows_build
                .map(|build| format!(" {}", build))
                .unwrap_or_default(),
            not_applicable.join("; ")
        ));
    }
    let unsigned: Vec<&str> = infs
        .iter()
        .filter(|inf| !inf.is_null && version_matches(inf) && !inf.has_catalog_file)
        .map(|inf| inf.file_name.as_str())
        .collect();
    if !unsigned.is_empty() {
        return Err(format!(
            "the catalog package INF ({}) has no CatalogFile signature catalog, so it is not a signed driver package. Clean install aborted before uninstall, the current driver was not touched.",
            unsigned.join(", ")
        ));
    }
    let found: Vec<String> = infs
        .iter()
        .map(|inf| {
            format!(
                "{}={}{}",
                inf.file_name,
                inf.driver_ver.as_deref().unwrap_or("no DriverVer"),
                if inf.is_null { " (null)" } else { "" }
            )
        })
        .collect();
    Err(format!(
        "no functional INF in the package matches catalog version {} (found: {}). Clean install aborted before uninstall, the current driver was not touched.",
        target_version,
        found.join(", ")
    ))
}

// ---------- Rencana cadangan driver lama ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackupPlan {
    /// Paket OEM (oemNN.inf): wajib ekspor dulu, gagal ekspor
    /// berarti abort sebelum uninstall.
    ExportOem,
    /// Paket bawaan Windows yang teridentifikasi: tidak dihapus
    /// dari store, pemulihan lewat scan perangkat.
    InboxKnown,
    /// Device memang belum punya driver: install aditif.
    AdditiveNoDriver,
}

/// Tentukan rencana cadangan, atau abort. Device yang punya
/// driver tetapi paketnya tidak teridentifikasi (versi dan INF
/// kosong padahal status bukan MissingDriver, kasus DAL) tidak
/// boleh di-remove-device tanpa cadangan. Install tanpa backup
/// hanya untuk device yang memang belum punya driver.
pub fn backup_requirement(
    status: DeviceStatus,
    driver_version: &str,
    inf_name: &str,
) -> Result<BackupPlan, String> {
    let inf = inf_name.trim().to_ascii_lowercase();
    if inf.starts_with("oem") && inf.ends_with(".inf") {
        return Ok(BackupPlan::ExportOem);
    }
    if !inf.is_empty() {
        return Ok(BackupPlan::InboxKnown);
    }
    if status == DeviceStatus::MissingDriver && driver_version.trim().is_empty() {
        return Ok(BackupPlan::AdditiveNoDriver);
    }
    Err(
        "the current driver package could not be identified, so no recovery backup can be made. Clean install aborted before uninstall; rescan the device first so its installed version and INF are known."
            .to_string(),
    )
}

/// Pemeriksaan sebelum apa pun diunduh atau dicopot: kandidat
/// harus benar-benar lebih baru dari versi terpasang yang
/// diketahui, versi tidak diketahui pada device berdriver
/// ditolak, dan rencana cadangan harus ada. Ini pertahanan
/// kedua di belakang gating UI, untuk data scan yang basi.
pub fn preflight(device: &Device, candidate_version: &str) -> Result<BackupPlan, String> {
    if installed_version_unknown(device.status, &device.driver_version) {
        return Err(format!(
            "installed version of {} could not be read, so it cannot be verified that catalog version {} is newer. Clean install aborted before uninstall; rescan first.",
            device.name, candidate_version
        ));
    }
    if !device.driver_version.trim().is_empty()
        && compare_versions(candidate_version, &device.driver_version) != Ordering::Greater
    {
        return Err(format!(
            "catalog version {} is not newer than installed {} for {}. Clean install aborted, nothing was uninstalled.",
            candidate_version, device.driver_version, device.name
        ));
    }
    backup_requirement(device.status, &device.driver_version, &device.inf_name)
}

/// Device ini SoftwareComponent (SWD\DRIVERENUM) atau hardware
/// biasa? Component dibuat Windows dari parent/extension-nya;
/// remove-device instance-nya bukan clean install yang benar
/// (kasus Realtek APO dan DAL di the test machine 2026-12-23).
pub fn is_software_component(device: &Device) -> bool {
    device.class.eq_ignore_ascii_case("SoftwareComponent")
        || device
            .instance_id
            .to_ascii_uppercase()
            .starts_with("SWD\\DRIVERENUM")
}

/// Urutan pemasangan per jenis device. Hasil akhir keduanya
/// sama: satu paket bersih terikat di device, paket lama
/// keluar dari driver store.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstallPlan {
    /// Hardware biasa, sesuai perintah Imanuel: uninstall
    /// driver lama dan paketnya dulu satu per satu, baru
    /// install paket baru dan verifikasi.
    HardwareClean,
    /// SoftwareComponent: paket baru distage dan di-bind
    /// selagi component masih ada, verifikasi versi terikat,
    /// sesudah terbukti baru paket lama dihapus dari store.
    /// Remove-device tidak dipakai.
    ComponentStageFirst,
}

pub fn install_plan(device: &Device) -> InstallPlan {
    if is_software_component(device) {
        InstallPlan::ComponentStageFirst
    } else {
        InstallPlan::HardwareClean
    }
}

/// Ambil "Published Name: oemNN.inf" dari keluaran pnputil
/// /add-driver, untuk melaporkan paket yang hanya terstage
/// tanpa terikat dengan jujur.
pub fn parse_published_name(pnputil_output: &str) -> Option<String> {
    for line in pnputil_output.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Published Name:") {
            let name = rest.trim().to_ascii_lowercase();
            if name.starts_with("oem") && name.ends_with(".inf") {
                return Some(name);
            }
        }
    }
    None
}

/// Arsitektur INF untuk mesin ini.
pub fn current_inf_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "x86",
        other => other,
    }
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(60)
        .collect()
}

#[cfg(windows)]
fn run_logged(
    log: &mut dyn FnMut(&str),
    program: &str,
    args: &[&str],
) -> Result<(bool, String), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    log(&format!("> {} {}", program, args.join(" ")));
    let output = std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Cannot start {}: {}", program, e))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        log(line.trim());
    }
    Ok((output.status.success(), text))
}

/// Parse keluaran "DeviceID|DriverVersion|InfName" per baris
/// dari Win32_PnPSignedDriver.
pub fn parse_signed_driver_lines(text: &str) -> Vec<SignedDriver> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim().split('|');
            let device_id = parts.next()?.trim().to_string();
            if device_id.is_empty() {
                return None;
            }
            Some(SignedDriver {
                device_id,
                driver_version: parts.next().unwrap_or("").trim().to_string(),
                inf_name: parts.next().unwrap_or("").trim().to_string(),
                ..Default::default()
            })
        })
        .collect()
}

#[cfg(windows)]
fn installed_version(instance_id: &str) -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Semua baris signed driver, dicocokkan longgar di Rust:
    // bentuk ID SoftwareComponent bisa beda segmen {GUID}# dan
    // indeks instance bisa berubah sesudah remove/install
    // (DAL &1 menjadi &0), exact match melaporkan 'none' palsu.
    let script = "Get-CimInstance Win32_PnPSignedDriver | ForEach-Object { \"$($_.DeviceID)|$($_.DriverVersion)|$($_.InfName)\" }";
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match output {
        Ok(o) => {
            let rows = parse_signed_driver_lines(&String::from_utf8_lossy(&o.stdout));
            pick_signed_driver(&rows, instance_id)
                .map(|row| row.driver_version.clone())
                .unwrap_or_default()
        }
        Err(_) => String::new(),
    }
}

/// Build Windows saat ini dari registry, misalnya 26300.
/// Dipakai validasi dekorasi models section INF; None bila
/// tidak terbaca, aplikabilitas build tidak ditegakkan.
#[cfg(windows)]
fn windows_build() -> Option<u32> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for value in ["CurrentBuildNumber", "CurrentBuild"] {
        let output = std::process::Command::new("reg.exe")
            .args([
                "query",
                "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
                "/v",
                value,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.contains(value) {
                if let Some(build) = line
                    .split_whitespace()
                    .last()
                    .and_then(|token| token.parse::<u32>().ok())
                {
                    return Some(build);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn find_infs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                find_infs(&path, out);
            } else if path
                .extension()
                .map(|e| e.eq_ignore_ascii_case("inf"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
}

/// Jalankan clean install satu driver. Mengembalikan pesan sukses
/// terverifikasi, atau error menyebut tahap yang gagal.
#[cfg(windows)]
pub fn clean_install(
    device: &Device,
    candidate: &crate::driver::catalog::Candidate,
    log: &mut dyn FnMut(&str),
) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let stage = |name: &str| format!("Clean install failed at stage: {}", name);

    // 0. Preflight: kandidat harus lebih baru dari versi yang
    // diketahui, versi tidak diketahui ditolak, dan rencana
    // cadangan driver lama harus ada. Belum ada yang disentuh.
    // Kandidat yang paketnya sudah pernah terbukti tidak
    // aplikabel (null INF / tidak ada model untuk build ini)
    // bukan kandidat optimal dan tidak dicoba lagi.
    if let Some(reason) = &candidate.rejected_reason {
        return Err(format!(
            "{}: this catalog candidate is already known to be not applicable for this device ({}). The installed driver is the most optimal applicable one known; nothing was uninstalled.",
            stage("preflight"),
            reason
        ));
    }
    let backup_plan = preflight(device, &candidate.version)
        .map_err(|e| format!("{}: {}", stage("preflight"), e))?;
    let plan = install_plan(device);

    // 1. Tautan resmi dan unduhan terverifikasi.
    let files = crate::driver::catalog::download_links(&candidate.update_id)
        .map_err(|e| format!("{} (download link): {}", stage("download"), e))?;
    let file = files
        .iter()
        .find(|f| f.url.to_ascii_lowercase().ends_with(".cab"))
        .or_else(|| files.first())
        .ok_or_else(|| stage("download"))?;
    let root = crate::driver::oem::oem_download_dir().join("drivers");
    let work = root.join(format!(
        "{}-{}",
        sanitize(&device.name),
        sanitize(&candidate.version)
    ));
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {}", stage("download"), e))?;
    let cab = work.join("package.cab");
    log(&format!(
        "Downloading official catalog package for {} {}",
        device.name, candidate.version
    ));
    let bytes = crate::driver::catalog::download_file(&file.url, &cab, candidate.size_bytes, &mut |_| {})
        .map_err(|e| format!("{}: {}", stage("download"), e))?;
    if bytes == 0 {
        return Err(format!("{}: downloaded file is empty", stage("download")));
    }
    if !file.sha256_base64.is_empty() {
        let data = std::fs::read(&cab).map_err(|e| format!("{}: {}", stage("verify"), e))?;
        let digest = base64_encode(&Sha256::digest(&data));
        if digest != file.sha256_base64 {
            return Err(format!(
                "{}: SHA256 does not match the catalog digest, package rejected",
                stage("verify")
            ));
        }
        log("Download verified against catalog SHA256");
    }

    // 2. Expand CAB dan pastikan ada INF sebelum menyentuh driver lama.
    let expanded = work.join("expanded");
    let _ = std::fs::remove_dir_all(&expanded);
    std::fs::create_dir_all(&expanded).map_err(|e| format!("{}: {}", stage("expand"), e))?;
    let (ok, _) = run_logged(
        log,
        "expand.exe",
        &["-F:*", &cab.to_string_lossy(), &expanded.to_string_lossy()],
    )?;
    let mut infs = Vec::new();
    find_infs(&expanded, &mut infs);
    if !ok || infs.is_empty() {
        return Err(format!(
            "{}: no INF found in the downloaded package, old driver untouched",
            stage("expand")
        ));
    }
    log(&format!("Package expanded, {} INF file(s)", infs.len()));

    // 2b. Validasi isi paket SEBELUM driver lama disentuh:
    // tolak null/placeholder INF (kasus MEI 9900.9.0.0 yang
    // isinya hanya NULL_HECISystem_wF.inf), INF tanpa katalog
    // tanda tangan, DriverVer tidak cocok target, dan INF
    // yang tidak punya model HWID device di section yang
    // berlaku untuk build Windows ini (kasus RealtekAPO
    // 12.0.6000.1905: section ...22000 kosong di build
    // 26300, paket hanya terstage sebagai oem19 tanpa bind).
    // Penolakan dicatat supaya scan berikutnya tidak lagi
    // menghitung kandidat ini sebagai need update.
    let inf_infos: Vec<InfInfo> = infs
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = std::fs::read(path)
                .map(|bytes| decode_inf_bytes(&bytes))
                .unwrap_or_default();
            analyze_inf(&name, &text)
        })
        .collect();
    let build = windows_build();
    let arch = current_inf_arch();
    let mut device_hwids = device.hardware_ids.clone();
    device_hwids.extend(device.compatible_ids.iter().cloned());
    match build {
        Some(build) => log(&format!(
            "Validating package models against {} Windows build {}",
            arch, build
        )),
        None => log(
            "WARNING: Windows build could not be read; INF model decoration by build was not enforced."
                .to_string()
                .as_str(),
        ),
    }
    for info in &inf_infos {
        let applicability = match build {
            Some(build) => match inf_applicability(info, &device_hwids, arch, build) {
                Applicability::Applicable(section) => {
                    format!("model applies in section {}", section)
                }
                Applicability::NoModels => "no models section to check".to_string(),
                Applicability::NotApplicable(reason) => format!("NOT APPLICABLE: {}", reason),
            },
            None => "applicability by build not checked".to_string(),
        };
        log(&format!(
            "Package INF {}: DriverVer {}, {}, {}, {}",
            info.file_name,
            info.driver_ver.as_deref().unwrap_or("none"),
            if info.is_null {
                "NULL placeholder, installs no functional driver"
            } else {
                "functional"
            },
            if info.has_catalog_file {
                "signed catalog present"
            } else {
                "no CatalogFile signature"
            },
            applicability
        ));
    }
    let accepted = match validate_package_for_device(
        &inf_infos,
        &candidate.version,
        &device_hwids,
        arch,
        build,
    ) {
        Ok(accepted) => accepted,
        Err(e) => {
            crate::driver::catalog::record_rejected_candidate(
                &candidate.update_id,
                &e,
                build,
            );
            log(
                "This candidate is recorded as not applicable for this device and will no longer count as an update."
                    .to_string()
                    .as_str(),
            );
            return Err(format!("{}: {}", stage("package validation"), e));
        }
    };
    let install_infs: Vec<std::path::PathBuf> =
        accepted.iter().map(|&i| infs[i].clone()).collect();

    // 3. Cadangan driver lama untuk pemulihan sesuai rencana
    // preflight. Paket OEM wajib berhasil diekspor sebelum
    // uninstall; paket bawaan yang teridentifikasi tetap di
    // store dan kembali lewat scan; device tanpa driver memang
    // tidak punya yang dicadangkan. Keadaan lain sudah ditolak
    // di preflight, tidak ada lagi remove-device tanpa backup.
    let backup = work.join("old-driver-backup");
    let mut have_backup = false;
    if backup_plan == BackupPlan::InboxKnown {
        log(&format!(
            "Current driver package {} is a Windows inbox package; it stays in the driver store for recovery by device scan.",
            device.inf_name
        ));
    }
    if backup_plan == BackupPlan::AdditiveNoDriver {
        log("Device has no current driver; this is an additive install with nothing to back up.");
    }
    if backup_plan == BackupPlan::ExportOem {
        let _ = std::fs::remove_dir_all(&backup);
        std::fs::create_dir_all(&backup).map_err(|e| format!("{}: {}", stage("backup"), e))?;
        let (ok, _) = run_logged(
            log,
            "pnputil.exe",
            &[
                "/export-driver",
                &device.inf_name,
                &backup.to_string_lossy(),
            ],
        )?;
        let mut backup_infs = Vec::new();
        find_infs(&backup, &mut backup_infs);
        if !ok || backup_infs.is_empty() {
            return Err(format!(
                "{}: could not export the old driver package {}, clean install aborted before uninstall",
                stage("backup"),
                device.inf_name
            ));
        }
        have_backup = true;
        log("Old driver package exported for recovery");
    }

    // 4. Restore point. Kegagalan dicatat jujur, bukan disembunyikan;
    // cadangan ekspor di atas tetap jalur pemulihan utama.
    let (rp_ok, _) = run_logged(
        log,
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Checkpoint-Computer -Description 'Aether Toolbox clean install {}' -RestorePointType MODIFY_SETTINGS",
                device.name.replace('\'', "")
            ),
        ],
    )
    .unwrap_or((false, String::new()));
    if rp_ok {
        log("Restore point created");
    } else {
        log(match backup_plan {
            BackupPlan::ExportOem => "WARNING: restore point could not be created (System Protection off or daily limit). Continuing with the exported old-driver backup as recovery.",
            BackupPlan::InboxKnown => "WARNING: restore point could not be created (System Protection off or daily limit). Continuing; the inbox driver package stays in the store for recovery by device scan.",
            BackupPlan::AdditiveNoDriver => "WARNING: restore point could not be created (System Protection off or daily limit). Continuing; the device had no driver to lose.",
        });
    }

    // 5-6. Urutan pemasangan per jenis device.
    // Hardware biasa: uninstall driver lama dan paketnya dulu
    // satu per satu, baru install paket baru, sesuai perintah
    // Imanuel. SoftwareComponent: component dibuat Windows
    // dari parent/extension, remove-device instance bukan
    // clean install yang benar; paket baru distage dan
    // di-bind selagi component masih ada, paket lama baru
    // dihapus dari store sesudah versi baru terbukti terikat.
    // Hasil akhir sama: satu paket bersih terikat di device.
    let mut install_ok = false;
    let mut published_names: Vec<String> = Vec::new();
    let mut add_new_package = |log: &mut dyn FnMut(&str),
                               install_ok: &mut bool,
                               published_names: &mut Vec<String>| {
        for inf in &install_infs {
            let (ok, output) = run_logged(
                log,
                "pnputil.exe",
                &["/add-driver", &inf.to_string_lossy(), "/install"],
            )
            .unwrap_or((false, String::new()));
            *install_ok = *install_ok || ok;
            if let Some(name) = parse_published_name(&output) {
                if !published_names.contains(&name) {
                    published_names.push(name);
                }
            }
        }
        let _ = run_logged(log, "pnputil.exe", &["/scan-devices"]);
    };
    match plan {
        InstallPlan::HardwareClean => {
            log(&format!(
                "Uninstalling old driver {} {}",
                device.name, device.driver_version
            ));
            let _ = run_logged(log, "pnputil.exe", &["/remove-device", &device.instance_id]);
            if backup_plan == BackupPlan::ExportOem {
                let _ = run_logged(
                    log,
                    "pnputil.exe",
                    &["/delete-driver", &device.inf_name, "/uninstall", "/force"],
                );
            }
            add_new_package(log, &mut install_ok, &mut published_names);
        }
        InstallPlan::ComponentStageFirst => {
            log(
                "SoftwareComponent: the new package is staged and bound first while the component stays present; the old package is removed from the driver store only after the new version verifies as bound. Removing the component instance first would not be a clean install, because Windows recreates components from their parent/extension."
                    .to_string()
                    .as_str(),
            );
            add_new_package(log, &mut install_ok, &mut published_names);
        }
    }

    // 7. Verifikasi versi terikat di device. Ini satu-satunya
    // penentu sukses; paket yang hanya terstage di driver
    // store tanpa terikat bukan terinstall.
    let mut after = String::new();
    for _ in 0..6 {
        std::thread::sleep(std::time::Duration::from_secs(2));
        after = installed_version(&device.instance_id);
        if verdict(&candidate.version, &after) {
            break;
        }
    }
    if verdict(&candidate.version, &after) {
        // Component terbukti terikat versi baru: sekarang paket
        // lama keluar dari driver store supaya hasil akhirnya
        // tetap satu paket bersih. Kegagalan menghapus paket
        // lama dilaporkan, bukan menyembunyikan sukses bind.
        let mut old_package_note = String::new();
        if plan == InstallPlan::ComponentStageFirst
            && backup_plan == BackupPlan::ExportOem
            && !published_names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&device.inf_name))
        {
            let (deleted, _) = run_logged(
                log,
                "pnputil.exe",
                &["/delete-driver", &device.inf_name, "/uninstall", "/force"],
            )
            .unwrap_or((false, String::new()));
            old_package_note = if deleted {
                format!(" Old package {} removed from the driver store after verification.", device.inf_name)
            } else {
                format!(
                    " WARNING: new version is bound, but old package {} could not be removed from the driver store; see log.",
                    device.inf_name
                )
            };
        }
        return Ok(format!(
            "Clean install verified: {} is now {} (was {}). Restore point: {}.{}",
            device.name,
            after,
            if device.driver_version.is_empty() {
                "none"
            } else {
                &device.driver_version
            },
            if rp_ok { "created" } else { "not created, see log" },
            old_package_note
        ));
    }

    // 8. Gagal: pulihkan driver lama, laporkan apa adanya.
    let mut recovery = match backup_plan {
        BackupPlan::AdditiveNoDriver => {
            "The device had no previous driver, so there is nothing to restore.".to_string()
        }
        BackupPlan::InboxKnown => {
            let _ = run_logged(log, "pnputil.exe", &["/scan-devices"]);
            std::thread::sleep(std::time::Duration::from_secs(3));
            let restored = installed_version(&device.instance_id);
            if !restored.is_empty() {
                format!(
                    "Inbox driver rebound by device scan, device is back on version {}.",
                    restored
                )
            } else {
                "Inbox driver package is still in the store but the device did not rebind by scan. Use the restore point or Device Manager to recover.".to_string()
            }
        }
        BackupPlan::ExportOem => {
            "No exported old-driver backup was available.".to_string()
        }
    };
    if have_backup {
        let mut backup_infs = Vec::new();
        find_infs(&backup, &mut backup_infs);
        for inf in &backup_infs {
            let _ = run_logged(
                log,
                "pnputil.exe",
                &["/add-driver", &inf.to_string_lossy(), "/install"],
            );
        }
        let _ = run_logged(log, "pnputil.exe", &["/scan-devices"]);
        std::thread::sleep(std::time::Duration::from_secs(3));
        let restored = installed_version(&device.instance_id);
        recovery = if !restored.is_empty() {
            format!("Old driver restored, device is back on version {}.", restored)
        } else {
            "Old driver reinstall was attempted but the device still reports no driver. Use the restore point or Device Manager to recover.".to_string()
        };
    }
    let staged_note = if published_names.is_empty() {
        String::new()
    } else {
        format!(
            " The new package was only staged in the driver store as {} and did not bind to the device; staged is not installed.",
            published_names.join(", ")
        )
    };
    Err(format!(
        "{}: installed version after install is '{}', target was '{}' (pnputil install reported {}).{}{}",
        stage("verify"),
        if after.is_empty() { "none" } else { &after },
        candidate.version,
        if install_ok { "success" } else { "failure" },
        staged_note,
        recovery
    ))
}

#[cfg(not(windows))]
pub fn clean_install(
    _device: &Device,
    _candidate: &crate::driver::catalog::Candidate,
    _log: &mut dyn FnMut(&str),
) -> Result<String, String> {
    Err("Clean install only works on Windows. This is demo mode.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kelas_kritis_terdeteksi() {
        assert!(is_critical("Display", "Intel HD Graphics 5500"));
        assert!(is_critical("Net", "Realtek PCIe GbE"));
        assert!(is_critical("Keyboard", "Standard PS/2 Keyboard"));
        assert!(is_critical("HDC", "Intel SATA AHCI Controller"));
        assert!(is_critical("", "Standard NVM Express Controller"));
        assert!(!is_critical("Media", "Realtek High Definition Audio"));
        assert!(!is_critical("SoftwareComponent", "Realtek Audio Effects Component"));
    }

    #[test]
    fn verdict_hanya_versi_target() {
        // Kasus Realtek 2026-12-16: paket baru masuk store tetapi
        // versi terpasang tetap lama. Itu gagal, bukan sukses.
        assert!(!verdict("12.0.6000.1905", "11.0.6000.1062"));
        assert!(verdict("12.0.6000.1905", "12.0.6000.1905"));
        assert!(!verdict("12.0.6000.1905", ""));
        assert!(!verdict("", "12.0.6000.1905"));
        assert!(!verdict("2.0", "1.0"));
    }

    // Struktur NULL_HECISystem_wF.inf asli dari paket katalog
    // MEI 9900.9.0.0 di the test machine 2026-12-23, dipadatkan.
    const NULL_INF: &str = r#"
[Version]
Signature=$WINDOWS NT$
Class=System
Provider=%INTEL%
CatalogFile=NULL_HECI_wF.cat
DriverVer=05/27/2026, 9900.9.0.0

[SourceDisksNames]

[SourceDisksFiles]

[Manufacturer]
%INTEL%=INTEL,NTamd64

[INTEL.NTamd64]
%PCI\VEN_8086&DEV_A360Desc%=Needs_NO_DRV,PCI\VEN_8086&DEV_A360

[Needs_NO_DRV]
Include=machine.inf
Needs=NO_DRV

[Needs_NO_DRV.Services]
Include=machine.inf
Needs=NO_DRV.Services
"#;

    // Struktur DAL.inf asli 1.46.2024.221: komponen perangkat
    // lunak dengan CopyFiles dll/exe dan AddService, tanpa .sys.
    const DAL_INF: &str = r#"
[Version]
Signature="$Windows NT$"
Class=SoftwareComponent
Provider=%ManufacturerName%
CatalogFile=DAL.cat
DriverVer = 04/24/2025,1.46.2024.0221

[SourceDisksFiles]
JHI.dll = 1
jhi_service.exe = 1

[Manufacturer]
%ManufacturerName%=Intel, NTamd64.10.0...16299

[Intel.NTamd64.10.0...16299]
%DALDescription% = DALInstallSection.ntamd64, SWC\3C4852D6-D47B-4F46-B05E-B5EDC1AA440E

[DALInstallSection.ntamd64]
CopyFiles = DAL.Files.13

[DALInstallSection.ntamd64.Services]
AddService = jhi_service, 0x00000800, DAL_Service_Inst
"#;

    const NORMAL_INF: &str = r#"
[Version]
Signature="$WINDOWS NT$"
Class=System
Provider=%INTEL%
CatalogFile=heci.cat
DriverVer=07/18/2025,2632.10.6.0

[SourceDisksFiles]
TeeDriverW10x64.sys = 1

[Manufacturer]
%INTEL%=INTEL,NTamd64

[INTEL.NTamd64]
%Desc%=HECI_DDI_x64,PCI\VEN_8086&DEV_A360

[HECI_DDI_x64]
CopyFiles=HECI_DDI_x64.Copy

[HECI_DDI_x64.Services]
AddService = TeeDriverW10x64,0x00000002,HECI_Service
"#;

    #[test]
    fn deteksi_null_inf() {
        let null = analyze_inf("NULL_HECISystem_wF.inf", NULL_INF);
        assert!(null.is_null);
        assert_eq!(null.driver_ver.as_deref(), Some("9900.9.0.0"));
        assert_eq!(null.source_files, 0);
        assert!(!null.has_copy_files);
        assert!(!null.has_add_service);
        // Nama berkas diganti pun strukturnya tetap ketahuan.
        assert!(analyze_inf("heci.inf", NULL_INF).is_null);
        // INF fungsional tidak boleh ikut tertolak.
        let dal = analyze_inf("DAL.inf", DAL_INF);
        assert!(!dal.is_null);
        assert_eq!(dal.driver_ver.as_deref(), Some("1.46.2024.0221"));
        let normal = analyze_inf("heci.inf", NORMAL_INF);
        assert!(!normal.is_null);
        assert_eq!(normal.driver_ver.as_deref(), Some("2632.10.6.0"));
        // INF ekstensi sah tanpa berkas, hanya AddReg: bukan null.
        let extension = analyze_inf(
            "ext.inf",
            "[Version]\nDriverVer=01/01/2026,2.0.0.0\n[ExtInstall]\nAddReg=Ext_AddReg\n",
        );
        assert!(!extension.is_null);
    }

    #[test]
    fn validasi_paket_sebelum_uninstall() {
        // Paket MEI: hanya null INF, ditolak menyebut null INF
        // walau DriverVer-nya cocok versi katalog.
        let mei = vec![analyze_inf("NULL_HECISystem_wF.inf", NULL_INF)];
        let err = validate_package(&mei, "9900.9.0.0").unwrap_err();
        assert!(err.contains("null INF"), "error: {}", err);
        assert!(err.contains("not touched"), "error: {}", err);
        // Paket DAL: DriverVer 1.46.2024.0221 sama dengan target
        // katalog 1.46.2024.221 secara numerik, diterima.
        let dal = vec![analyze_inf("DAL.inf", DAL_INF)];
        assert_eq!(validate_package(&dal, "1.46.2024.221").unwrap(), vec![0]);
        // Versi INF tidak cocok target: ditolak sebelum uninstall.
        let err = validate_package(&dal, "1.48.2026.223").unwrap_err();
        assert!(err.contains("does not match") || err.contains("no functional INF"));
        // Paket campuran: hanya INF fungsional yang dipasang,
        // null INF pendamping tidak ikut di-add-driver.
        let mixed = vec![
            analyze_inf("NULL_HECISystem_wF.inf", NULL_INF),
            analyze_inf("heci.inf", NORMAL_INF),
        ];
        assert_eq!(
            validate_package(&mixed, "2632.10.6.0").unwrap(),
            vec![1]
        );
        assert!(validate_package(&[], "1.0").is_err());
    }

    // Struktur RealtekAPO.inf asli 12.0.6000.1905 dari paket
    // katalog di the test machine 2026-12-23, dipadatkan: section
    // ...22000 KOSONG, model SWC\\VEN_10EC&AID_0001 hanya di
    // section ...16299. Di build 26300 paket hanya terstage
    // oem19 tanpa bind; 0.4.3 baru tahu sesudah uninstall.
    const REALTEK_APO_INF: &str = r#"
[Version]
Signature="$WINDOWS NT$"
Class=SoftwareComponent
ClassGuid={5c4c3332-344d-483c-8739-259e934c9cc8}
Provider=%Realtek%
CatalogFile=RealtekAPO.cat
DriverVer=07/10/2025,12.0.6000.1905

[SourceDisksFiles]
RltkAPOU64.dll = 1

[Manufacturer]
%Realtek%=ApoComponents,NTamd64.10.0...22000,NTamd64.10.0...16299

[ApoComponents.NTamd64.10.0...22000]

[ApoComponents.NTamd64.10.0...16299]
%RealtekAPO% = ApoInstall, SWC\VEN_10EC&AID_0001

[ApoInstall]
CopyFiles = ApoFiles

[ApoInstall.Services]
AddService = , 0x00000002, ApoService
"#;

    #[test]
    fn aplikabilitas_inf_realtek_per_build() {
        let info = analyze_inf("RealtekAPO.inf", REALTEK_APO_INF);
        assert!(!info.is_null);
        assert!(info.has_catalog_file);
        assert_eq!(info.driver_ver.as_deref(), Some("12.0.6000.1905"));
        assert_eq!(info.models.len(), 2);
        let hwids = vec!["SWC\\VEN_10EC&AID_0001".to_string()];
        // Build 26300: section ...22000 kosong yang berlaku,
        // ditolak sebelum uninstall dengan alasan tidak ada
        // model untuk build ini.
        match inf_applicability(&info, &hwids, "amd64", 26300) {
            Applicability::NotApplicable(reason) => {
                assert!(reason.contains("22000"), "alasan: {}", reason);
                assert!(reason.contains("no model"), "alasan: {}", reason);
            }
            other => panic!("build 26300 harus ditolak: {:?}", other),
        }
        let err = validate_package_for_device(
            std::slice::from_ref(&info),
            "12.0.6000.1905",
            &hwids,
            "amd64",
            Some(26300),
        )
        .unwrap_err();
        assert!(err.contains("no model for this Windows build 26300"), "{}", err);
        assert!(err.contains("not touched"), "{}", err);
        // Build lama di bawah 22000: section ...16299 berlaku
        // dan modelnya cocok, paket diterima.
        assert!(matches!(
            inf_applicability(&info, &hwids, "amd64", 19045),
            Applicability::Applicable(_)
        ));
        assert_eq!(
            validate_package_for_device(
                std::slice::from_ref(&info),
                "12.0.6000.1905",
                &hwids,
                "amd64",
                Some(19045),
            )
            .unwrap(),
            vec![0]
        );
        // Arsitektur salah: tidak ada section yang berlaku.
        assert!(matches!(
            inf_applicability(&info, &hwids, "arm64", 19045),
            Applicability::NotApplicable(_)
        ));
    }

    #[test]
    fn aplikabilitas_inf_normal_dan_section_baru_berisi() {
        // INF normal tanpa dekorasi build: model VEN/DEV cocok
        // dengan HWID device yang lebih spesifik (SUBSYS/REV).
        let normal = analyze_inf("heci.inf", NORMAL_INF);
        let hwids = vec!["PCI\\VEN_8086&DEV_A360&SUBSYS_139F1025&REV_10".to_string()];
        assert!(matches!(
            inf_applicability(&normal, &hwids, "amd64", 26300),
            Applicability::Applicable(_)
        ));
        // Model di section 22000: build 26300 diterima, build
        // 19045 ditolak karena section-nya belum berlaku dan
        // tidak ada section lain.
        let baru = analyze_inf(
            "baru.inf",
            "[Version]\nCatalogFile=baru.cat\nDriverVer=01/01/2026,2.0.0.0\n[SourceDisksFiles]\nx.sys=1\n[Manufacturer]\n%V%=M,NTamd64.10.0...22000\n[M.NTamd64.10.0...22000]\n%D%=Install,PCI\\VEN_8086&DEV_A360\n[Install]\nCopyFiles=F\n[Install.Services]\nAddService=x,0x2,S\n",
        );
        assert!(matches!(
            inf_applicability(&baru, &hwids, "amd64", 26300),
            Applicability::Applicable(_)
        ));
        assert!(matches!(
            inf_applicability(&baru, &hwids, "amd64", 19045),
            Applicability::NotApplicable(_)
        ));
        // Bentuk build maksimum ..22000: berlaku sampai 22000.
        let maks = parse_decoration("NTamd64.10.0..22000");
        assert_eq!(maks.max_build, Some(22000));
        assert!(maks.applies_to("amd64", 19045));
        assert!(!maks.applies_to("amd64", 26300));
        let min = parse_decoration("NTamd64.10.0...22000");
        assert_eq!(min.min_build, Some(22000));
        assert!(min.applies_to("amd64", 26300));
        assert!(!min.applies_to("amd64", 19045));
        assert!(parse_decoration("NTamd64").applies_to("amd64", 26300));
        assert!(!parse_decoration("NTx86").applies_to("amd64", 26300));
        // INF tanpa models section: tidak ditolak aplikabilitas.
        let ext = analyze_inf(
            "ext.inf",
            "[Version]\nCatalogFile=ext.cat\nDriverVer=01/01/2026,2.0.0.0\n[ExtInstall]\nAddReg=R\n",
        );
        assert_eq!(
            inf_applicability(&ext, &hwids, "amd64", 26300),
            Applicability::NoModels
        );
        // Fungsional versi cocok tetapi tanpa CatalogFile:
        // tidak tertandatangani, ditolak sebelum uninstall.
        let unsigned = analyze_inf(
            "unsigned.inf",
            "[Version]\nDriverVer=01/01/2026,2.0.0.0\n[SourceDisksFiles]\nx.sys=1\n[Manufacturer]\n%V%=M,NTamd64\n[M.NTamd64]\n%D%=Install,PCI\\VEN_8086&DEV_A360\n[Install]\nCopyFiles=F\n",
        );
        let err = validate_package_for_device(
            std::slice::from_ref(&unsigned),
            "2.0.0.0",
            &hwids,
            "amd64",
            Some(26300),
        )
        .unwrap_err();
        assert!(err.contains("not a signed"), "{}", err);
    }

    #[test]
    fn rencana_urutan_component_vs_hardware() {
        let mut component = device(DeviceStatus::Ok, "11.0.6000.1062", "oem78.inf");
        component.name = "Realtek Audio Effects Component".to_string();
        component.instance_id =
            "SWD\\DRIVERENUM\\{GUID}#SWC\\VEN_10EC&AID_0001&4&1&0".to_string();
        assert!(is_software_component(&component));
        assert_eq!(install_plan(&component), InstallPlan::ComponentStageFirst);
        let mut hardware = device(DeviceStatus::Ok, "2632.10.6.0", "oem53.inf");
        hardware.class = "System".to_string();
        hardware.instance_id = "PCI\\VEN_8086&DEV_A360\\3&11583659&0&B0".to_string();
        assert!(!is_software_component(&hardware));
        assert_eq!(install_plan(&hardware), InstallPlan::HardwareClean);
        // Kelas kosong tetapi instance SWD\\DRIVERENUM tetap
        // component.
        hardware.class = String::new();
        hardware.instance_id = "SWD\\DRIVERENUM\\OEM_X&4&1&0".to_string();
        assert_eq!(install_plan(&hardware), InstallPlan::ComponentStageFirst);
    }

    #[test]
    fn parse_published_name_pnputil() {
        // Keluaran persis kasus Realtek: paket terstage oem19
        // tanpa baris installed on device.
        let output = "Microsoft PnP Utility\n\nAdding driver package:  RealtekAPO.inf\nDriver package added successfully. (Already exists in the system)\nPublished Name:         oem19.inf\nTotal driver packages:  1\n";
        assert_eq!(parse_published_name(output).as_deref(), Some("oem19.inf"));
        assert_eq!(parse_published_name("no published name here"), None);
    }

    #[test]
    fn decode_inf_utf16() {
        let text = "[Version]\r\nDriverVer=01/01/2026,1.2.3.4\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let info = analyze_inf("x.inf", &decode_inf_bytes(&bytes));
        assert_eq!(info.driver_ver.as_deref(), Some("1.2.3.4"));
    }

    #[test]
    fn rencana_cadangan_dan_abort_tanpa_backup() {
        use DeviceStatus::*;
        assert_eq!(
            backup_requirement(Ok, "2632.10.6.0", "oem53.inf").unwrap(),
            BackupPlan::ExportOem
        );
        assert_eq!(
            backup_requirement(Ok, "10.0.1", "machine.inf").unwrap(),
            BackupPlan::InboxKnown
        );
        assert_eq!(
            backup_requirement(MissingDriver, "", "").unwrap(),
            BackupPlan::AdditiveNoDriver
        );
        // Kasus DAL: device OK, versi dan INF kosong. Dulu jalan
        // remove-device tanpa backup; sekarang abort.
        assert!(backup_requirement(Ok, "", "").is_err());
        assert!(backup_requirement(Problem, "", "").is_err());
        assert!(backup_requirement(MissingDriver, "1.0", "").is_err());
    }

    fn device(status: DeviceStatus, version: &str, inf: &str) -> Device {
        Device {
            name: "Intel(R) Dynamic Application Loader Host Interface".to_string(),
            class: "SoftwareComponent".to_string(),
            status,
            problem_code: 0,
            instance_id: "SWD\\DRIVERENUM\\OEM_DAL_COMPONENT&4&6B04085&1".to_string(),
            hardware_ids: vec!["SWC\\3C4852D6-D47B-4F46-B05E-B5EDC1AA440E".to_string()],
            compatible_ids: Vec::new(),
            driver_version: version.to_string(),
            driver_date: String::new(),
            driver_provider: "Intel".to_string(),
            inf_name: inf.to_string(),
        }
    }

    #[test]
    fn preflight_tolak_downgrade_dan_versi_tak_diketahui() {
        // DAL sebenarnya 1.48.2026.223, katalog 1.46.2024.221
        // lebih lama: ditolak sebelum unduh/uninstall.
        assert!(preflight(
            &device(DeviceStatus::Ok, "1.48.2026.223", "oem3.inf"),
            "1.46.2024.221"
        )
        .is_err());
        // Versi tidak diketahui pada device OK: ditolak.
        assert!(preflight(&device(DeviceStatus::Ok, "", ""), "1.46.2024.221").is_err());
        // Kandidat benar-benar lebih baru dengan paket OEM: jalan.
        assert_eq!(
            preflight(
                &device(DeviceStatus::Ok, "1.48.2026.223", "oem3.inf"),
                "1.49.2026.300"
            )
            .unwrap(),
            BackupPlan::ExportOem
        );
        // Device tanpa driver: aditif.
        assert_eq!(
            preflight(&device(DeviceStatus::MissingDriver, "", ""), "1.0").unwrap(),
            BackupPlan::AdditiveNoDriver
        );
    }

    #[test]
    fn parse_baris_signed_driver() {
        let rows = parse_signed_driver_lines(
            "SWD\\DRIVERENUM\\OEM_DAL_COMPONENT&4&6B04085&0|1.48.2026.223|oem3.inf\r\nPCI\\VEN_8086&DEV_A360\\3&1&0&B0|2632.10.6.0|oem53.inf\r\n",
        );
        assert_eq!(rows.len(), 2);
        // Verify untuk instance &1 menemukan baris &0 yang sama
        // komponennya, bukan 'none' palsu.
        let picked = pick_signed_driver(
            &rows,
            "SWD\\DRIVERENUM\\{BABE2782-EB1B-46A7-871A-F043D3200542}#OEM_DAL_COMPONENT&4&6B04085&1",
        )
        .unwrap();
        assert_eq!(picked.driver_version, "1.48.2026.223");
    }

    #[test]
    fn base64_sha256() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
    }
}

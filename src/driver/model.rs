//! Model data dan fungsi murni: normalisasi hardware ID,
//! perbandingan versi, dan parsing hasil scan Windows.

use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceStatus {
    Ok,
    Problem,
    MissingDriver,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub class: String,
    pub status: DeviceStatus,
    pub problem_code: u32,
    pub instance_id: String,
    pub hardware_ids: Vec<String>,
    pub compatible_ids: Vec<String>,
    pub driver_version: String,
    pub driver_date: String,
    pub driver_provider: String,
    pub inf_name: String,
}

impl Device {
    /// Hardware ID paling spesifik yang layak dicari di katalog.
    pub fn primary_hwid(&self) -> Option<&str> {
        self.hardware_ids.first().map(|s| s.as_str())
    }
}

/// Rapikan hardware ID: huruf besar, tanpa spasi, tanpa garis
/// miring terbalik ganda. Bentuk aslinya tetap dipertahankan.
pub fn normalize_hwid(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_backslash = false;
    for ch in raw.trim().chars() {
        if ch == ' ' || ch == '\t' {
            continue;
        }
        if ch == '\\' {
            if prev_backslash {
                continue;
            }
            prev_backslash = true;
        } else {
            prev_backslash = false;
        }
        out.extend(ch.to_uppercase());
    }
    out
}

/// Variasi pencarian dari yang paling spesifik ke paling umum.
/// Katalog Microsoft sering tidak menemukan ID dengan SUBSYS
/// dan REV, jadi kita longgarkan bertahap.
pub fn hwid_variants(raw: &str) -> Vec<String> {
    let full = normalize_hwid(raw);
    let mut variants = vec![full.clone()];
    // Buang &REV_xxxx dan &SUBSYS_xxxx.
    let mut trimmed = full.clone();
    for marker in ["&SUBSYS_", "&REV_"] {
        if let Some(pos) = trimmed.find(marker) {
            trimmed.truncate(pos);
        }
    }
    if trimmed != full && !trimmed.is_empty() {
        variants.push(trimmed.clone());
    }
    // Bentuk VEN dan DEV saja, misalnya PCI\VEN_10DE&DEV_1F99.
    if let Some(dev_end) = find_dev_end(&trimmed) {
        let ven_dev = trimmed[..dev_end].to_string();
        if !variants.contains(&ven_dev) {
            variants.push(ven_dev);
        }
    }
    variants
}

fn find_dev_end(s: &str) -> Option<usize> {
    let dev = s.find("&DEV_")?;
    let start = dev + 5;
    let mut end = start;
    for ch in s[start..].chars() {
        if ch.is_ascii_alphanumeric() {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end > start {
        Some(end)
    } else {
        None
    }
}

/// Tombol clean install hanya untuk kandidat yang benar-benar lebih
/// baru, atau device yang memang tidak punya driver (MissingDriver).
/// Versi terpasang kosong pada device yang statusnya OK/Bermasalah
/// berarti versi TIDAK DIKETAHUI, bukan tidak ada driver: kasus DAL
/// di the test machine 2026-12-23, versi terbaca kosong padahal terpasang
/// 1.48.2026.223, lalu katalog 1.46.2024.221 yang lebih lama
/// ditawarkan sebagai update. Itu tidak boleh terulang.
pub fn clean_install_available(status: DeviceStatus, installed: &str, candidate: &str) -> bool {
    if candidate.trim().is_empty() {
        return false;
    }
    if installed.trim().is_empty() {
        return status == DeviceStatus::MissingDriver;
    }
    compare_versions(candidate, installed) == Ordering::Greater
}

/// True bila versi terpasang tidak diketahui padahal device punya
/// driver (status bukan MissingDriver). Keadaan ini harus tampil
/// jujur di UI, bukan dihitung missing atau update.
pub fn installed_version_unknown(status: DeviceStatus, installed: &str) -> bool {
    installed.trim().is_empty() && status != DeviceStatus::MissingDriver
}

/// Keadaan tombol Download and clean install di sebelah Find
/// driver. Tombolnya SELALU dirender; keadaan ini hanya menentukan
/// aktif atau tidak dan petunjuk apa yang tampil di bawahnya.
/// Dulu tombol hanya dirender bila kandidat terpilih, jadi saat
/// kandidat kosong tombolnya hilang sama sekali dan Imanuel tidak
/// pernah melihatnya (tes ASUS 2026-12-20).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CleanInstallButton {
    /// Belum ada device/kandidat terpilih: nonaktif + petunjuk.
    DisabledNoCandidate,
    /// Kandidat sama/lebih lama: nonaktif + alasan jujur.
    DisabledNotNewer,
    /// Versi terpasang tidak diketahui: nonaktif + alasan jujur.
    /// Clean install tidak boleh jalan buta tanpa tahu versi dan
    /// paket driver yang sedang terpasang.
    DisabledUnknownVersion,
    /// Kandidat lebih baru: aktif, klik membuka konfirmasi.
    Ready,
    /// Menunggu konfirmasi eksplisit pengguna.
    Confirming,
    /// Clean install sedang berjalan.
    Installing,
}

pub fn clean_install_button_state(
    has_candidate: bool,
    newer: bool,
    unknown_version: bool,
    installing: bool,
    confirming: bool,
) -> CleanInstallButton {
    if installing {
        CleanInstallButton::Installing
    } else if confirming && has_candidate && newer && !unknown_version {
        CleanInstallButton::Confirming
    } else if !has_candidate {
        CleanInstallButton::DisabledNoCandidate
    } else if unknown_version {
        CleanInstallButton::DisabledUnknownVersion
    } else if !newer {
        CleanInstallButton::DisabledNotNewer
    } else {
        CleanInstallButton::Ready
    }
}

/// Tinggi daftar kandidat responsif: sisakan ruang untuk tautan
/// unduhan di bawahnya supaya terlihat tanpa scroll panel,
/// termasuk di 1366x768. Tombol clean install sudah pindah ke
/// sebelah Find driver di atas daftar, tidak lagi bergantung
/// pada ruang di bawah daftar. Di layar besar daftar tumbuh.
pub fn candidate_list_height(available: f32) -> f32 {
    (available - 190.0).clamp(80.0, 420.0)
}

/// Bandingkan versi driver bertitik, misalnya 32.0.15.9652.
/// Bagian non-angka diabaikan, bagian yang hilang dianggap 0.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let pa: Vec<u64> = a
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect();
    let pb: Vec<u64> = b
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// Ubah tanggal katalog M/D/YYYY menjadi kunci urut YYYYMMDD.
pub fn catalog_date_key(date: &str) -> u32 {
    let parts: Vec<&str> = date.trim().split('/').collect();
    if parts.len() != 3 {
        return 0;
    }
    let m: u32 = parts[0].parse().unwrap_or(0);
    let d: u32 = parts[1].parse().unwrap_or(0);
    let y: u32 = parts[2].parse().unwrap_or(0);
    y * 10000 + m * 100 + d
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateState {
    NotChecked,
    Checking,
    UpdateAvailable,
    UpToDate,
    Missing,
    NoCatalog,
    CheckFailed,
    Skipped,
    /// Device punya driver tetapi versinya tidak terbaca. Bukan
    /// missing, bukan update: perbandingan tidak bisa dilakukan.
    UnknownVersion,
}

/// Klasifikasi dari versi terpasang vs versi katalog terbaik.
/// Versi katalog kosong tidak pernah diklaim lebih baru. Versi
/// terpasang kosong pada device berdriver adalah UnknownVersion,
/// bukan Missing (kasus DAL the test machine 2026-12-23).
pub fn classify_update(
    status: DeviceStatus,
    installed: &str,
    catalog: Option<&str>,
) -> UpdateState {
    if status == DeviceStatus::MissingDriver {
        return UpdateState::Missing;
    }
    if installed.trim().is_empty() {
        return UpdateState::UnknownVersion;
    }
    match catalog {
        None => UpdateState::NoCatalog,
        Some(v) if v.trim().is_empty() => UpdateState::NoCatalog,
        Some(v) => {
            if compare_versions(v, installed) == Ordering::Greater {
                UpdateState::UpdateAvailable
            } else {
                UpdateState::UpToDate
            }
        }
    }
}

/// Hasil keseluruhan cek katalog otomatis. Query yang gagal tidak
/// boleh ditelan: 0 update dari puluhan HWID yang semuanya gagal
/// adalah cek GAGAL, bukan "tidak ada update" (the test machine
/// 2026-12-23: 67 HWID, ringkasan 0/0/0 padahal update yang
/// sebelumnya ketemu ikut hilang).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckOutcome {
    /// Semua query berhasil. Nol update berarti memang tidak ada.
    Complete,
    /// Sebagian query gagal: hasil tidak lengkap.
    Incomplete,
    /// Tidak ada satu pun query yang berhasil.
    Failed,
}

pub fn classify_check_outcome(total: usize, succeeded: usize, failed: usize) -> CheckOutcome {
    if total == 0 {
        return CheckOutcome::Complete;
    }
    if succeeded == 0 {
        return CheckOutcome::Failed;
    }
    if failed > 0 || succeeded + failed < total {
        return CheckOutcome::Incomplete;
    }
    CheckOutcome::Complete
}

// ---------- Pencocokan Win32_PnPSignedDriver ----------

/// Satu baris Win32_PnPSignedDriver dari scan.
#[derive(Clone, Debug, Default)]
pub struct SignedDriver {
    pub device_id: String,
    pub device_name: String,
    pub driver_version: String,
    pub driver_date: String,
    pub driver_provider: String,
    pub inf_name: String,
}

fn normalize_instance_id(raw: &str) -> String {
    raw.trim().to_ascii_uppercase()
}

/// Buang segmen {GUID}# sesudah DRIVERENUM\: bentuk
/// SWD\DRIVERENUM\{BABE...}#OEM_DAL_COMPONENT&4&...&1 dan
/// SWD\DRIVERENUM\OEM_DAL_COMPONENT&4&...&1 adalah komponen
/// yang sama, tetapi join exact DeviceID tidak pernah cocok
/// di antara keduanya. Itulah sebab versi DAL terbaca kosong.
fn strip_guid_segment(id: &str) -> String {
    if let Some(pos) = id.find("\\{") {
        if let Some(hash) = id[pos..].find("}#") {
            return format!("{}{}", &id[..pos + 1], &id[pos + hash + 2..]);
        }
    }
    id.to_string()
}

/// Buang indeks instance terakhir &<angka>: sesudah remove-device
/// dan install ulang, komponen yang sama bisa muncul sebagai &0
/// padahal sebelumnya &1 (kasus DAL), jadi verify exact ID
/// melaporkan 'none' palsu.
fn strip_instance_suffix(id: &str) -> String {
    if let Some(pos) = id.rfind('&') {
        let tail = &id[pos + 1..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
            return id[..pos].to_string();
        }
    }
    id.to_string()
}

/// Tingkat kecocokan dua instance ID: 0 exact, 1 beda segmen
/// GUID saja, 2 beda GUID dan/atau indeks instance. None bila
/// bukan device/komponen yang sama.
pub fn instance_match_tier(a: &str, b: &str) -> Option<u8> {
    let a = normalize_instance_id(a);
    let b = normalize_instance_id(b);
    if a.is_empty() || b.is_empty() {
        return None;
    }
    if a == b {
        return Some(0);
    }
    let (a1, b1) = (strip_guid_segment(&a), strip_guid_segment(&b));
    if a1 == b1 {
        return Some(1);
    }
    if strip_instance_suffix(&a1) == strip_instance_suffix(&b1) {
        return Some(2);
    }
    None
}

/// Pilih baris signed driver untuk satu instance: tingkat
/// kecocokan terbaik menang; di tingkat yang sama versi
/// tertinggi yang dipilih supaya hasilnya deterministik.
pub fn pick_signed_driver<'a>(
    rows: &'a [SignedDriver],
    instance_id: &str,
) -> Option<&'a SignedDriver> {
    let mut best: Option<(u8, &SignedDriver)> = None;
    for row in rows {
        if row.driver_version.trim().is_empty() && row.inf_name.trim().is_empty() {
            continue;
        }
        let Some(tier) = instance_match_tier(instance_id, &row.device_id) else {
            continue;
        };
        let better = match best {
            None => true,
            Some((best_tier, best_row)) => {
                tier < best_tier
                    || (tier == best_tier
                        && compare_versions(&row.driver_version, &best_row.driver_version)
                            == Ordering::Greater)
            }
        };
        if better {
            best = Some((tier, row));
        }
    }
    best.map(|(_, row)| row)
}

/// Parse keluaran JSON dari skrip scan PowerShell.
/// Skrip mengeluarkan array objek dengan field tetap.
pub fn parse_scan_json(text: &str) -> Result<(SystemInfo, Vec<Device>), String> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("JSON scan tidak valid: {}", e))?;
    // Bentuk baru: {"Computer": {...}, "Devices": [...]}.
    // Bentuk lama array polos tetap diterima untuk pengujian.
    let (system, items) = match &value {
        serde_json::Value::Array(a) => (SystemInfo::default(), a.clone()),
        serde_json::Value::Object(_) => {
            let system = value
                .get("Computer")
                .map(parse_system_info)
                .unwrap_or_default();
            let items = match value.get("Devices") {
                Some(serde_json::Value::Array(a)) => a.clone(),
                _ => vec![value.clone()],
            };
            (system, items)
        }
        _ => return Err("JSON scan bukan array objek".to_string()),
    };
    let mut devices = Vec::new();
    for item in &items {
        let get = |key: &str| -> String {
            item.get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let problem_code = item
            .get("ProblemCode")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let raw_status = get("Status");
        let driver_version = get("DriverVersion");
        // Kode 28 di Windows: driver untuk device ini tidak terpasang.
        let status = if problem_code == 28 || (driver_version.is_empty() && raw_status != "OK") {
            DeviceStatus::MissingDriver
        } else if problem_code != 0 || raw_status != "OK" {
            DeviceStatus::Problem
        } else {
            DeviceStatus::Ok
        };
        let hardware_ids = match item.get("HardwareIDs") {
            Some(serde_json::Value::Array(a)) => a
                .iter()
                .filter_map(|v| v.as_str())
                .map(normalize_hwid)
                .filter(|s| !s.is_empty())
                .collect(),
            Some(serde_json::Value::String(s)) => vec![normalize_hwid(s)],
            _ => Vec::new(),
        };
        let compatible_ids = match item.get("CompatibleIDs") {
            Some(serde_json::Value::Array(a)) => a
                .iter()
                .filter_map(|v| v.as_str())
                .map(normalize_hwid)
                .filter(|s| !s.is_empty())
                .collect(),
            Some(serde_json::Value::String(s)) => vec![normalize_hwid(s)],
            _ => Vec::new(),
        };
        let name = get("Name");
        if name.is_empty() {
            continue;
        }
        devices.push(Device {
            name,
            class: get("Class"),
            status,
            problem_code,
            instance_id: get("InstanceId"),
            hardware_ids,
            compatible_ids,
            driver_version,
            driver_date: get("DriverDate"),
            driver_provider: get("DriverProvider"),
            inf_name: get("InfName"),
        });
    }
    // Gabungkan daftar Win32_PnPSignedDriver terpisah. Join exact
    // DeviceID di skrip scan gagal untuk SoftwareComponent yang
    // bentuk ID-nya beda segmen {GUID}# (kasus DAL), jadi field
    // kosong diisi dari baris signed driver yang cocok longgar.
    let signed: Vec<SignedDriver> = match value.get("Drivers") {
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .map(|item| {
                let get = |key: &str| -> String {
                    item.get(key)
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string()
                };
                SignedDriver {
                    device_id: get("DeviceID"),
                    device_name: get("DeviceName"),
                    driver_version: get("DriverVersion"),
                    driver_date: get("DriverDate"),
                    driver_provider: get("DriverProvider"),
                    inf_name: get("InfName"),
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    if !signed.is_empty() {
        for device in &mut devices {
            if !device.driver_version.is_empty() && !device.inf_name.is_empty() {
                continue;
            }
            if let Some(row) = pick_signed_driver(&signed, &device.instance_id) {
                if device.driver_version.is_empty() {
                    device.driver_version = row.driver_version.clone();
                }
                if device.driver_date.is_empty() {
                    device.driver_date = row.driver_date.clone();
                }
                if device.driver_provider.is_empty() {
                    device.driver_provider = row.driver_provider.clone();
                }
                if device.inf_name.is_empty() {
                    device.inf_name = row.inf_name.clone();
                }
                if device.status == DeviceStatus::MissingDriver
                    && device.problem_code != 28
                    && !device.driver_version.is_empty()
                {
                    device.status = if device.problem_code != 0 {
                        DeviceStatus::Problem
                    } else {
                        DeviceStatus::Ok
                    };
                }
            }
        }
    }
    // Masalah dan driver hilang di atas, lalu urut nama.
    devices.sort_by(|a, b| {
        let rank = |d: &Device| match d.status {
            DeviceStatus::MissingDriver => 0,
            DeviceStatus::Problem => 1,
            DeviceStatus::Ok => 2,
        };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });
    Ok((system, devices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisasi_hwid() {
        assert_eq!(
            normalize_hwid(" pci\\\\ven_10de&dev_1f99 "),
            "PCI\\VEN_10DE&DEV_1F99"
        );
    }

    #[test]
    fn variasi_hwid_melonggar_bertahap() {
        let v = hwid_variants("PCI\\VEN_10DE&DEV_1F99&SUBSYS_3A2B1462&REV_A1");
        assert_eq!(v[0], "PCI\\VEN_10DE&DEV_1F99&SUBSYS_3A2B1462&REV_A1");
        assert_eq!(v[1], "PCI\\VEN_10DE&DEV_1F99");
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn variasi_hwid_usb() {
        let v = hwid_variants("USB\\VID_0BDA&PID_8153&REV_3000");
        assert_eq!(v[0], "USB\\VID_0BDA&PID_8153&REV_3000");
        assert_eq!(v[1], "USB\\VID_0BDA&PID_8153");
    }

    #[test]
    fn banding_versi() {
        assert_eq!(
            compare_versions("32.0.16.1091", "32.0.15.9652"),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("10.79.50.1003", "10.79.50.1003"),
            Ordering::Equal
        );
        assert_eq!(compare_versions("1.0", "1.0.1"), Ordering::Less);
        assert_eq!(compare_versions("", "1"), Ordering::Less);
    }

    #[test]
    fn clean_install_hanya_kandidat_lebih_baru() {
        use DeviceStatus::*;
        assert!(clean_install_available(Ok, "10.0.1", "10.0.2"));
        // Device memang tanpa driver: install aditif boleh.
        assert!(clean_install_available(MissingDriver, "", "10.0.2"));
        assert!(!clean_install_available(Ok, "10.0.2", "10.0.2"));
        assert!(!clean_install_available(Ok, "10.0.3", "10.0.2"));
        // Kasus DAL the test machine 2026-12-23: versi kosong pada device
        // OK bukan berarti tidak ada driver. Downgrade katalog
        // 1.46.2024.221 atas 1.48.2026.223 tidak boleh ditawarkan,
        // dan versi tidak diketahui tidak boleh clean install.
        assert!(!clean_install_available(Ok, "", "1.46.2024.221"));
        assert!(!clean_install_available(Problem, "", "1.46.2024.221"));
        assert!(!clean_install_available(
            Ok,
            "1.48.2026.223",
            "1.46.2024.221"
        ));
        assert!(installed_version_unknown(Ok, ""));
        assert!(!installed_version_unknown(MissingDriver, ""));
        assert!(!installed_version_unknown(Ok, "1.48.2026.223"));
    }

    #[test]
    fn keadaan_tombol_clean_install_selalu_ada() {
        use super::CleanInstallButton::*;
        // Belum ada kandidat: tombol tetap ada, nonaktif.
        assert_eq!(
            clean_install_button_state(false, false, false, false, false),
            DisabledNoCandidate
        );
        // Kandidat sama/lebih lama: nonaktif dengan alasan.
        assert_eq!(
            clean_install_button_state(true, false, false, false, false),
            DisabledNotNewer
        );
        // Versi terpasang tidak diketahui: nonaktif, alasan sendiri,
        // mengalahkan kesan "lebih baru" dari versi kosong.
        assert_eq!(
            clean_install_button_state(true, true, true, false, false),
            DisabledUnknownVersion
        );
        assert_eq!(
            clean_install_button_state(true, true, true, false, true),
            DisabledUnknownVersion
        );
        // Kandidat lebih baru: aktif.
        assert_eq!(
            clean_install_button_state(true, true, false, false, false),
            Ready
        );
        // Konfirmasi dan berjalan mengalahkan keadaan lain.
        assert_eq!(
            clean_install_button_state(true, true, false, false, true),
            Confirming
        );
        assert_eq!(
            clean_install_button_state(true, true, false, true, true),
            Installing
        );
        // Konfirmasi basi tanpa kandidat tidak mengaktifkan apa pun.
        assert_eq!(
            clean_install_button_state(false, false, false, false, true),
            DisabledNoCandidate
        );
    }

    #[test]
    fn hasil_cek_katalog_gagal_tidak_ditelan() {
        // Semua berhasil, nol update: memang tidak ada update.
        assert_eq!(classify_check_outcome(67, 67, 0), CheckOutcome::Complete);
        // Kasus the test machine 2026-12-23: 67 HWID, 0/0/0. Itu cek
        // gagal, bukan semua up to date.
        assert_eq!(classify_check_outcome(67, 0, 67), CheckOutcome::Failed);
        assert_eq!(classify_check_outcome(67, 0, 0), CheckOutcome::Failed);
        // Sebagian gagal: tidak lengkap, hasil yang ada tetap sah
        // tetapi tidak boleh diklaim menyeluruh.
        assert_eq!(
            classify_check_outcome(67, 60, 7),
            CheckOutcome::Incomplete
        );
        assert_eq!(classify_check_outcome(0, 0, 0), CheckOutcome::Complete);
    }

    #[test]
    fn cocok_instance_software_component() {
        let dengan_guid =
            "SWD\\DRIVERENUM\\{BABE2782-EB1B-46A7-871A-F043D3200542}#OEM_DAL_COMPONENT&4&6B04085&1";
        let tanpa_guid = "SWD\\DRIVERENUM\\OEM_DAL_COMPONENT&4&6B04085&1";
        let indeks_lain = "SWD\\DRIVERENUM\\OEM_DAL_COMPONENT&4&6B04085&0";
        assert_eq!(instance_match_tier(dengan_guid, dengan_guid), Some(0));
        assert_eq!(instance_match_tier(dengan_guid, tanpa_guid), Some(1));
        // Verify sesudah install: instance berubah &1 menjadi &0.
        assert_eq!(instance_match_tier(dengan_guid, indeks_lain), Some(2));
        assert_eq!(
            instance_match_tier(dengan_guid, "SWD\\DRIVERENUM\\OEM_LAIN&4&6B04085&1"),
            None
        );
        assert_eq!(
            instance_match_tier("PCI\\VEN_8086&DEV_A360\\3&1&0&B0", tanpa_guid),
            None
        );
        let rows = vec![
            SignedDriver {
                device_id: tanpa_guid.to_string(),
                driver_version: "1.48.2026.223".to_string(),
                inf_name: "oem3.inf".to_string(),
                ..Default::default()
            },
            SignedDriver {
                device_id: "SWD\\DRIVERENUM\\OEM_LAIN&4&6B04085&1".to_string(),
                driver_version: "9.9.9.9".to_string(),
                inf_name: "oem9.inf".to_string(),
                ..Default::default()
            },
        ];
        let picked = pick_signed_driver(&rows, dengan_guid).unwrap();
        assert_eq!(picked.driver_version, "1.48.2026.223");
        assert_eq!(picked.inf_name, "oem3.inf");
    }

    #[test]
    fn parse_scan_isi_versi_dal_dari_signed_driver() {
        // Bentuk persis kasus DAL: PnPEntity ber-GUID, versi dan
        // INF kosong dari join exact, signed driver tanpa GUID.
        let json = r#"{"Computer":{},"Devices":[
          {"Name":"Intel(R) Dynamic Application Loader Host Interface","Class":"SoftwareComponent","Status":"OK","ProblemCode":0,
           "InstanceId":"SWD\\DRIVERENUM\\{BABE2782-EB1B-46A7-871A-F043D3200542}#OEM_DAL_COMPONENT&4&6B04085&1",
           "HardwareIDs":["SWC\\3C4852D6-D47B-4F46-B05E-B5EDC1AA440E"],
           "DriverVersion":"","DriverDate":"","DriverProvider":"","InfName":""}
        ],"Drivers":[
          {"DeviceID":"SWD\\DRIVERENUM\\OEM_DAL_COMPONENT&4&6B04085&1",
           "DeviceName":"Intel(R) Dynamic Application Loader Host Interface",
           "DriverVersion":"1.48.2026.223","DriverDate":"2026-02-23",
           "DriverProvider":"Intel","InfName":"oem3.inf"}
        ]}"#;
        let (_system, devices) = parse_scan_json(json).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].driver_version, "1.48.2026.223");
        assert_eq!(devices[0].inf_name, "oem3.inf");
        assert_eq!(devices[0].status, DeviceStatus::Ok);
        // Katalog yang lebih lama tidak lagi jadi update.
        assert_eq!(
            classify_update(
                devices[0].status,
                &devices[0].driver_version,
                Some("1.46.2024.221")
            ),
            UpdateState::UpToDate
        );
    }

    #[test]
    fn tinggi_kandidat_1366x768_sisakan_tombol() {
        // Panel detail ASUS: ruang tersisa kira-kira 330px setelah
        // judul, info driver, dan baris Find driver + clean
        // install. Daftar menyisakan 190px untuk tautan unduhan.
        assert_eq!(candidate_list_height(330.0), 140.0);
        assert!(candidate_list_height(330.0) + 190.0 <= 330.0);
        // 1080p: daftar tumbuh, tidak dikunci kecil.
        assert_eq!(candidate_list_height(650.0), 420.0);
        assert_eq!(candidate_list_height(200.0), 80.0);
    }

    #[test]
    fn kunci_tanggal_katalog() {
        assert_eq!(catalog_date_key("7/28/2026"), 20260728);
        assert_eq!(catalog_date_key(""), 0);
    }

    #[test]
    fn parse_scan_dan_status() {
        let json = r#"[
          {"Name":"NVIDIA GeForce GTX 1650","Class":"Display","Status":"OK","ProblemCode":0,
           "InstanceId":"PCI\\VEN_10DE&DEV_1F99","HardwareIDs":["PCI\\VEN_10DE&DEV_1F99&SUBSYS_00000000"],
           "DriverVersion":"32.0.15.9652","DriverDate":"2026-01-15","DriverProvider":"NVIDIA","InfName":"oem12.inf"},
          {"Name":"Unknown device","Class":"","Status":"Error","ProblemCode":28,
           "InstanceId":"PCI\\VEN_8086&DEV_9D3A","HardwareIDs":"PCI\\VEN_8086&DEV_9D3A",
           "DriverVersion":"","DriverDate":"","DriverProvider":"","InfName":""}
        ]"#;
        let (_system, devices) = parse_scan_json(json).unwrap();
        assert_eq!(devices.len(), 2);
        // Driver hilang tampil duluan.
        assert_eq!(devices[0].status, DeviceStatus::MissingDriver);
        assert_eq!(devices[1].status, DeviceStatus::Ok);
        assert_eq!(devices[1].driver_version, "32.0.15.9652");
    }
}

// ---------- Info sistem dan serial ----------

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub manufacturer: String,
    pub model: String,
    pub serial: String,
    pub windows: String,
    pub cpu: String,
    pub ram: String,
    pub gpu: String,
}

/// Nilai serial sampah bawaan OEM, bukan serial asli.
pub fn is_junk_serial(raw: &str) -> bool {
    let v = raw.trim().to_lowercase();
    v.is_empty()
        || v == "to be filled by o.e.m."
        || v == "to be filled by o.e.m"
        || v == "default string"
        || v == "0123456789"
        || v == "123456789"
        || v == "none"
        || v == "n/a"
        || v == "unknown"
        || v == "system serial number"
        || v.chars().all(|c| c == '0' || c == 'x' || c == '.')
}

/// Pilih serial pertama yang bukan sampah dari kandidat WMI.
pub fn pick_serial(candidates: &[&str]) -> String {
    for c in candidates {
        if !is_junk_serial(c) {
            return c.trim().to_string();
        }
    }
    String::new()
}

/// Samarkan serial: 2 karakter awal dan akhir saja.
/// Serial tidak pernah ditulis utuh ke log.
pub fn mask_serial(serial: &str) -> String {
    let chars: Vec<char> = serial.trim().chars().collect();
    if chars.len() <= 4 {
        return "*".repeat(chars.len().max(1));
    }
    format!(
        "{}{}{}",
        chars[..2].iter().collect::<String>(),
        "*".repeat(chars.len() - 4),
        chars[chars.len() - 2..].iter().collect::<String>()
    )
}

/// Label serial per brand.
pub fn serial_label(brand: &str) -> &'static str {
    match brand {
        "Dell" => "Service Tag",
        _ => "Serial Number",
    }
}

/// Parse objek Computer dari keluaran scan.
pub fn parse_system_info(value: &serde_json::Value) -> SystemInfo {
    let get = |key: &str| -> String {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    SystemInfo {
        manufacturer: get("Manufacturer"),
        model: get("Model"),
        serial: pick_serial(&[
            &get("ProductSerial"),
            &get("BiosSerial"),
            &get("BaseBoardSerial"),
        ]),
        windows: get("Windows"),
        cpu: get("Cpu"),
        ram: get("Ram"),
        gpu: get("Gpu"),
    }
}

#[cfg(test)]
mod serial_tests {
    use super::*;

    #[test]
    fn klasifikasi_update() {
        assert_eq!(
            classify_update(DeviceStatus::Ok, "1.0", Some("2.0")),
            UpdateState::UpdateAvailable
        );
        assert_eq!(
            classify_update(DeviceStatus::Ok, "2.0", Some("2.0")),
            UpdateState::UpToDate
        );
        assert_eq!(
            classify_update(DeviceStatus::Ok, "3.0", Some("2.0")),
            UpdateState::UpToDate
        );
        assert_eq!(
            classify_update(DeviceStatus::MissingDriver, "", Some("2.0")),
            UpdateState::Missing
        );
        assert_eq!(
            classify_update(DeviceStatus::Ok, "1.0", None),
            UpdateState::NoCatalog
        );
        assert_eq!(
            classify_update(DeviceStatus::Ok, "1.0", Some("")),
            UpdateState::NoCatalog
        );
        // Versi kosong pada device berdriver: bukan missing,
        // bukan update, berapa pun versi katalognya.
        assert_eq!(
            classify_update(DeviceStatus::Ok, "", Some("1.46.2024.221")),
            UpdateState::UnknownVersion
        );
        assert_eq!(
            classify_update(DeviceStatus::Ok, "", None),
            UpdateState::UnknownVersion
        );
        assert_eq!(
            classify_update(DeviceStatus::Problem, "", Some("2.0")),
            UpdateState::UnknownVersion
        );
    }

    #[test]
    fn serial_sampah_ditolak() {
        assert!(is_junk_serial("To be filled by O.E.M."));
        assert!(is_junk_serial("Default string"));
        assert!(is_junk_serial("0123456789"));
        assert!(is_junk_serial(""));
        assert!(!is_junk_serial("NHQ2XAA00123456789"));
    }

    #[test]
    fn pilih_serial_pertama_valid() {
        assert_eq!(
            pick_serial(&["To be filled by O.E.M.", "ABC1234", "XYZ"]),
            "ABC1234"
        );
        assert_eq!(pick_serial(&["", "Default string"]), "");
    }

    #[test]
    fn masking_serial() {
        assert_eq!(mask_serial("NHQ2XAA001"), "NH******01");
        assert_eq!(mask_serial("AB12"), "****");
        assert_eq!(mask_serial(""), "*");
    }

    #[test]
    fn label_per_brand() {
        assert_eq!(serial_label("Dell"), "Service Tag");
        assert_eq!(serial_label("Lenovo"), "Serial Number");
        assert_eq!(serial_label("HP"), "Serial Number");
    }
}

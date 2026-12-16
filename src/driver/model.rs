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
}

/// Klasifikasi dari versi terpasang vs versi katalog terbaik.
/// Versi katalog kosong tidak pernah diklaim lebih baru.
pub fn classify_update(status: DeviceStatus, installed: &str, catalog: Option<&str>) -> UpdateState {
    match catalog {
        None => {
            if status == DeviceStatus::MissingDriver { UpdateState::Missing } else { UpdateState::NoCatalog }
        }
        Some(v) if v.trim().is_empty() => {
            if status == DeviceStatus::MissingDriver || installed.trim().is_empty() {
                UpdateState::Missing
            } else {
                UpdateState::NoCatalog
            }
        }
        Some(v) => {
            if status == DeviceStatus::MissingDriver || installed.trim().is_empty() {
                UpdateState::Missing
            } else if compare_versions(v, installed) == Ordering::Greater {
                UpdateState::UpdateAvailable
            } else {
                UpdateState::UpToDate
            }
        }
    }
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
        assert_eq!(compare_versions("10.79.50.1003", "10.79.50.1003"), Ordering::Equal);
        assert_eq!(compare_versions("1.0", "1.0.1"), Ordering::Less);
        assert_eq!(compare_versions("", "1"), Ordering::Less);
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
        assert_eq!(classify_update(DeviceStatus::Ok, "1.0", Some("2.0")), UpdateState::UpdateAvailable);
        assert_eq!(classify_update(DeviceStatus::Ok, "2.0", Some("2.0")), UpdateState::UpToDate);
        assert_eq!(classify_update(DeviceStatus::Ok, "3.0", Some("2.0")), UpdateState::UpToDate);
        assert_eq!(classify_update(DeviceStatus::MissingDriver, "", Some("2.0")), UpdateState::Missing);
        assert_eq!(classify_update(DeviceStatus::Ok, "1.0", None), UpdateState::NoCatalog);
        assert_eq!(classify_update(DeviceStatus::Ok, "1.0", Some("")), UpdateState::NoCatalog);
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

//! Katalog aplikasi pendukung OEM untuk semua brand.
//! Data tertanam sebagai JSON, menambah brand atau model
//! cukup tambah data. Hanya URL resmi vendor yang masuk,
//! dan hanya yang sudah terverifikasi hidup.

use serde_json::Value;

const CATALOG_JSON: &str = include_str!("../../assets/oem_catalog.json");

#[derive(Clone, Debug)]
pub struct OemEntry {
    pub brand: String,
    pub model_pattern: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub url: String,
    pub verified: String,
    pub risk_en: String,
    pub risk_id: String,
}

#[derive(Clone, Debug)]
pub struct SupportPage {
    pub brand: String,
    pub url: String,
    pub serial_url: String,
}

/// Normalisasi nama manufacturer dari WMI ke brand katalog.
pub fn normalize_manufacturer(raw: &str) -> String {
    let v = raw.trim().to_lowercase();
    let known: &[(&[&str], &str)] = &[
        (&["acer"], "Acer"),
        (&["asustek", "asus"], "ASUS"),
        (&["lenovo"], "Lenovo"),
        (&["hewlett-packard", "hewlett packard", "hp"], "HP"),
        (&["dell"], "Dell"),
        (&["micro-star", "micro star", "msi"], "MSI"),
        (&["gigabyte"], "Gigabyte"),
        (&["razer"], "Razer"),
        (&["samsung"], "Samsung"),
        (&["lg electronics", "lg"], "LG"),
        (&["huawei"], "Huawei"),
        (&["xiaomi", "redmi"], "Xiaomi"),
        (&["toshiba", "dynabook"], "Toshiba"),
        (&["sony"], "Sony"),
        (&["microsoft"], "Microsoft"),
        (&["apple"], "Apple"),
    ];
    for (patterns, brand) in known {
        if patterns.iter().any(|p| v.contains(p)) {
            return brand.to_string();
        }
    }
    // Brand tidak dikenal: kembalikan apa adanya, jangan menebak.
    raw.trim().to_string()
}

fn catalog() -> Value {
    serde_json::from_str(CATALOG_JSON).unwrap_or(Value::Null)
}

pub fn entries() -> Vec<OemEntry> {
    let data = catalog();
    let mut out = Vec::new();
    if let Some(items) = data.get("entries").and_then(|v| v.as_array()) {
        for item in items {
            let get = |k: &str| {
                item.get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            out.push(OemEntry {
                brand: get("brand"),
                model_pattern: get("model_pattern"),
                name: get("name"),
                version: get("version"),
                kind: get("kind"),
                url: get("url"),
                verified: get("verified"),
                risk_en: get("risk_en"),
                risk_id: get("risk_id"),
            });
        }
    }
    out
}

pub fn support_page(brand: &str) -> Option<SupportPage> {
    let data = catalog();
    let items = data.get("support_pages")?.as_array()?;
    for item in items {
        let get = |k: &str| {
            item.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        if get("brand") == brand {
            return Some(SupportPage {
                brand: get("brand"),
                url: get("url"),
                serial_url: get("serial_url"),
            });
        }
    }
    None
}

/// Entri yang cocok untuk brand dan model ini. Yang khusus
/// model tampil duluan, lalu aplikasi generik brand.
pub fn matching_entries(manufacturer_raw: &str, model: &str) -> Vec<OemEntry> {
    let brand = normalize_manufacturer(manufacturer_raw);
    let model_upper = model.to_uppercase();
    let mut specific = Vec::new();
    let mut generic = Vec::new();
    for entry in entries() {
        if entry.brand != brand {
            continue;
        }
        if entry.model_pattern.is_empty() {
            generic.push(entry);
        } else if model_upper.contains(&entry.model_pattern.to_uppercase()) {
            specific.push(entry);
        }
    }
    specific.extend(generic);
    specific
}

/// Folder unduhan aplikasi OEM milik pengguna.
pub fn oem_download_dir() -> std::path::PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .map(|p| p.join("Downloads"))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AetherToolbox");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Nama berkas dari URL, dibersihkan dari query.
pub fn file_name_from_url(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("oem-download");
    let decoded = name.replace("%20", " ");
    if decoded.is_empty() {
        "oem-download".to_string()
    } else {
        decoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisasi_manufacturer() {
        assert_eq!(normalize_manufacturer("ASUSTeK COMPUTER INC."), "ASUS");
        assert_eq!(normalize_manufacturer("Acer"), "Acer");
        assert_eq!(normalize_manufacturer("Hewlett-Packard"), "HP");
        assert_eq!(normalize_manufacturer("Micro-Star International"), "MSI");
        assert_eq!(normalize_manufacturer("Dell Inc."), "Dell");
        assert_eq!(normalize_manufacturer("LENOVO"), "Lenovo");
        assert_eq!(normalize_manufacturer("Merek Aneh"), "Merek Aneh");
    }

    #[test]
    fn cocok_model_spesifik_duluan() {
        let rows = matching_entries("Acer", "the test machine PT315-51");
        assert!(!rows.is_empty());
        assert_eq!(rows[0].name, "the test machine Sense");
        let rows = matching_entries("ASUSTeK COMPUTER INC.", "X455LAB");
        assert_eq!(rows[0].name, "ATK Package");
        assert!(rows.iter().any(|e| e.name == "MyASUS"));
    }

    #[test]
    fn brand_tanpa_entri_kosong_tapi_ada_support() {
        assert!(matching_entries("Razer", "Blade 15").is_empty());
        assert!(support_page("Razer").is_some());
        assert!(support_page("Merek Aneh").is_none());
    }

    #[test]
    fn semua_url_resmi() {
        let resmi = [
            "acer.com",
            "asus.com",
            "lenovo.com",
            "hp.com",
            "dell.com",
            "msi.com",
            "microsoft.com",
            "gigabyte.com",
            "razer.com",
            "samsung.com",
            "lg.com",
            "huawei.com",
            "mi.com",
        ];
        for entry in entries() {
            assert!(
                resmi.iter().any(|d| entry.url.contains(d)),
                "URL tidak resmi: {}",
                entry.url
            );
            assert!(
                !entry.verified.is_empty(),
                "belum terverifikasi: {}",
                entry.name
            );
        }
    }
}

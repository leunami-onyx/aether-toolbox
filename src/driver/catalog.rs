//! Klien Microsoft Update Catalog lewat HTTPS langsung.
//! Tidak ada browser di dalam aplikasi: cari berdasarkan
//! hardware ID, baca baris hasil, lalu minta tautan unduhan
//! resmi lewat alur DownloadDialog yang sama dengan situsnya.
//!
//! Paket katalog yang dipilih pengguna diunduh dan di-clean-install
//! oleh modul install, satu driver sekali jalan.

use crate::driver::model::{catalog_date_key, compare_versions, hwid_variants, normalize_hwid};
use std::cmp::Ordering;
use std::time::Duration;

const BASE: &str = "https://www.catalog.update.microsoft.com";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";

#[derive(Clone, Debug)]
pub struct Candidate {
    pub update_id: String,
    pub title: String,
    pub products: String,
    pub classification: String,
    pub date: String,
    pub version: String,
    pub size_bytes: u64,
    pub download_url: Option<String>,
    /// HWID varian yang menemukan kandidat ini; kosong bila
    /// belum diketahui (misalnya dari cache lama).
    pub matched_hwid: String,
    /// Kekhususan kecocokan hardware: SUBSYS exact di atas
    /// VEN/DEV generik. Lihat specificity_score.
    pub specificity: u8,
    /// Alasan kandidat sudah terbukti tidak aplikabel untuk
    /// device ini (paket null INF, tidak ada model untuk
    /// build Windows ini, tidak tertandatangani). Kandidat
    /// seperti ini bukan update optimal: tidak dihitung need
    /// update, tombol install tidak ditawarkan, hanya boleh
    /// tampil sebagai info nonaktif beralasan.
    pub rejected_reason: Option<String>,
}

impl Candidate {
    /// True bila produknya menyebut Windows 10. Kandidat khusus
    /// Windows 11 tetap ditampilkan, tapi diberi peringatan.
    pub fn mentions_windows10(&self) -> bool {
        self.products.contains("Windows 10")
    }
}

#[derive(Clone, Debug)]
pub struct DownloadFile {
    pub url: String,
    pub sha256_base64: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(UA)
        .build()
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Cari kandidat driver untuk satu hardware ID. Variasi ID
/// dicoba dari paling spesifik sampai paling umum, berhenti
/// di variasi pertama yang memberi kandidat yang belum
/// terbukti tidak aplikabel. Kandidat yang paketnya sudah
/// pernah ditolak validasi (null INF, tidak ada model untuk
/// build Windows ini) ditandai rejected_reason dan pencarian
/// lanjut ke variasi lebih umum, karena kandidat generik yang
/// aplikabel lebih optimal daripada kandidat exact yang
/// tidak bisa bind. Arahan Imanuel 2026-12-23: tujuannya
/// driver paling optimal yang belum terinstall, bukan versi
/// katalog tertinggi membabi buta.
pub fn search(hwid: &str, log: &mut dyn FnMut(&str)) -> Result<Vec<Candidate>, String> {
    let rejected = load_rejected_candidates();
    search_with_rejections(hwid, log, &rejected)
}

pub fn search_with_rejections(
    hwid: &str,
    log: &mut dyn FnMut(&str),
    rejected: &std::collections::HashMap<String, String>,
) -> Result<Vec<Candidate>, String> {
    let mut rejected_rows: Vec<Candidate> = Vec::new();
    for (index, variant) in hwid_variants(hwid).into_iter().enumerate() {
        if index > 0 {
            // Jeda antar query varian: katalog memblokir
            // permintaan beruntun (55 dari 67 query gagal
            // di the test machine 2026-12-23).
            std::thread::sleep(Duration::from_millis(800));
        }
        log(&format!("Catalog search: {}", variant));
        let url = format!("{}/Search.aspx?q={}", BASE, url_encode(&variant));
        let html = agent()
            .get(&url)
            .call()
            .map_err(|e| format!("Catalog request failed: {}", e))?
            .into_string()
            .map_err(|e| format!("Catalog response unreadable: {}", e))?;
        let mut rows = parse_search_html(&html);
        // Halaman block/error/rate-limit yang datang sebagai
        // HTTP 200 ter-parse 0 baris. Dulu itu dianggap "tidak
        // ada kandidat" sukses, sehingga cek otomatis bisa
        // melaporkan 0 update padahal semua query sebenarnya
        // gagal (the test machine 2026-12-23). Sekarang itu error.
        search_page_verdict(&html, rows.len())?;
        if rows.is_empty() {
            continue;
        }
        for row in &mut rows {
            row.matched_hwid = variant.clone();
            row.specificity = specificity_score(&variant);
            row.rejected_reason = rejected.get(&row.update_id).cloned();
        }
        sort_candidates(&mut rows);
        if rows.iter().any(|row| row.rejected_reason.is_none()) {
            log(&format!("Catalog returned {} candidate(s)", rows.len()));
            return Ok(rows);
        }
        log(&format!(
            "Catalog returned {} candidate(s) for {}, all already known not applicable; trying a more general hardware ID",
            rows.len(),
            variant
        ));
        rejected_rows.extend(rows);
    }
    sort_candidates(&mut rejected_rows);
    Ok(rejected_rows)
}

/// Urut kandidat optimal: yang belum terbukti tidak
/// aplikabel duluan, versi tertinggi, kecocokan hardware
/// paling spesifik (SUBSYS exact di atas VEN/DEV generik),
/// tanggal terbaru. Kandidat tertolak tampil paling bawah
/// sebagai info nonaktif beralasan, tidak pernah jadi
/// pilihan install.
pub fn sort_candidates(rows: &mut [Candidate]) {
    rows.sort_by(|a, b| {
        a.rejected_reason
            .is_some()
            .cmp(&b.rejected_reason.is_some())
            .then_with(|| compare_versions(&b.version, &a.version))
            .then_with(|| b.specificity.cmp(&a.specificity))
            .then_with(|| catalog_date_key(&b.date).cmp(&catalog_date_key(&a.date)))
            .then_with(|| b.mentions_windows10().cmp(&a.mentions_windows10()))
            .then_with(|| a.size_bytes.cmp(&b.size_bytes))
    });
    let _ = Ordering::Equal;
}

/// Kekhususan HWID yang menemukan kandidat. Exact SUBSYS
/// (dan REV) adalah kecocokan hardware paling spesifik,
/// VEN/DEV atau VID/PID generik di bawahnya, kode kelas
/// generik paling bawah.
pub fn specificity_score(hwid: &str) -> u8 {
    let upper = normalize_hwid(hwid);
    if upper.contains("&SUBSYS_") && upper.contains("&REV_") {
        50
    } else if upper.contains("&SUBSYS_") {
        40
    } else if (upper.contains("VEN_") && upper.contains("DEV_"))
        || (upper.contains("VID_") && upper.contains("PID_"))
        || upper.starts_with("SWC\\VEN_")
    {
        30
    } else if upper.contains("\\CC_") || upper.contains("PNP0") {
        10
    } else {
        20
    }
}

/// Kandidat yang lolos saringan optimal untuk versi terpasang
/// ini: belum terbukti tidak aplikabel/tidak fungsional, dan
/// versinya benar-benar lebih baru dari yang terikat di
/// device (atau device memang belum punya driver). Paket
/// yang hanya terstage di driver store tanpa terikat bukan
/// terinstall dan, bila tidak aplikabel, bukan kandidat.
/// Di antara yang lolos, versi tertinggi menang; kekhususan
/// hardware menentukan pada versi sama/setara.
pub fn optimal_candidates(candidates: &[Candidate], installed_version: &str) -> Vec<Candidate> {
    let mut rows: Vec<Candidate> = candidates
        .iter()
        .filter(|candidate| candidate.rejected_reason.is_none())
        .filter(|candidate| !candidate.version.trim().is_empty())
        .filter(|candidate| {
            installed_version.trim().is_empty()
                || compare_versions(&candidate.version, installed_version) == Ordering::Greater
        })
        .cloned()
        .collect();
    sort_candidates(&mut rows);
    rows
}

/// Kandidat optimal tunggal: yang paling layak diinstall
/// sekarang. None berarti tidak ada update aplikabel yang
/// belum terpasang; driver terpasang sudah yang paling
/// optimal yang diketahui, statusnya up to date, selesai.
pub fn select_optimal_candidate(
    candidates: &[Candidate],
    installed_version: &str,
) -> Option<Candidate> {
    optimal_candidates(candidates, installed_version)
        .into_iter()
        .next()
}

/// HWID ini layak ditanyakan ke katalog pada cek otomatis?
/// Enumerator inbox/virtual tidak punya paket katalog yang
/// masuk akal dan hanya menghajar katalog sampai kena block
/// (67 query per scan, 55 gagal, the test machine 2026-12-23).
/// Aturan: lewati ROOT/SWD/ACPI/ACPI_HAL/UMB/SW/PRINTENUM/
/// STORAGE/MMDEVAPI/COMPUTER/UEFI, HID generik tanpa VID
/// pihak ketiga (HID\\VID_045E Microsoft dan HID\\PNP0
/// inbox dilewati, HID\\VID_046D pihak ketiga dicari), dan
/// kode kelas generik \\CC_ / PNP0 tanpa VEN/VID. Komponen
/// SWC\\VEN_ dan SWC\\<GUID> tetap dicari, katalog memang
/// punya paket komponen seperti Realtek APO dan Intel DAL.
/// Find driver manual untuk device terpilih tetap boleh
/// mencari HWID apa pun atas pilihan pengguna.
pub fn catalog_query_worthwhile(hwid: &str) -> bool {
    let upper = normalize_hwid(hwid);
    if upper.is_empty() {
        return false;
    }
    for prefix in [
        "ROOT\\",
        "SWD\\",
        "ACPI\\",
        "ACPI_HAL\\",
        "UMB\\",
        "SW\\",
        "PRINTENUM\\",
        "STORAGE\\",
        "MMDEVAPI\\",
        "COMPUTER\\",
        "UEFI\\",
        "HID_DEVICE",
    ] {
        if upper.starts_with(prefix) {
            return false;
        }
    }
    if upper.starts_with("HID\\") {
        // Hanya HID pihak ketiga: ada VID_ dan bukan Microsoft.
        return upper.contains("VID_") && !upper.contains("VID_045E");
    }
    if (upper.contains("\\CC_") || upper.contains("PNP0"))
        && !upper.contains("VEN_")
        && !upper.contains("VID_")
    {
        return false;
    }
    true
}

/// Error query ini halaman block/rate-limit katalog?
pub fn is_block_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("unexpected page")
        || lower.contains("blocked")
        || lower.contains("rate limit")
        || lower.contains("access denied")
        || lower.contains("429")
}

/// Berhenti query sesudah halaman block berturut-turut:
/// meneruskan 67 query ke katalog yang sedang memblokir
/// hanya memperpanjang block dan mengotori log.
#[derive(Clone, Copy, Debug)]
pub struct BlockStopper {
    pub consecutive_blocks: usize,
    pub limit: usize,
}

impl BlockStopper {
    pub fn new(limit: usize) -> Self {
        BlockStopper {
            consecutive_blocks: 0,
            limit,
        }
    }

    /// Catat hasil satu query; true bila query berikutnya
    /// harus berhenti. Sukses atau kegagalan bukan-block
    /// memutus rentetan block.
    pub fn record(&mut self, success: bool, block_error: bool) -> bool {
        if !success && block_error {
            self.consecutive_blocks += 1;
        } else {
            self.consecutive_blocks = 0;
        }
        self.consecutive_blocks >= self.limit
    }
}

fn short_failure_reason(message: &str) -> String {
    if is_block_error(message) {
        return "catalog returned an unexpected/block page instead of results".to_string();
    }
    let first = message.split(". ").next().unwrap_or(message).trim();
    if first.chars().count() > 140 {
        format!("{}...", first.chars().take(137).collect::<String>())
    } else {
        first.to_string()
    }
}

/// Ringkasan kegagalan query untuk log: beberapa contoh saja
/// plus jumlah total, bukan 55 baris penuh.
pub fn summarize_failures(examples: &[(String, String)], total_failed: usize) -> String {
    if total_failed == 0 {
        return String::new();
    }
    let shown: Vec<String> = examples
        .iter()
        .take(3)
        .map(|(hwid, reason)| format!("{}: {}", hwid, short_failure_reason(reason)))
        .collect();
    let more = total_failed.saturating_sub(shown.len());
    format!(
        "Catalog query failures: {} total. Examples: {}{}",
        total_failed,
        shown.join(" | "),
        if more > 0 {
            format!(" (+{} more)", more)
        } else {
            String::new()
        }
    )
}

// ---------- Cache hasil katalog dan kandidat tertolak ----------

/// Umur cache hasil query sukses per HWID. Scan berulang
/// dalam rentang ini memakai cache, bukan menghajar katalog
/// lagi. Find driver manual melewati cache.
pub const CATALOG_CACHE_TTL_SECS: u64 = 6 * 60 * 60;
/// Catatan kandidat tidak aplikabel kedaluwarsa sesudah ini,
/// supaya perubahan build Windows tidak terkunci selamanya.
pub const REJECTED_TTL_SECS: u64 = 30 * 24 * 60 * 60;

pub fn cache_fresh(fetched_at: u64, now: u64) -> bool {
    now >= fetched_at && now - fetched_at <= CATALOG_CACHE_TTL_SECS
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Folder data Toolbox, sama dengan lokasi log.
pub fn toolbox_data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AetherToolbox")
}

pub fn catalog_cache_path() -> std::path::PathBuf {
    toolbox_data_dir().join("catalog-cache.json")
}

#[derive(Clone, Debug, Default)]
pub struct CatalogStore {
    /// HWID ternormalisasi -> (waktu ambil unix, kandidat).
    pub entries: std::collections::HashMap<String, (u64, Vec<Candidate>)>,
    /// Update ID -> (alasan singkat, waktu catat unix).
    pub rejected: std::collections::HashMap<String, (String, u64)>,
}

fn candidate_to_json(candidate: &Candidate) -> serde_json::Value {
    serde_json::json!({
        "update_id": candidate.update_id,
        "title": candidate.title,
        "products": candidate.products,
        "classification": candidate.classification,
        "date": candidate.date,
        "version": candidate.version,
        "size_bytes": candidate.size_bytes,
        "matched_hwid": candidate.matched_hwid,
        "specificity": candidate.specificity,
    })
}

fn candidate_from_json(value: &serde_json::Value) -> Option<Candidate> {
    let get = |key: &str| {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let update_id = get("update_id");
    if update_id.is_empty() {
        return None;
    }
    Some(Candidate {
        update_id,
        title: get("title"),
        products: get("products"),
        classification: get("classification"),
        date: get("date"),
        version: get("version"),
        size_bytes: value
            .get("size_bytes")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        download_url: None,
        matched_hwid: get("matched_hwid"),
        specificity: value
            .get("specificity")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u8,
        rejected_reason: None,
    })
}

pub fn load_catalog_store(path: &std::path::Path) -> CatalogStore {
    let mut store = CatalogStore::default();
    let Ok(text) = std::fs::read_to_string(path) else {
        return store;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return store;
    };
    if let Some(entries) = value.get("entries").and_then(|v| v.as_object()) {
        for (hwid, entry) in entries {
            let fetched_at = entry
                .get("fetched_at")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let candidates = entry
                .get("candidates")
                .and_then(|v| v.as_array())
                .map(|rows| rows.iter().filter_map(candidate_from_json).collect())
                .unwrap_or_default();
            store.entries.insert(hwid.clone(), (fetched_at, candidates));
        }
    }
    if let Some(rejected) = value.get("rejected").and_then(|v| v.as_object()) {
        for (update_id, entry) in rejected {
            let reason = entry
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let at = entry.get("at").and_then(|v| v.as_u64()).unwrap_or(0);
            if !reason.is_empty() {
                store.rejected.insert(update_id.clone(), (reason, at));
            }
        }
    }
    store
}

pub fn save_catalog_store(path: &std::path::Path, store: &CatalogStore) {
    let entries: serde_json::Map<String, serde_json::Value> = store
        .entries
        .iter()
        .map(|(hwid, (fetched_at, candidates))| {
            (
                hwid.clone(),
                serde_json::json!({
                    "fetched_at": fetched_at,
                    "candidates": candidates.iter().map(candidate_to_json).collect::<Vec<_>>(),
                }),
            )
        })
        .collect();
    let rejected: serde_json::Map<String, serde_json::Value> = store
        .rejected
        .iter()
        .map(|(update_id, (reason, at))| {
            (
                update_id.clone(),
                serde_json::json!({ "reason": reason, "at": at }),
            )
        })
        .collect();
    let value = serde_json::json!({ "entries": entries, "rejected": rejected });
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Tulis atomik lewat berkas sementara supaya cache rusak
    // tidak diam-diam dianggap kosong di tengah jalan.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Alasan singkat kandidat tidak aplikabel untuk UI/log.
pub fn short_rejected_reason(reason: &str, windows_build: Option<u32>) -> String {
    let lower = reason.to_ascii_lowercase();
    if lower.contains("null inf") {
        "Not applicable: null INF placeholder, installs no functional driver".to_string()
    } else if lower.contains("no model for this windows build") {
        match windows_build {
            Some(build) => format!(
                "Not applicable: package has no model for Windows build {}",
                build
            ),
            None => "Not applicable: package has no model for this Windows build".to_string(),
        }
    } else if lower.contains("catalogfile") || lower.contains("not a signed") {
        "Not applicable: unsigned package (no CatalogFile)".to_string()
    } else {
        short_failure_reason(reason)
    }
}

/// Catat kandidat yang paketnya terbukti tidak aplikabel,
/// supaya scan berikutnya tidak menghitungnya need update
/// dan tombol install tidak ditawarkan lagi.
pub fn record_rejected_candidate(
    update_id: &str,
    reason: &str,
    windows_build: Option<u32>,
) {
    let path = catalog_cache_path();
    let mut store = load_catalog_store(&path);
    store.rejected.insert(
        update_id.to_string(),
        (short_rejected_reason(reason, windows_build), now_unix()),
    );
    save_catalog_store(&path, &store);
}

/// Kandidat tertolak yang catatannya masih berlaku.
pub fn load_rejected_candidates() -> std::collections::HashMap<String, String> {
    let store = load_catalog_store(&catalog_cache_path());
    let now = now_unix();
    store
        .rejected
        .into_iter()
        .filter(|(_, (_, at))| now >= *at && now - *at <= REJECTED_TTL_SECS)
        .map(|(update_id, (reason, _))| (update_id, reason))
        .collect()
}

fn apply_rejected(
    rows: &mut [Candidate],
    rejected: &std::collections::HashMap<String, String>,
) {
    for row in rows.iter_mut() {
        row.rejected_reason = rejected.get(&row.update_id).cloned();
    }
    sort_candidates(rows);
}

/// Cari kandidat dengan cache hasil sukses per HWID (TTL
/// 6 jam). use_cache false untuk Find driver manual: query
/// jaringan selalu jalan, hasil sukses tetap memperbarui
/// cache. Mengembalikan (kandidat, dari_cache).
pub fn search_cached(
    hwid: &str,
    log: &mut dyn FnMut(&str),
    use_cache: bool,
) -> Result<(Vec<Candidate>, bool), String> {
    let path = catalog_cache_path();
    let key = normalize_hwid(hwid);
    let rejected = load_rejected_candidates();
    if use_cache {
        let store = load_catalog_store(&path);
        if let Some((fetched_at, candidates)) = store.entries.get(&key) {
            if cache_fresh(*fetched_at, now_unix()) {
                let mut rows = candidates.clone();
                apply_rejected(&mut rows, &rejected);
                return Ok((rows, true));
            }
        }
    }
    let rows = search_with_rejections(hwid, log, &rejected)?;
    let mut store = load_catalog_store(&path);
    let stored: Vec<Candidate> = rows
        .iter()
        .map(|row| Candidate {
            rejected_reason: None,
            ..row.clone()
        })
        .collect();
    store.entries.insert(key, (now_unix(), stored));
    save_catalog_store(&path, &store);
    Ok((rows, false))
}

/// Minta tautan unduhan resmi untuk satu update ID.
pub fn download_links(update_id: &str) -> Result<Vec<DownloadFile>, String> {
    let payload = format!(
        "[{{\"size\":0,\"updateID\":\"{}\",\"uidInfo\":\"{}\"}}]",
        update_id, update_id
    );
    let html = agent()
        .post(&format!("{}/DownloadDialog.aspx", BASE))
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_form(&[("updateIDs", payload.as_str())])
        .map_err(|e| format!("DownloadDialog request failed: {}", e))?
        .into_string()
        .map_err(|e| format!("DownloadDialog response unreadable: {}", e))?;
    let files = parse_download_html(&html);
    if files.is_empty() {
        return Err("Catalog returned no download link for this update".to_string());
    }
    Ok(files)
}

/// Unduh satu berkas dengan laporan progres 0.0 sampai 1.0.
pub fn download_file(
    url: &str,
    dest: &std::path::Path,
    expected_size: u64,
    progress: &mut dyn FnMut(f32),
) -> Result<u64, String> {
    use std::io::{Read, Write};
    let resp = agent()
        .get(url)
        .call()
        .map_err(|e| format!("Download failed: {}", e))?;
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(expected_size);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("Cannot create {}: {}", dest.display(), e))?;
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download interrupted: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Cannot write download: {}", e))?;
        done += n as u64;
        if total > 0 {
            progress((done as f32 / total as f32).clamp(0.0, 1.0));
        }
    }
    progress(1.0);
    Ok(done)
}

/// Putusan atas halaman hasil Search.aspx. Ok hanya bila
/// halaman benar-benar halaman hasil katalog: ada tabel hasil
/// `ctl00_catalogBody_updateMatches`, atau teks tidak-ada-hasil
/// yang dikenal. Tabel ada tetapi baris hasil tidak ter-parse
/// satu pun berarti markup berubah dan parsing gagal, itu juga
/// error, bukan kosong. Selain itu halaman tidak dikenal
/// (block, captcha, error server berstatus 200) adalah error
/// dengan judul halaman disebut supaya log bisa didiagnosis.
pub fn search_page_verdict(html: &str, rows_found: usize) -> Result<(), String> {
    if rows_found > 0 {
        return Ok(());
    }
    let lower = html.to_ascii_lowercase();
    let has_table = lower.contains("ctl00_catalogbody_updatematches");
    if has_table {
        if lower.contains("_c1_r") {
            return Err(
                "Catalog results page could not be parsed (result rows present but unreadable)"
                    .to_string(),
            );
        }
        return Ok(());
    }
    for marker in [
        "did not match",
        "no results found",
        "no updates were found",
        "no matching updates",
    ] {
        if lower.contains(marker) {
            return Ok(());
        }
    }
    let title = extract_title(html);
    Err(format!(
        "Catalog returned an unexpected page instead of search results ({} bytes{}). This usually means the request was blocked, rate limited, or the catalog is erroring; it does not mean there are no updates.",
        html.len(),
        if title.is_empty() {
            String::new()
        } else {
            format!(", page title: {}", title)
        }
    ))
}

fn extract_title(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let Some(start) = lower.find("<title") else {
        return String::new();
    };
    let rest = &html[start..];
    let Some(open_end) = rest.find('>') else {
        return String::new();
    };
    let body = &rest[open_end + 1..];
    let end = body
        .to_ascii_lowercase()
        .find("</title>")
        .unwrap_or(body.len());
    strip_tags(&body[..end]).chars().take(80).collect()
}

// ---------- Parsing HTML katalog ----------

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// Ambil isi sel berdasarkan akhiran id, misalnya _C1_R0.
fn cell_text(row: &str, update_id: &str, col: u32) -> String {
    let marker = format!("id=\"{}_C{}_R", update_id, col);
    let Some(start) = row.find(&marker) else {
        return String::new();
    };
    let rest = &row[start..];
    let Some(open_end) = rest.find('>') else {
        return String::new();
    };
    let body = &rest[open_end + 1..];
    let end = body.find("</td>").unwrap_or(body.len());
    strip_tags(&body[..end])
}

/// Parse halaman hasil Search.aspx. Setiap baris data punya
/// id berbentuk <guid>_R<n> dan sel _C0_ sampai _C7_.
pub fn parse_search_html(html: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = html[search_from..].find("<tr") {
        let tr_start = search_from + rel;
        let Some(tr_open_end) = html[tr_start..].find('>') else {
            break;
        };
        let open_tag = &html[tr_start..tr_start + tr_open_end];
        let row_end = html[tr_start..]
            .find("</tr>")
            .map(|p| tr_start + p)
            .unwrap_or(html.len());
        let row = &html[tr_start..row_end];
        search_from = row_end + 5;
        let Some(id_start) = open_tag.find("id=\"") else {
            continue;
        };
        let id_rest = &open_tag[id_start + 4..];
        let Some(id_end) = id_rest.find('"') else {
            continue;
        };
        let row_id = &id_rest[..id_end];
        // Bentuknya <guid>_R<n>, guid 36 karakter.
        if row_id.len() < 38 || !row_id[36..].starts_with("_R") {
            continue;
        }
        let update_id = row_id[..36].to_string();
        if !update_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            continue;
        }
        let size_marker = format!("id=\"{}_originalSize\">", update_id);
        let size_bytes = row
            .find(&size_marker)
            .and_then(|p| {
                let rest = &row[p + size_marker.len()..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                digits.parse::<u64>().ok()
            })
            .unwrap_or(0);
        out.push(Candidate {
            title: cell_text(row, &update_id, 1),
            products: cell_text(row, &update_id, 2),
            classification: cell_text(row, &update_id, 3),
            date: cell_text(row, &update_id, 4),
            version: cell_text(row, &update_id, 5),
            size_bytes,
            download_url: None,
            matched_hwid: String::new(),
            specificity: 0,
            rejected_reason: None,
            update_id,
        });
    }
    out
}

/// Parse halaman DownloadDialog: tautan ada di baris
/// downloadInformation[n].files[m].url = '...';
pub fn parse_download_html(html: &str) -> Vec<DownloadFile> {
    let mut files: Vec<DownloadFile> = Vec::new();
    for line in html.lines() {
        let line = line.trim();
        if let Some(pos) = line.find(".url = '") {
            let rest = &line[pos + 8..];
            if let Some(end) = rest.find('\'') {
                let url = rest[..end].to_string();
                if url.starts_with("http") {
                    files.push(DownloadFile {
                        url,
                        sha256_base64: String::new(),
                    });
                }
            }
        } else if let Some(pos) = line.find(".sha256 = '") {
            let rest = &line[pos + 11..];
            if let Some(end) = rest.find('\'') {
                if let Some(last) = files.last_mut() {
                    last.sha256_base64 = rest[..end].to_string();
                }
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH_FIXTURE: &str = include_str!("../../tests/fixtures/catalog_search.html");
    const DOWNLOAD_FIXTURE: &str = include_str!("../../tests/fixtures/catalog_download.html");

    #[test]
    fn parse_hasil_pencarian_asli() {
        let rows = parse_search_html(SEARCH_FIXTURE);
        assert_eq!(rows.len(), 3);
        let first = &rows[0];
        assert_eq!(first.update_id.len(), 36);
        assert!(first.title.contains("Realtek"), "judul: {}", first.title);
        assert!(first.size_bytes > 0);
        assert!(!first.version.is_empty());
        assert!(catalog_date_key(&first.date) > 0, "tanggal: {}", first.date);
    }

    #[test]
    fn parse_tautan_unduhan_asli() {
        let files = parse_download_html(DOWNLOAD_FIXTURE);
        assert_eq!(files.len(), 1);
        assert!(files[0].url.contains("windowsupdate.com"));
        assert!(files[0].url.ends_with(".cab"));
        assert!(!files[0].sha256_base64.is_empty());
    }

    fn kandidat(version: &str, specificity: u8, rejected: Option<&str>) -> Candidate {
        Candidate {
            update_id: format!("id-{}-{}", version, specificity),
            title: format!("Driver {}", version),
            products: "Windows 11".into(),
            classification: "Drivers".into(),
            date: "1/1/2026".into(),
            version: version.into(),
            size_bytes: 1,
            download_url: None,
            matched_hwid: String::new(),
            specificity,
            rejected_reason: rejected.map(|r| r.to_string()),
        }
    }

    #[test]
    fn urut_kandidat_optimal_versi_tertinggi_dulu() {
        // Aturan optimal Imanuel: versi tertinggi yang lolos
        // saringan menang, bukan sekadar menyebut Windows 10.
        let mut rows = vec![
            kandidat("32.0.15.0", 30, None),
            kandidat("32.0.16.1091", 30, None),
        ];
        rows[0].products = "Windows 10, version 1903 and later".into();
        sort_candidates(&mut rows);
        assert_eq!(rows[0].version, "32.0.16.1091");
        // Kandidat tertolak selalu paling bawah walau versinya
        // paling tinggi, sebagai info nonaktif.
        let mut rows = vec![
            kandidat("9900.9.0.0", 40, Some("Not applicable: null INF")),
            kandidat("2633.0.0.0", 30, None),
        ];
        sort_candidates(&mut rows);
        assert_eq!(rows[0].version, "2633.0.0.0");
        assert!(rows[1].rejected_reason.is_some());
    }

    #[test]
    fn pilih_kandidat_optimal_bukan_versi_tertinggi_membabi_buta() {
        // Versi tertinggi tidak aplikabel kalah dari versi
        // lebih rendah yang aplikabel: MEI null 9900.9.0.0
        // dan Realtek 12.0.6000.1905 tanpa model build ini
        // tidak boleh jadi update.
        let rows = vec![
            kandidat("9900.9.0.0", 40, Some("Not applicable: null INF")),
            kandidat("12.0.6000.1905", 30, Some("Not applicable: no model")),
            kandidat("11.0.6000.2000", 30, None),
        ];
        let best = select_optimal_candidate(&rows, "11.0.6000.1062").unwrap();
        assert_eq!(best.version, "11.0.6000.2000");
        // Semua kandidat tidak aplikabel = tidak ada update.
        let rows = vec![
            kandidat("12.0.6000.1905", 30, Some("Not applicable: no model")),
            kandidat("12.0.6000.1800", 30, Some("Not applicable: null INF")),
        ];
        assert!(select_optimal_candidate(&rows, "11.0.6000.1062").is_none());
        // Terpasang sudah tertinggi aplikabel = up to date,
        // kandidat sama/lebih lama dan yang tertolak lebih
        // tinggi tidak memaksa update.
        let rows = vec![
            kandidat("12.0.6000.1905", 30, Some("Not applicable: no model")),
            kandidat("11.0.6000.1062", 30, None),
            kandidat("11.0.6000.1000", 40, None),
        ];
        assert!(select_optimal_candidate(&rows, "11.0.6000.1062").is_none());
        // Downgrade tidak pernah optimal.
        let rows = vec![kandidat("1.46.2024.221", 30, None)];
        assert!(select_optimal_candidate(&rows, "1.48.2026.223").is_none());
        // Device tanpa driver: kandidat aplikabel tertinggi.
        let rows = vec![
            kandidat("2.0", 30, None),
            kandidat("3.0", 30, Some("Not applicable: null INF")),
        ];
        assert_eq!(
            select_optimal_candidate(&rows, "").unwrap().version,
            "2.0"
        );
    }

    #[test]
    fn exact_subsys_menang_pada_versi_sama() {
        let exact = specificity_score("PCI\\VEN_8086&DEV_A360&SUBSYS_139F1025&REV_10");
        let subsys = specificity_score("PCI\\VEN_8086&DEV_A360&SUBSYS_139F1025");
        let generic = specificity_score("PCI\\VEN_8086&DEV_A360");
        assert!(exact > subsys && subsys > generic);
        let rows = vec![
            kandidat("2633.0.0.0", generic, None),
            kandidat("2633.0.0.0", exact, None),
        ];
        let best = select_optimal_candidate(&rows, "2632.10.6.0").unwrap();
        assert_eq!(best.specificity, exact);
    }

    #[test]
    fn hwid_virtual_inbox_dilewati() {
        for skip in [
            "ACPI_HAL\\PNP0C08",
            "SW\\{96E080C7-143C-4634-9D7D-1A2B3C4D5E6F}",
            "PRINTENUM\\{B359F980-1CDA-41B8-AACC-2B46D701C73A}",
            "STORAGE\\VOLUME",
            "MMDEVAPI\\AUDIOENDPOINT",
            "COMPUTER\\ACPI_HAL",
            "UEFI\\RES_ABC",
            "ROOT\\BASICDISPLAY",
            "SWD\\DRIVERENUM\\OEM_DAL_COMPONENT",
            "ACPI\\PNP0C02",
            "HID\\PNP0C50",
            "HID\\VID_045E&PID_07A5",
            "PCI\\CC_0403",
        ] {
            assert!(!catalog_query_worthwhile(skip), "harus dilewati: {}", skip);
        }
        for query in [
            "PCI\\VEN_8086&DEV_A360&SUBSYS_139F1025",
            "USB\\VID_0BDA&PID_8153",
            "HID\\VID_046D&PID_C52B",
            "SWC\\VEN_10EC&AID_0001",
            "SWC\\3C4852D6-D47B-4F46-B05E-B5EDC1AA440E",
            "BTHENUM\\VID_8087&PID_0026",
        ] {
            assert!(catalog_query_worthwhile(query), "harus dicari: {}", query);
        }
    }

    #[test]
    fn cache_ttl_dan_store_roundtrip() {
        assert!(cache_fresh(1_000, 1_000 + CATALOG_CACHE_TTL_SECS));
        assert!(!cache_fresh(1_000, 1_000 + CATALOG_CACHE_TTL_SECS + 1));
        assert!(!cache_fresh(2_000, 1_000));
        let path = std::env::temp_dir().join(format!(
            "aether-toolbox-catalog-test-{}.json",
            std::process::id()
        ));
        let mut store = CatalogStore::default();
        store.entries.insert(
            "PCI\\VEN_8086&DEV_A360".to_string(),
            (1_700_000_000, vec![kandidat("2633.0.0.0", 40, None)]),
        );
        store.rejected.insert(
            "id-9900".to_string(),
            (
                short_rejected_reason(
                    "the catalog package is a null INF (NULL_HECISystem_wF.inf)",
                    Some(26300),
                ),
                1_700_000_000,
            ),
        );
        save_catalog_store(&path, &store);
        let loaded = load_catalog_store(&path);
        let _ = std::fs::remove_file(&path);
        let (fetched_at, rows) = &loaded.entries["PCI\\VEN_8086&DEV_A360"];
        assert_eq!(*fetched_at, 1_700_000_000);
        assert_eq!(rows[0].version, "2633.0.0.0");
        assert_eq!(rows[0].specificity, 40);
        assert!(loaded.rejected["id-9900"].0.contains("null INF"));
        assert_eq!(
            short_rejected_reason(
                "the catalog package has no model for this Windows build 26300: section empty",
                Some(26300)
            ),
            "Not applicable: package has no model for Windows build 26300"
        );
    }

    #[test]
    fn berhenti_sesudah_block_berturut_turut() {
        let mut stopper = BlockStopper::new(3);
        assert!(!stopper.record(false, true));
        assert!(!stopper.record(false, true));
        // Sukses memutus rentetan.
        assert!(!stopper.record(true, false));
        assert!(!stopper.record(false, true));
        // Kegagalan bukan-block juga memutus rentetan.
        assert!(!stopper.record(false, false));
        assert!(!stopper.record(false, true));
        assert!(!stopper.record(false, true));
        assert!(stopper.record(false, true));
        assert!(is_block_error(
            "Catalog returned an unexpected page instead of search results (42000 bytes)"
        ));
        assert!(!is_block_error("Catalog request failed: dns error"));
    }

    #[test]
    fn ringkasan_kegagalan_tidak_mengotori_log() {
        let examples: Vec<(String, String)> = (0..3)
            .map(|i| {
                (
                    format!("PCI\\VEN_8086&DEV_{:04X}", i),
                    "Catalog returned an unexpected page instead of search results (42000 bytes, page title: x). This usually means blocked".to_string(),
                )
            })
            .collect();
        let summary = summarize_failures(&examples, 55);
        assert!(summary.contains("55 total"), "{}", summary);
        assert!(summary.contains("(+52 more)"), "{}", summary);
        assert_eq!(summary.matches("PCI\\").count(), 3);
        assert!(summarize_failures(&[], 0).is_empty());
    }

    #[test]
    fn halaman_katalog_tak_dikenal_adalah_error() {
        // Fixture asli: tabel hasil ada, baris ter-parse.
        let rows = parse_search_html(SEARCH_FIXTURE);
        assert!(search_page_verdict(SEARCH_FIXTURE, rows.len()).is_ok());
        // Tabel hasil kosong tanpa baris: memang tidak ada hasil.
        assert!(search_page_verdict(
            "<table id=\"ctl00_catalogBody_updateMatches\"></table>",
            0
        )
        .is_ok());
        // Teks tidak-ada-hasil yang dikenal: kosong yang sah.
        assert!(search_page_verdict(
            "<html><body>Your search did not match any updates.</body></html>",
            0
        )
        .is_ok());
        // Halaman block berstatus 200: error, bukan kosong sukses.
        // Inilah yang dulu membuat cek 67 HWID jadi 0/0/0.
        let err = search_page_verdict(
            "<html><head><title>Access Denied</title></head><body>blocked</body></html>",
            0,
        )
        .unwrap_err();
        assert!(err.contains("Access Denied"), "error: {}", err);
        assert!(search_page_verdict("", 0).is_err());
        // Tabel ada, sel hasil ada, tetapi tidak ter-parse:
        // markup berubah, itu kegagalan parsing.
        assert!(search_page_verdict(
            "<table id=\"ctl00_catalogBody_updateMatches\"><tr><td id=\"x_C1_R0\">y</td></tr></table>",
            0
        )
        .is_err());
    }

    #[test]
    fn encode_url() {
        assert_eq!(
            url_encode("PCI\\VEN_10DE&DEV_1F99"),
            "PCI%5CVEN_10DE%26DEV_1F99"
        );
    }
}

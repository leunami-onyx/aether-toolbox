//! Klien Microsoft Update Catalog lewat HTTPS langsung.
//! Tidak ada browser di dalam aplikasi: cari berdasarkan
//! hardware ID, baca baris hasil, lalu minta tautan unduhan
//! resmi lewat alur DownloadDialog yang sama dengan situsnya.
//!
//! Jalur ini sengaja tidak memakai Windows Update, jadi blokir
//! driver dari Unbloat tidak tersentuh. Kebijakan itu hanya
//! menutup pengiriman driver lewat Windows Update, pemasangan
//! manual tetap diizinkan Windows.

use crate::driver::model::{catalog_date_key, compare_versions, hwid_variants};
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
/// di variasi pertama yang memberi hasil.
pub fn search(hwid: &str, log: &mut dyn FnMut(&str)) -> Result<Vec<Candidate>, String> {
    for variant in hwid_variants(hwid) {
        log(&format!("Catalog search: {}", variant));
        let url = format!("{}/Search.aspx?q={}", BASE, url_encode(&variant));
        let html = agent()
            .get(&url)
            .call()
            .map_err(|e| format!("Catalog request failed: {}", e))?
            .into_string()
            .map_err(|e| format!("Catalog response unreadable: {}", e))?;
        let mut rows = parse_search_html(&html);
        if !rows.is_empty() {
            sort_candidates(&mut rows);
            log(&format!("Catalog returned {} candidate(s)", rows.len()));
            return Ok(rows);
        }
    }
    Ok(Vec::new())
}

/// Urut: yang menyebut Windows 10 duluan, lalu tanggal
/// terbaru, lalu versi tertinggi.
pub fn sort_candidates(rows: &mut [Candidate]) {
    rows.sort_by(|a, b| {
        b.mentions_windows10()
            .cmp(&a.mentions_windows10())
            .then_with(|| catalog_date_key(&b.date).cmp(&catalog_date_key(&a.date)))
            .then_with(|| compare_versions(&b.version, &a.version))
            .then_with(|| a.size_bytes.cmp(&b.size_bytes))
    });
    let _ = Ordering::Equal;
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

    #[test]
    fn urut_windows10_duluan() {
        let mk = |products: &str, date: &str, version: &str| Candidate {
            update_id: "x".into(),
            title: "t".into(),
            products: products.into(),
            classification: "Drivers".into(),
            date: date.into(),
            version: version.into(),
            size_bytes: 1,
        };
        let mut rows = vec![
            mk("Windows 11 Client", "7/28/2026", "32.0.16.1091"),
            mk("Windows 10, version 1903 and later", "1/1/2025", "32.0.15.0"),
        ];
        sort_candidates(&mut rows);
        assert!(rows[0].mentions_windows10());
    }

    #[test]
    fn encode_url() {
        assert_eq!(
            url_encode("PCI\\VEN_10DE&DEV_1F99"),
            "PCI%5CVEN_10DE%26DEV_1F99"
        );
    }
}

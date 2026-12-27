//! Modul Cleanup: Disk Cleaner + Disk Map, Startup Manager,
//! profil kecepatan Game/Work, context menu manager, dan winget.
//! Semua manual dengan preview. Toggle startup/context dan profil
//! Game/Work reversible dan diverifikasi read-back; pembersihan
//! disk dan pengosongan Recycle Bin permanen. Tanpa background
//! service, tanpa mengganti shell Explorer/taskbar, tanpa
//! mematikan VBS/Defender. Implementasi clean-room sendiri.

use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

const AKSEN: egui::Color32 = egui::Color32::from_rgb(37, 64, 220);
const AKSI_UTAMA: egui::Color32 = egui::Color32::from_rgb(232, 72, 28);
const HIJAU: egui::Color32 = egui::Color32::from_rgb(34, 140, 80);
const KUNING: egui::Color32 = egui::Color32::from_rgb(196, 138, 28);
const MERAH: egui::Color32 = egui::Color32::from_rgb(200, 50, 40);

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", v, UNITS[u])
    }
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

/// Jalankan PowerShell secara ketat: ErrorActionPreference Stop,
/// dan exit code native terakhir yang bukan nol dianggap gagal.
/// Skrip yang menangani exit code native sendiri wajib mengosongkan
/// $global:LASTEXITCODE sesudah menangkapnya. Tidak ada 'ok' palsu:
/// pemanggil wajib memverifikasi keadaan akhir (read-back) sebelum
/// melaporkan sukses.
#[cfg(windows)]
fn run_ps(script: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let strict = format!(
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; {}; if ($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}",
        script
    );
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &strict,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Cannot start PowerShell: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let detail = if stderr.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        Err(format!(
            "PowerShell failed (exit {:?}): {}",
            out.status.code(),
            detail
        ))
    }
}

#[cfg(not(windows))]
fn run_ps(_script: &str) -> Result<String, String> {
    Err("Demo mode: real action only works on Windows".to_string())
}

/// JSON PowerShell: satu item jadi objek, banyak jadi array.
fn json_items(text: &str) -> Vec<serde_json::Value> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
        return Vec::new();
    };
    match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Null => Vec::new(),
        other => vec![other],
    }
}

fn jstr(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn jbool(v: &serde_json::Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

// ---------- Disk Cleaner ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CatKind {
    Dir,
    Thumbcache,
    RecycleBin,
}

#[derive(Clone, Debug)]
struct CatDef {
    id: &'static str,
    en: &'static str,
    idn: &'static str,
    kind: CatKind,
}

const CATEGORIES: &[CatDef] = &[
    CatDef { id: "user-temp", en: "User temporary files", idn: "File sementara pengguna", kind: CatKind::Dir },
    CatDef { id: "windows-temp", en: "Windows temporary files", idn: "File sementara Windows", kind: CatKind::Dir },
    CatDef { id: "update-cache", en: "Windows Update download cache", idn: "Cache unduhan Windows Update", kind: CatKind::Dir },
    CatDef { id: "delivery-opt", en: "Delivery Optimization cache", idn: "Cache Delivery Optimization", kind: CatKind::Dir },
    CatDef { id: "thumbcache", en: "Thumbnail cache", idn: "Cache thumbnail", kind: CatKind::Thumbcache },
    CatDef { id: "shader-cache", en: "DirectX shader cache", idn: "Cache shader DirectX", kind: CatKind::Dir },
    CatDef { id: "crash-dumps", en: "Crash dumps", idn: "Crash dump", kind: CatKind::Dir },
    CatDef { id: "recycle-bin", en: "Recycle Bin (permanently empty already deleted files)", idn: "Recycle Bin (kosongkan permanen file yang sudah dihapus)", kind: CatKind::RecycleBin },
];

/// Komponen path ternormalisasi untuk validasi (huruf kecil,
/// pemisah seragam). Murni, bisa dites di platform mana pun.
fn norm_components(raw: &str) -> Vec<String> {
    raw.replace('\\', "/")
        .split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .map(|c| c.to_lowercase())
        .collect()
}

/// Validasi satu path kategori sebelum dipindai/dihapus. Menolak
/// path relatif, root, terlalu dangkal, mengandung .., menunjuk
/// folder pengguna atau leluhurnya, dan basename yang tidak sesuai
/// kategori. Ini menjaga env var yang salah/berbahaya (misalnya
/// TEMP menunjuk folder pengguna) agar tidak pernah dihapus isinya.
fn validate_category_path(id: &str, path: &Path, home: Option<&Path>) -> Result<(), String> {
    let raw = path.to_string_lossy().to_string();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("path is empty".to_string());
    }
    if trimmed.starts_with("\\\\") {
        return Err(format!("refusing UNC path {}", raw));
    }
    let bytes = trimmed.as_bytes();
    let windows_abs = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    if !trimmed.starts_with('/') && !windows_abs {
        return Err(format!("refusing relative path {}", raw));
    }
    let comps = norm_components(trimmed);
    if comps.iter().any(|c| c == "..") {
        return Err(format!("refusing path with .. : {}", raw));
    }
    if comps.len() < 3 {
        return Err(format!("refusing root or too-shallow path {}", raw));
    }
    if let Some(home) = home {
        let home_comps = norm_components(&home.to_string_lossy());
        if !home_comps.is_empty()
            && home_comps.len() >= comps.len()
            && home_comps[..comps.len()] == comps[..]
        {
            return Err(format!(
                "refusing path that is the user folder or its parent: {}",
                raw
            ));
        }
    }
    let last = comps.last().map(|s| s.as_str()).unwrap_or("");
    let parent = if comps.len() >= 2 {
        comps[comps.len() - 2].as_str()
    } else {
        ""
    };
    let has = |name: &str| comps.iter().any(|c| c == name);
    let ok = match id {
        "user-temp" => last == "temp" || last == "tmp",
        "windows-temp" => last == "temp" && (has("windows") || has("winnt")),
        "update-cache" => {
            last == "download" && parent == "softwaredistribution" && has("windows")
        }
        "delivery-opt" => {
            last == "deliveryoptimization" && parent == "softwaredistribution" && has("windows")
        }
        "thumbcache" => last == "explorer" && parent == "windows" && has("microsoft"),
        "shader-cache" => last == "d3dscache" && (parent == "local" || has("appdata")),
        "crash-dumps" => {
            (last == "crashdumps" && (parent == "local" || has("appdata")))
                || (last == "minidump" && has("windows"))
        }
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(format!(
            "refusing unexpected {} location {}",
            id, raw
        ))
    }
}

/// Satu-satunya jalur hapus: id kategori allowlist di atas, dan
/// setiap path lolos validasi. Mengembalikan path valid plus
/// catatan penolakan supaya UI jujur, bukan diam-diam nol.
fn category_paths_checked(id: &str) -> (Vec<PathBuf>, Vec<String>) {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let home = env("USERPROFILE").or_else(|| env("HOME"));
    let local = env("LOCALAPPDATA");
    let windir = env("SystemRoot").or_else(|| env("WINDIR"));
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut need = |value: Option<PathBuf>, what: &'static str| match value {
        Some(v) => candidates.push((v, what)),
        None => notes.push(format!("{} is not set, category skipped", what)),
    };
    match id {
        "user-temp" => need(env("TEMP"), "TEMP"),
        "windows-temp" => need(windir.map(|w| w.join("Temp")), "SystemRoot"),
        "update-cache" => need(
            windir.map(|w| w.join("SoftwareDistribution").join("Download")),
            "SystemRoot",
        ),
        "delivery-opt" => need(
            windir.map(|w| w.join("SoftwareDistribution").join("DeliveryOptimization")),
            "SystemRoot",
        ),
        "thumbcache" => need(
            local.map(|l| l.join("Microsoft").join("Windows").join("Explorer")),
            "LOCALAPPDATA",
        ),
        "shader-cache" => need(local.map(|l| l.join("D3DSCache")), "LOCALAPPDATA"),
        "crash-dumps" => {
            need(local.map(|l| l.join("CrashDumps")), "LOCALAPPDATA");
            need(windir.map(|w| w.join("Minidump")), "SystemRoot");
        }
        _ => {}
    }
    let mut valid = Vec::new();
    for (path, _what) in candidates {
        match validate_category_path(id, &path, home.as_deref()) {
            Ok(()) => valid.push(path),
            Err(e) => notes.push(e),
        }
    }
    (valid, notes)
}

#[cfg(test)]
fn category_paths(id: &str) -> Vec<PathBuf> {
    category_paths_checked(id).0
}

fn is_allowlisted(id: &str) -> bool {
    CATEGORIES.iter().any(|c| c.id == id)
}

#[derive(Clone, Debug)]
struct DiskCat {
    id: String,
    bytes: u64,
    files: u64,
    selected: bool,
    note: String,
}

/// Junction dan reparse point lain bukan symlink di file_type
/// Rust, jadi cek atribut Windows juga. Tidak pernah ditelusuri
/// atau dihapus menyeberang ke targetnya.
fn is_reparse(path: &Path) -> bool {
    let Ok(md) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if md.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

/// (bytes, files, reparse dilewati). Root reparse tidak ditelusuri.
fn dir_size(path: &Path, cap: &mut u64) -> (u64, u64, u64) {
    if is_reparse(path) {
        return (0, 0, 1);
    }
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut skipped_reparse = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            if *cap == 0 {
                return (bytes, files, skipped_reparse);
            }
            *cap -= 1;
            if is_reparse(&entry.path()) {
                skipped_reparse += 1;
                continue;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(entry.path());
            } else if ft.is_file() {
                files += 1;
                if let Ok(m) = entry.metadata() {
                    bytes += m.len();
                }
            }
        }
    }
    (bytes, files, skipped_reparse)
}

#[cfg(windows)]
fn recycle_bin_stats() -> Result<(u64, u64, u64), String> {
    // (bytes, files, ukuran tidak diketahui)
    let script = "$sh=New-Object -ComObject Shell.Application; $bin=$sh.NameSpace(0x0a); if (-not $bin) { throw 'Recycle Bin namespace unavailable' }; $s=0; $n=0; $u=0; foreach ($i in $bin.Items()) { $n++; try { $s += [int64]$i.Size } catch { $u++ } }; [PSCustomObject]@{Bytes=[int64]$s;Files=[int64]$n;Unknown=[int64]$u} | ConvertTo-Json -Compress";
    let text = run_ps(script)?;
    let v: serde_json::Value = serde_json::from_str(text.trim())
        .map_err(|e| format!("Cannot read Recycle Bin size: {}", e))?;
    Ok((
        v.get("Bytes").and_then(|x| x.as_u64()).unwrap_or(0),
        v.get("Files").and_then(|x| x.as_u64()).unwrap_or(0),
        v.get("Unknown").and_then(|x| x.as_u64()).unwrap_or(0),
    ))
}

fn scan_disk_categories() -> Vec<DiskCat> {
    #[cfg(not(windows))]
    {
        return CATEGORIES
            .iter()
            .enumerate()
            .map(|(i, c)| DiskCat {
                id: c.id.to_string(),
                bytes: (i as u64 + 1) * 37 * 1024 * 1024,
                files: (i as u64 + 1) * 123,
                selected: false,
                note: "DEMO".to_string(),
            })
            .collect();
    }
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        for def in CATEGORIES {
            let (bytes, files, note) = match def.kind {
                CatKind::RecycleBin => match recycle_bin_stats() {
                    Ok((b, n, unknown)) => (
                        b,
                        n,
                        if unknown > 0 {
                            format!("Size of {} item(s) could not be read, total is partial.", unknown)
                        } else {
                            String::new()
                        },
                    ),
                    Err(e) => (0, 0, format!("Recycle Bin check failed: {}", e)),
                },
                CatKind::Thumbcache => {
                    let (dirs, mut notes) = category_paths_checked(def.id);
                    let mut b = 0;
                    let mut n = 0;
                    for dir in dirs {
                        if is_reparse(&dir) {
                            notes.push(format!("Skipped junction/reparse folder {}", dir.display()));
                            continue;
                        }
                        if let Ok(rd) = std::fs::read_dir(&dir) {
                            for e in rd.flatten() {
                                let name = e.file_name().to_string_lossy().to_lowercase();
                                if name.starts_with("thumbcache_") && name.ends_with(".db") {
                                    if is_reparse(&e.path()) {
                                        continue;
                                    }
                                    n += 1;
                                    if let Ok(m) = e.metadata() {
                                        b += m.len();
                                    }
                                }
                            }
                        }
                    }
                    (b, n, notes.join("; "))
                }
                CatKind::Dir => {
                    let (dirs, mut notes) = category_paths_checked(def.id);
                    let mut b = 0;
                    let mut n = 0;
                    let mut reparse = 0;
                    for dir in dirs {
                        let mut cap = 2_000_000u64;
                        let (db, dn, dr) = dir_size(&dir, &mut cap);
                        b += db;
                        n += dn;
                        reparse += dr;
                    }
                    if reparse > 0 {
                        notes.push(format!(
                            "{} junction/symlink folder(s) not followed",
                            reparse
                        ));
                    }
                    (b, n, notes.join("; "))
                }
            };
            out.push(DiskCat {
                id: def.id.to_string(),
                bytes,
                files,
                selected: false,
                note,
            });
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CleanResult {
    freed: u64,
    removed: u64,
    skipped: u64,
    note: String,
}

/// Hapus isi folder secara rekursif sendiri. Tidak pernah
/// menyeberang junction/symlink/reparse, freed hanya dari file
/// yang terbukti terhapus.
fn delete_contents(dir: &Path) -> (u64, u64, u64) {
    let mut freed = 0u64;
    let mut removed = 0u64;
    let mut skipped = 0u64;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0, 1);
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if is_reparse(&path) {
            skipped += 1;
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            skipped += 1;
            continue;
        };
        if ft.is_dir() {
            let (f, r, sk) = delete_contents(&path);
            freed += f;
            removed += r;
            skipped += sk;
            if std::fs::remove_dir(&path).is_err() && sk == 0 {
                skipped += 1;
            }
        } else if ft.is_file() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    freed += size;
                    removed += 1;
                }
                Err(_) => skipped += 1,
            }
        } else {
            skipped += 1;
        }
    }
    (freed, removed, skipped)
}

/// Hapus isi kategori allowlist secara permanen. Folder kategori
/// sendiri tidak dihapus. File terkunci dilewati dan dihitung.
fn clean_category(id: &str) -> CleanResult {
    if !is_allowlisted(id) {
        return CleanResult {
            note: format!("{} is not an allowlisted category, nothing deleted", id),
            ..Default::default()
        };
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        return CleanResult {
            note: "Demo mode: real action only works on Windows".to_string(),
            ..Default::default()
        };
    }
    #[cfg(windows)]
    {
        let def = CATEGORIES.iter().find(|c| c.id == id).unwrap();
        match def.kind {
            CatKind::RecycleBin => {
                let before = match recycle_bin_stats() {
                    Ok(v) => v,
                    Err(e) => {
                        return CleanResult {
                            note: format!("Recycle Bin not emptied, check failed: {}", e),
                            ..Default::default()
                        }
                    }
                };
                if before.1 == 0 {
                    return CleanResult {
                        note: "Recycle Bin was already empty".to_string(),
                        ..Default::default()
                    };
                }
                let clear_err = run_ps("Clear-RecycleBin -Force").err();
                match recycle_bin_stats() {
                    Ok(after) => {
                        let mut note = "Recycle Bin emptied permanently".to_string();
                        if before.2 > 0 {
                            note = format!("{}; freed size is partial because {} item size(s) could not be read before", note, before.2);
                        }
                        if let Some(e) = clear_err {
                            note = format!("Clear-RecycleBin reported an error ({}); figures are from the verified before/after count", e);
                        }
                        if after.1 > 0 {
                            note = format!("{}; {} item(s) remain", note, after.1);
                        }
                        CleanResult {
                            freed: before.0.saturating_sub(after.0),
                            removed: before.1.saturating_sub(after.1),
                            skipped: after.1,
                            note,
                        }
                    }
                    Err(e) => CleanResult {
                        skipped: before.1,
                        note: format!(
                            "Recycle Bin result could not be verified ({}), freed amount not claimed",
                            e
                        ),
                        ..Default::default()
                    },
                }
            }
            CatKind::Thumbcache => {
                let (dirs, mut notes) = category_paths_checked(id);
                let mut result = CleanResult::default();
                if dirs.is_empty() {
                    result.skipped += 1;
                }
                for dir in dirs {
                    if is_reparse(&dir) {
                        notes.push(format!("Refused junction/reparse folder {}", dir.display()));
                        result.skipped += 1;
                        continue;
                    }
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let name = e.file_name().to_string_lossy().to_lowercase();
                            if name.starts_with("thumbcache_") && name.ends_with(".db") {
                                if is_reparse(&e.path()) {
                                    result.skipped += 1;
                                    continue;
                                }
                                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                                match std::fs::remove_file(e.path()) {
                                    Ok(()) => {
                                        result.freed += size;
                                        result.removed += 1;
                                    }
                                    Err(_) => result.skipped += 1,
                                }
                            }
                        }
                    }
                }
                result.note = notes.join("; ");
                result
            }
            CatKind::Dir => {
                let (dirs, mut notes) = category_paths_checked(id);
                let mut result = CleanResult::default();
                if dirs.is_empty() {
                    result.skipped += 1;
                }
                for dir in dirs {
                    if is_reparse(&dir) {
                        notes.push(format!("Refused junction/reparse folder {}", dir.display()));
                        result.skipped += 1;
                        continue;
                    }
                    let (f, r, sk) = delete_contents(&dir);
                    result.freed += f;
                    result.removed += r;
                    result.skipped += sk;
                }
                result.note = notes.join("; ");
                result
            }
        }
    }
}

// ---------- Disk Map ----------

#[derive(Clone, Debug)]
struct MapEntry {
    name: String,
    bytes: u64,
}

fn disk_map(root: &Path) -> (Vec<MapEntry>, String) {
    let mut entries: Vec<MapEntry> = Vec::new();
    let mut root_files = 0u64;
    let mut cap = 1_500_000u64;
    let mut truncated = false;
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            if is_reparse(&e.path()) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if cap == 0 {
                    truncated = true;
                    break;
                }
                let (b, _, _) = dir_size(&e.path(), &mut cap);
                entries.push(MapEntry {
                    name: e.file_name().to_string_lossy().to_string(),
                    bytes: b,
                });
            } else if ft.is_file() {
                root_files += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    if root_files > 0 {
        entries.push(MapEntry {
            name: "(files in this folder)".to_string(),
            bytes: root_files,
        });
    }
    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    entries.truncate(15);
    let note = if truncated {
        "Scan hit the entry cap, totals may be partial.".to_string()
    } else {
        String::new()
    };
    (entries, note)
}

fn map_roots() -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        v.push(("User profile".to_string(), PathBuf::from(home)));
    }
    #[cfg(windows)]
    {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        v.push((format!("{} drive", drive), PathBuf::from(format!("{}\\", drive))));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            v.push(("Local AppData".to_string(), PathBuf::from(local)));
        }
    }
    v
}

// ---------- Startup Manager ----------

#[derive(Clone, Debug)]
struct StartupItem {
    kind: String, // run | folder | task | service
    name: String,
    detail: String,
    hive: String, // HKCU | HKLM | path tugas | nama service
    approved: String, // Run | Run32 | StartupFolder | ""
    enabled: bool,
    impact: String,
    /// Service kritis/keamanan/audio/jaringan: tidak ditawarkan
    /// untuk dimatikan. Kalau dulu terlanjur dimatikan app ini,
    /// tetap tampil supaya bisa dihidupkan balik.
    protected: bool,
    /// Matikan butuh konfirmasi klik kedua.
    risky: bool,
    start_mode: String, // service: Auto | Manual | Disabled | ""
}

fn impact_of(kind: &str, detail: &str) -> &'static str {
    let d = detail.to_lowercase();
    if d.contains("teams") || d.contains("discord") || d.contains("spotify") || d.contains("steam")
        || d.contains("epic") || d.contains("adobe") || d.contains("onedrive")
    {
        "High"
    } else if kind == "service" || kind == "task" {
        "Medium"
    } else {
        "Low"
    }
}

/// Run 64-bit memakai StartupApproved\Run, Run WOW6432Node
/// memakai StartupApproved\Run32. Salah key berarti toggle tidak
/// berpengaruh dan nama sama di dua key bertabrakan.
fn approved_sub_for_run_key(wow64: bool) -> &'static str {
    if wow64 {
        "Run32"
    } else {
        "Run"
    }
}

const SECURITY_TERMS: &[&str] = &[
    "antivirus", "anti-virus", "antimalware", "anti-malware", "defender",
    "firewall", "avast", "norton", "mcafee", "kaspersky", "bitdefender",
    "eset", "sophos", "trend micro", "trendmicro", "malwarebytes",
    "crowdstrike", "sentinelone", "carbon black", "carbonblack",
    "cylance", "webroot", "avira", "bullguard", "totalav", "comodo",
    "zonealarm", "glasswire", "f-secure", "g data", "dr.web",
    "emsisoft", "heimdal", "huntress", "darktrace", "cortex xdr",
    "tanium", "qualys", "tenable", "panda security", "avg antivirus",
    "securityhealth", "endpoint protection", "endpoint security",
];

const NETWORK_TERMS: &[&str] = &[
    "vpn", "wireguard", "openvpn", "tailscale", "zerotier", "hamachi",
    "anyconnect", "globalprotect", "forticlient", "check point",
    "checkpoint", "nordvpn", "expressvpn", "surfshark", "protonvpn",
    "mullvad", "windscribe", "cyberghost", "private internet access",
];

const AUDIO_TERMS: &[&str] = &[
    "audio", "realtek", "nahimic", "dolby", "sonic studio", "waves maxx",
    "conexant", "creative sound", "sound blaster",
];

const CRITICAL_SERVICES: &[&str] = &[
    "windefend", "securityhealthservice", "wscsvc", "sense", "mpssvc",
    "bfe", "audiosrv", "audioendpointbuilder", "dhcp", "dnscache",
    "nlasvc", "netprofm", "wlansvc", "rpcss", "rpceptmapper",
    "dcomlaunch", "lsm", "profsvc", "eventlog", "cryptsvc",
    "trustedinstaller", "sppsvc", "sens", "schedule", "lanmanserver",
    "lanmanworkstation", "termservice", "power", "plugplay", "gpsvc",
    "usermanager", "samss", "vaultsvc", "keyiso", "winmgmt",
    "wuauserv", "bits", "usosvc", "spooler", "themes", "profsvc",
    "seclogon", "lmhosts", "netlogon", "ikeext", "policyagent",
    "wcncsvc", "dot3svc", "eapsvc", "rasman", "sstpsvc",
];

fn terms_match(text: &str, terms: &[&str]) -> bool {
    let t = text.to_lowercase();
    terms.iter().any(|term| t.contains(term))
}

fn risky_terms_match(text: &str) -> bool {
    terms_match(text, SECURITY_TERMS)
        || terms_match(text, NETWORK_TERMS)
        || terms_match(text, AUDIO_TERMS)
}

/// Alasan service tidak boleh ditawarkan untuk dimatikan, atau
/// None kalau service vendor biasa. Path di folder Windows
/// (bukan cuma System32/SysWOW64) selalu dilindungi, begitu juga
/// antivirus, VPN/jaringan, dan audio vendor.
fn service_block_reason(name: &str, display: &str, path: &str) -> Option<String> {
    let name_l = name.to_lowercase();
    if CRITICAL_SERVICES.contains(&name_l.as_str()) {
        return Some(format!("{} is a critical Windows service", name));
    }
    let path_l = path.to_lowercase().replace('/', "\\");
    if path_l.contains("\\windows\\") || path_l.contains("\\winnt\\") {
        return Some(format!("{} runs from the Windows folder", name));
    }
    let hay = format!("{} {} {}", name, display, path);
    if terms_match(&hay, SECURITY_TERMS) {
        return Some(format!("{} looks like security software", name));
    }
    if terms_match(&hay, NETWORK_TERMS) {
        return Some(format!("{} looks like VPN/network software", name));
    }
    if terms_match(&hay, AUDIO_TERMS) {
        return Some(format!("{} looks like audio software", name));
    }
    None
}

fn startup_script(backup_names: &[String]) -> String {
    let backup_list = backup_names
        .iter()
        .map(|n| format!("'{}'", ps_escape(n)))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"
$items = @()
function Approved($hive, $sub, $name) {{
    $p = "$hive`:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\$sub"
    $v = (Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).$name
    if ($v -and $v.Length -gt 0 -and $v[0] -eq 3) {{ return $false }}
    return $true
}}
function ScanRun($hive, $sub, $approved) {{
    $key = Get-ItemProperty -LiteralPath "$hive`:\$sub" -ErrorAction SilentlyContinue
    if (-not $key) {{ return }}
    foreach ($prop in $key.PSObject.Properties) {{
        if ($prop.Name -like 'PS*') {{ continue }}
        $script:items += [PSCustomObject]@{{ Kind='run'; Name=[string]$prop.Name; Detail=[string]$prop.Value; Hive=$hive; Approved=$approved; Enabled=[bool](Approved $hive $approved $prop.Name); StartMode='' }}
    }}
}}
foreach ($hive in @('HKCU','HKLM')) {{
    ScanRun $hive 'Software\Microsoft\Windows\CurrentVersion\Run' '{approved64}'
    ScanRun $hive 'Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run' '{approved32}'
}}
foreach ($folder in @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Startup")) {{
    if (-not (Test-Path -LiteralPath $folder)) {{ continue }}
    $hive = if ($folder -like "$env:APPDATA*") {{ 'HKCU' }} else {{ 'HKLM' }}
    foreach ($f in Get-ChildItem -LiteralPath $folder -Filter '*.lnk') {{
        $items += [PSCustomObject]@{{ Kind='folder'; Name=[string]$f.Name; Detail=[string]$f.FullName; Hive=$hive; Approved='StartupFolder'; Enabled=[bool](Approved $hive 'StartupFolder' $f.Name); StartMode='' }}
    }}
}}
foreach ($t in Get-ScheduledTask) {{
    if ($t.TaskPath -like '\Microsoft\*') {{ continue }}
    try {{
        $trig = @($t.Triggers | Where-Object {{ $_.CimClass.CimClassName -in @('MSFT_TaskLogonTrigger','MSFT_TaskBootTrigger') }})
    }} catch {{ continue }}
    if ($trig.Count -eq 0) {{ continue }}
    $items += [PSCustomObject]@{{ Kind='task'; Name=[string]$t.TaskName; Detail=[string]$t.TaskPath; Hive=[string]$t.TaskPath; Approved=''; Enabled=[bool]($t.State -ne 'Disabled'); StartMode='' }}
}}
$backup = @({backup})
foreach ($s in Get-CimInstance Win32_Service) {{
    $isBackup = $backup -contains $s.Name
    if ($s.StartMode -ne 'Auto' -and -not $isBackup) {{ continue }}
    $items += [PSCustomObject]@{{ Kind='service'; Name=[string]$s.DisplayName; Detail=([string]$s.Name + ' | ' + [string]$s.State + ' | ' + [string]$s.PathName); Hive=[string]$s.Name; Approved=''; Enabled=[bool]($s.StartMode -eq 'Auto'); StartMode=[string]$s.StartMode }}
}}
@($items) | ConvertTo-Json -Depth 3 -Compress
"#,
        backup = backup_list,
        approved64 = approved_sub_for_run_key(false),
        approved32 = approved_sub_for_run_key(true)
    )
}

fn parse_startup(text: &str, backup_names: &std::collections::HashSet<String>) -> Vec<StartupItem> {
    json_items(text)
        .iter()
        .filter_map(|v| {
            let kind = jstr(v, "Kind");
            let detail = jstr(v, "Detail");
            let name = jstr(v, "Name");
            let hive = jstr(v, "Hive");
            if name.is_empty() {
                return None;
            }
            let mut approved = jstr(v, "Approved");
            if approved.is_empty() {
                approved = match kind.as_str() {
                    "run" => "Run".to_string(),
                    "folder" => "StartupFolder".to_string(),
                    _ => String::new(),
                };
            }
            let start_mode = jstr(v, "StartMode");
            let protected = kind == "service"
                && service_block_reason(&hive, &name, &detail).is_some();
            // Service terlindungi hanya tampil kalau app ini yang
            // mematikannya, supaya bisa dihidupkan balik. Selain
            // itu tidak ditawarkan sama sekali.
            if protected && !backup_names.contains(&hive) {
                return None;
            }
            let enabled = if kind == "service" && !start_mode.is_empty() {
                start_mode == "Auto"
            } else {
                jbool(v, "Enabled")
            };
            let risky = kind == "service"
                || kind == "task"
                || risky_terms_match(&format!("{} {}", name, detail));
            Some(StartupItem {
                impact: impact_of(&kind, &detail).to_string(),
                kind,
                name,
                detail,
                hive,
                approved,
                enabled,
                protected,
                risky,
                start_mode,
            })
        })
        .collect()
}

fn startup_backup_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AetherToolbox");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("startup-backup.json")
}

/// Tulis file secara atomik: temp di folder yang sama, fsync,
/// lalu rename menimpa target. Crash di tengah tidak meninggalkan
/// JSON setengah tertulis.
fn write_file_atomic(path: &Path, contents: &str) -> Result<(), String> {
    use std::io::Write;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "state".to_string());
    let tmp = path.with_file_name(format!("{}.tmp-{}", name, std::process::id()));
    let hasil = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(contents.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if hasil.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    hasil.map_err(|e| format!("Cannot save {}: {}", path.display(), e))
}

/// Peta backup startup. File tidak ada = kosong (normal). File ada
/// tapi rusak/bukan objek JSON = error yang terlihat, file rusak
/// dibiarkan apa adanya (tidak dihapus, tidak ditimpa diam-diam),
/// supaya mode asli service tidak hilang tanpa jejak.
fn read_backup_map() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let path = startup_backup_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(serde_json::Map::new());
        }
        Err(e) => {
            return Err(format!(
                "Startup backup {} could not be read: {}",
                path.display(),
                e
            ));
        }
    };
    if text.trim().is_empty() {
        return Ok(serde_json::Map::new());
    }
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(v) => match v.as_object() {
            Some(map) => Ok(map.clone()),
            None => Err(format!(
                "Startup backup {} is corrupt (not a JSON object); it was left untouched. Fix or remove it manually, then rescan.",
                path.display()
            )),
        },
        Err(e) => Err(format!(
            "Startup backup {} is corrupt ({}); it was left untouched. Fix or remove it manually, then rescan.",
            path.display(),
            e
        )),
    }
}

fn write_backup_map(map: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    write_file_atomic(
        &startup_backup_path(),
        &serde_json::Value::Object(map.clone()).to_string(),
    )
    .map_err(|e| format!("Cannot save startup backup: {}", e))
}

fn read_service_backup(service: &str) -> Result<Option<String>, String> {
    Ok(read_backup_map()?
        .get(service)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string()))
}

fn write_service_backup(service: &str, mode: &str) -> Result<(), String> {
    let mut map = read_backup_map()?;
    // Mode asli pertama yang dicatat tidak ditimpa.
    map.entry(service.to_string())
        .or_insert_with(|| serde_json::json!(mode));
    write_backup_map(&map)
}

fn remove_service_backup(service: &str) -> Result<(), String> {
    let mut map = read_backup_map()?;
    map.remove(service);
    write_backup_map(&map)
}

fn scan_startup() -> Result<Vec<StartupItem>, String> {
    #[cfg(not(windows))]
    {
        return Ok(vec![
            StartupItem { kind: "run".into(), name: "DEMO: Spotify".into(), detail: "C:\\DEMO\\Spotify.exe".into(), hive: "HKCU".into(), approved: "Run".into(), enabled: true, impact: "High".into(), protected: false, risky: false, start_mode: String::new() },
            StartupItem { kind: "run".into(), name: "DEMO: Legacy 32-bit".into(), detail: "C:\\DEMO\\legacy.exe".into(), hive: "HKLM".into(), approved: "Run32".into(), enabled: true, impact: "Low".into(), protected: false, risky: false, start_mode: String::new() },
            StartupItem { kind: "task".into(), name: "DEMO: Updater".into(), detail: "\\".into(), hive: "\\".into(), approved: String::new(), enabled: false, impact: "Medium".into(), protected: false, risky: true, start_mode: String::new() },
            StartupItem { kind: "service".into(), name: "DEMO: Vendor Service".into(), detail: "DEMOsvc | Running".into(), hive: "DEMOsvc".into(), approved: String::new(), enabled: true, impact: "Medium".into(), protected: false, risky: true, start_mode: "Auto".into() },
        ]);
    }
    #[cfg(windows)]
    {
        let backup: Vec<String> = read_backup_map()?.keys().cloned().collect();
        let text = run_ps(&startup_script(&backup))?;
        let backup_set: std::collections::HashSet<String> = backup.into_iter().collect();
        Ok(parse_startup(&text, &backup_set))
    }
}

#[cfg(windows)]
fn read_service_mode(service: &str) -> Result<(String, bool), String> {
    // (StartMode, DelayedAutoStart)
    let text = run_ps(&format!(
        "$s=Get-CimInstance Win32_Service -Filter \"Name='{}'\"; if (-not $s) {{ throw 'Service {} not found' }}; \"$($s.StartMode)|$($s.DelayedAutoStart)\"",
        ps_escape(service),
        ps_escape(service)
    ))?;
    let line = text.trim();
    let (mode, delayed) = line.split_once('|').unwrap_or((line, ""));
    Ok((mode.trim().to_string(), delayed.trim() == "True"))
}

/// Toggle startup secara reversible dan diverifikasi read-back.
/// Registry Run/Run32 dan folder memakai mekanisme StartupApproved
/// yang sama dengan Task Manager. Service dicatat mode aslinya
/// sebelum diubah, tetap tampil sesudah dimatikan, dan Enable
/// mengembalikan mode semula.
fn toggle_startup(item: &StartupItem, enable: bool) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = (item, enable);
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        match item.kind.as_str() {
            "run" | "folder" => {
                if item.hive != "HKCU" && item.hive != "HKLM" {
                    return Err(format!("Unknown registry hive {}", item.hive));
                }
                let sub = match (item.kind.as_str(), item.approved.as_str()) {
                    ("run", "Run") => "Run",
                    ("run", "Run32") => "Run32",
                    ("folder", _) => "StartupFolder",
                    _ => return Err(format!("Unknown StartupApproved key {}", item.approved)),
                };
                let byte = if enable { 2 } else { 3 };
                let script = format!(
                    "$p='{hive}:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\{sub}'; if (-not (Test-Path -LiteralPath $p)) {{ New-Item -Path $p -Force | Out-Null }}; $cur=(Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).'{name}'; if (-not $cur -or $cur.Length -lt 12) {{ $cur=[byte[]]::new(12) }}; $cur[0]=[byte]{byte}; New-ItemProperty -LiteralPath $p -Name '{name}' -PropertyType Binary -Value $cur -Force | Out-Null; $check=(Get-ItemProperty -LiteralPath $p).'{name}'; if (-not $check -or $check[0] -ne {byte}) {{ throw 'StartupApproved read-back does not match the requested state' }}",
                    hive = item.hive,
                    sub = sub,
                    name = ps_escape(&item.name),
                    byte = byte
                );
                run_ps(&script)?;
            }
            "task" => {
                let verb = if enable { "Enable-ScheduledTask" } else { "Disable-ScheduledTask" };
                let script = format!(
                    "{} -TaskName '{}' -TaskPath '{}' | Out-Null; $t=Get-ScheduledTask -TaskName '{}' -TaskPath '{}'; if ({}) {{ throw \"Task state read-back is $($t.State), not the requested state\" }}",
                    verb,
                    ps_escape(&item.name),
                    ps_escape(&item.hive),
                    ps_escape(&item.name),
                    ps_escape(&item.hive),
                    if enable { "$t.State -eq 'Disabled'" } else { "$t.State -ne 'Disabled'" }
                );
                run_ps(&script)?;
            }
            "service" => {
                if enable {
                    let (mode, had_backup) = match read_service_backup(&item.hive)? {
                        Some(m) if m == "auto" || m == "delayed-auto" => (m, true),
                        _ => ("auto".to_string(), false),
                    };
                    run_ps(&format!(
                        "& sc.exe config '{}' start= {}; if ($LASTEXITCODE -ne 0) {{ throw \"sc.exe config failed with exit $LASTEXITCODE\" }}",
                        ps_escape(&item.hive),
                        mode
                    ))?;
                    let (now_mode, now_delayed) = read_service_mode(&item.hive)?;
                    let want_delayed = mode == "delayed-auto";
                    if now_mode != "Auto" || now_delayed != want_delayed {
                        return Err(format!(
                            "{} read-back is {} (delayed={}), not {}. Backup kept so you can retry.",
                            item.name, now_mode, now_delayed, mode
                        ));
                    }
                    let mut note = String::new();
                    if had_backup {
                        if let Err(e) = remove_service_backup(&item.hive) {
                            note = format!(" ({})", e);
                        }
                    } else {
                        note = " (no saved original mode found, set to Auto)".to_string();
                    }
                    return Ok(format!(
                        "Enabled {} (start mode {} verified){}",
                        item.name, mode, note
                    ));
                } else {
                    if item.protected {
                        let reason = service_block_reason(&item.hive, &item.name, &item.detail)
                            .unwrap_or_else(|| "protected service".to_string());
                        return Err(format!("Refusing to disable: {}", reason));
                    }
                    let (now_mode, now_delayed) = read_service_mode(&item.hive)?;
                    if now_mode != "Auto" {
                        return Err(format!(
                            "{} is already not Auto (mode {}), nothing changed",
                            item.name, now_mode
                        ));
                    }
                    let original = if now_delayed { "delayed-auto" } else { "auto" };
                    // Catatan mode asli wajib tersimpan sebelum mutasi.
                    write_service_backup(&item.hive, original)?;
                    run_ps(&format!(
                        "& sc.exe config '{}' start= demand; if ($LASTEXITCODE -ne 0) {{ throw \"sc.exe config failed with exit $LASTEXITCODE\" }}",
                        ps_escape(&item.hive)
                    ))?;
                    let (after_mode, _) = read_service_mode(&item.hive)?;
                    if after_mode != "Manual" {
                        return Err(format!(
                            "{} read-back is {}, not Manual. Original mode {} is saved, use Enable to restore.",
                            item.name, after_mode, original
                        ));
                    }
                    return Ok(format!(
                        "Disabled {} (start mode Manual verified, original {} saved for Enable)",
                        item.name, original
                    ));
                }
            }
            other => return Err(format!("Unknown startup kind: {}", other)),
        }
        Ok(format!(
            "{} {} (verified)",
            if enable { "Enabled" } else { "Disabled" },
            item.name
        ))
    }
}

// ---------- Profil Game / Work ----------

/// Service aman dihentikan sementara untuk profil Game.
/// Tidak ada service keamanan, jaringan inti, atau audio.
const PROFILE_SERVICES: &[(&str, &str)] = &[
    ("SysMain", "SysMain (prefetch)"),
    ("WSearch", "Windows Search indexing"),
    ("DiagTrack", "Diagnostics tracking"),
    ("RetailDemo", "Retail Demo"),
    ("MapsBroker", "Downloaded Maps Manager"),
    ("Fax", "Fax"),
    ("WalletService", "Wallet Service"),
    ("lfsvc", "Geolocation"),
    ("RemoteRegistry", "Remote Registry"),
    ("AJRouter", "AllJoyn Router"),
];

const HIGH_PERF_GUID: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[derive(Clone, Default, Debug)]
struct ProfileState {
    active: bool,
    phase: String, // "" | applying | active | restoring
    stopped: Vec<String>,
    scheme: String,
    scheme_switched: bool,
    running: Vec<(String, String)>, // (service, status ternormalisasi)
    note: String,
}

fn profile_state_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AetherToolbox");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("speed-profile.json")
}

fn parse_power_scheme(text: &str) -> String {
    // "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)"
    for token in text.split_whitespace() {
        let t = token.trim();
        if t.len() == 36 && t.matches('-').count() == 4 {
            return t.to_string();
        }
    }
    String::new()
}

/// Status service ternormalisasi. Hanya "Running" persis yang
/// dianggap jalan, hanya "Stopped" persis yang dianggap berhenti.
/// Status transisi (StartPending dan kawan-kawan) tidak diklaim.
fn parse_service_status(text: &str) -> &'static str {
    match text.trim() {
        "Running" => "Running",
        "Stopped" => "Stopped",
        "StartPending" => "StartPending",
        "StopPending" => "StopPending",
        "PausePending" => "PausePending",
        "Paused" => "Paused",
        "ContinuePending" => "ContinuePending",
        "Missing" => "Missing",
        _ => "Unknown",
    }
}

fn profile_state_to_json(state: &ProfileState) -> serde_json::Value {
    serde_json::json!({
        "active": state.active,
        "phase": state.phase,
        "stopped": state.stopped,
        "scheme": state.scheme,
        "scheme_switched": state.scheme_switched,
    })
}

fn parse_profile_state(text: &str) -> Option<ProfileState> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut state = ProfileState::default();
    state.active = v.get("active").and_then(|x| x.as_bool()).unwrap_or(false);
    state.phase = jstr(&v, "phase");
    if state.active && state.phase.is_empty() {
        state.phase = "active".to_string(); // state lama 0.4.0
    }
    if !state.phase.is_empty() {
        state.active = true;
    }
    state.scheme = jstr(&v, "scheme");
    state.scheme_switched = v
        .get("scheme_switched")
        .and_then(|x| x.as_bool())
        .unwrap_or(!state.scheme.is_empty());
    if let Some(arr) = v.get("stopped").and_then(|x| x.as_array()) {
        state.stopped = arr
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_string()))
            .collect();
    }
    Some(state)
}

fn write_profile_state(state: &ProfileState) -> Result<(), String> {
    write_file_atomic(
        &profile_state_path(),
        &profile_state_to_json(state).to_string(),
    )
    .map_err(|e| format!("Cannot save profile state: {}", e))
}

/// Some(pesan) kalau file state profil ada tapi tidak terbaca.
/// Pemanggil wajib menolak mutasi supaya file rusak tidak ditimpa
/// dan catatan service yang dihentikan tidak hilang diam-diam.
fn profile_state_corrupt() -> Option<String> {
    let path = profile_state_path();
    match std::fs::read_to_string(&path) {
        Ok(text) if parse_profile_state(&text).is_none() => Some(format!(
            "Profile state file {} is corrupt and was left untouched; if services were stopped they are not recorded here. Fix or remove it manually first.",
            path.display()
        )),
        _ => None,
    }
}

/// Sisa service yang belum berhasil dipulihkan, untuk retry.
fn remaining_after_restore(stopped: &[String], restored: &[String]) -> Vec<String> {
    stopped
        .iter()
        .filter(|n| !restored.contains(n))
        .cloned()
        .collect()
}

fn scan_profile() -> ProfileState {
    let mut state = ProfileState::default();
    match std::fs::read_to_string(profile_state_path()) {
        Ok(text) => match parse_profile_state(&text) {
            Some(parsed) => state = parsed,
            None => {
                state.note =
                    "Profile state file is unreadable; if services were stopped they are not recorded here."
                        .to_string();
            }
        },
        Err(_) => {}
    }
    #[cfg(windows)]
    {
        let names: Vec<String> = PROFILE_SERVICES
            .iter()
            .map(|(n, _)| format!("'{}'", n))
            .collect();
        let script = format!(
            "$null=Get-Command Get-Service -ErrorAction Stop; foreach ($n in @({})) {{ $s=Get-Service -Name $n -ErrorAction SilentlyContinue; if ($s) {{ \"$n|$($s.Status)\" }} else {{ \"$n|Missing\" }} }}",
            names.join(",")
        );
        match run_ps(&script) {
            Ok(text) => {
                for line in text.lines() {
                    if let Some((name, status)) = line.trim().split_once('|') {
                        state.running.push((
                            name.to_string(),
                            parse_service_status(status).to_string(),
                        ));
                    }
                }
            }
            Err(e) => {
                state.note = format!("Service status check failed: {}", e);
            }
        }
    }
    #[cfg(not(windows))]
    {
        state.running = PROFILE_SERVICES
            .iter()
            .map(|(n, _)| (n.to_string(), "Running".to_string()))
            .collect();
    }
    state
}

#[cfg(windows)]
fn set_power_scheme(target: &str) -> Result<String, String> {
    // Kembalikan GUID aktif terverifikasi sesudah set.
    run_ps(&format!(
        "& powercfg.exe /setactive {}; if ($LASTEXITCODE -ne 0) {{ throw \"powercfg /setactive failed with exit $LASTEXITCODE\" }}",
        target
    ))?;
    let text = run_ps(
        "& powercfg.exe /getactivescheme; if ($LASTEXITCODE -ne 0) { throw \"powercfg /getactivescheme failed with exit $LASTEXITCODE\" }",
    )?;
    let guid = parse_power_scheme(&text);
    if guid.is_empty() {
        return Err("powercfg did not report an active scheme GUID".to_string());
    }
    Ok(guid)
}

/// Status sesudah timeout yang wajib dicatat untuk Work restore:
/// sudah berhenti, atau sedang berhenti (StopPending) dan bisa
/// berhenti sesudah kita menyerah menunggu.
fn stop_status_recorded(status: &str) -> bool {
    matches!(status, "Stopped" | "StopPending")
}

#[cfg(windows)]
fn service_status_now(name: &str) -> Result<String, String> {
    let text = run_ps(&format!(
        "$s=Get-Service -Name '{}' -ErrorAction SilentlyContinue; if ($s) {{ \"$($s.Status)\" }} else {{ 'Missing' }}",
        ps_escape(name)
    ))?;
    Ok(parse_service_status(text.trim()).to_string())
}

/// Hasil stop profil: (terverifikasi berhenti, catatan jujur).
/// Err berarti service tidak dicatat untuk restore.
#[cfg(windows)]
fn stop_profile_service(name: &str) -> Result<(bool, Option<String>), String> {
    // Tanpa -Force: service dengan dependen yang jalan gagal
    // jujur, dependen tidak ikut dihentikan diam-diam.
    let script = format!(
        "$err=''; try {{ Stop-Service -Name '{n}' -ErrorAction Stop }} catch {{ $err=$_.Exception.Message }}; $deadline=(Get-Date).AddSeconds(10); do {{ $s=Get-Service -Name '{n}' -ErrorAction SilentlyContinue; if (-not $s) {{ break }}; if ($s.Status -eq 'Stopped') {{ break }}; Start-Sleep -Milliseconds 250 }} while ((Get-Date) -lt $deadline); if ($s) {{ \"$($s.Status)|$err\" }} else {{ \"Missing|$err\" }}",
        n = ps_escape(name)
    );
    let text = run_ps(&script)?;
    let (status, err) = text.trim().split_once('|').unwrap_or((text.trim(), ""));
    let status = parse_service_status(status);
    if status == "Stopped" {
        return Ok((true, None));
    }
    if status == "StopPending" {
        // Timeout 10 detik bukan bukti gagal: cek ulang keadaan
        // sebenarnya sebelum memutuskan. Service yang berhenti
        // terlambat tetap dicatat supaya Work restore
        // menghidupkannya lagi.
        return match service_status_now(name) {
            Ok(now) if now == "Stopped" => Ok((
                true,
                Some(format!(
                    "{} stopped after the 10s timeout (verified on re-check, recorded for Work restore)",
                    name
                )),
            )),
            Ok(now) if stop_status_recorded(&now) => Ok((
                false,
                Some(format!(
                    "{} is still {} after the 10s timeout; recorded so Work restore will restart it",
                    name, now
                )),
            )),
            Ok(now) => Err(format!(
                "{} is {} on re-check after the 10s timeout, not recorded for restore",
                name, now
            )),
            Err(e) => Ok((
                false,
                Some(format!(
                    "{} was StopPending at the 10s timeout and the re-check failed ({}); recorded for Work restore to be safe",
                    name, e
                )),
            )),
        };
    }
    Err(format!(
        "{} is {} {}",
        name,
        status,
        if err.trim().is_empty() {
            String::new()
        } else {
            format!("({})", err.trim())
        }
    ))
}

#[cfg(windows)]
fn start_profile_service(name: &str) -> Result<(), String> {
    let script = format!(
        "$err=''; $s=Get-Service -Name '{n}' -ErrorAction SilentlyContinue; if (-not $s) {{ \"Missing|service not found\" }} else {{ if ($s.Status -ne 'Running') {{ try {{ Start-Service -Name '{n}' -ErrorAction Stop }} catch {{ $err=$_.Exception.Message }} }}; $deadline=(Get-Date).AddSeconds(10); do {{ $s=Get-Service -Name '{n}' -ErrorAction SilentlyContinue; if (-not $s) {{ break }}; if ($s.Status -eq 'Running') {{ break }}; Start-Sleep -Milliseconds 250 }} while ((Get-Date) -lt $deadline); if ($s) {{ \"$($s.Status)|$err\" }} else {{ \"Missing|$err\" }} }}",
        n = ps_escape(name)
    );
    let text = run_ps(&script)?;
    let (status, err) = text.trim().split_once('|').unwrap_or((text.trim(), ""));
    if parse_service_status(status) == "Running" {
        Ok(())
    } else {
        Err(format!(
            "{} is {} {}",
            name,
            parse_service_status(status),
            if err.trim().is_empty() {
                String::new()
            } else {
                format!("({})", err.trim())
            }
        ))
    }
}

fn apply_game_profile() -> Result<String, String> {
    #[cfg(not(windows))]
    {
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        if let Some(corrupt) = profile_state_corrupt() {
            return Err(corrupt);
        }
        let before = scan_profile();
        if before.active {
            return Err("Game profile is already active (or a restore is still pending). Restore Work first.".to_string());
        }
        if before.running.is_empty() && !before.note.is_empty() {
            return Err(format!(
                "Service states could not be read, nothing changed. {}",
                before.note
            ));
        }
        let scheme_text = run_ps(
            "& powercfg.exe /getactivescheme; if ($LASTEXITCODE -ne 0) { throw \"powercfg /getactivescheme failed with exit $LASTEXITCODE\" }",
        )?;
        let scheme = parse_power_scheme(&scheme_text);
        if scheme.is_empty() {
            return Err("Current power plan GUID could not be read, nothing changed.".to_string());
        }
        let planned: Vec<String> = before
            .running
            .iter()
            .filter(|(_, status)| status == "Running")
            .map(|(n, _)| n.clone())
            .collect();
        // State ditulis SEBELUM mutasi apa pun: crash di tengah
        // tetap meninggalkan catatan untuk Work restore.
        let mut state = ProfileState {
            active: true,
            phase: "applying".to_string(),
            stopped: planned.clone(),
            scheme: scheme.clone(),
            scheme_switched: false,
            running: Vec::new(),
            note: String::new(),
        };
        write_profile_state(&state)?;
        let mut stopped = Vec::new();
        let mut verified_stopped = 0usize;
        let mut failures: Vec<String> = Vec::new();
        // Power plan dulu: begitu switch terverifikasi,
        // scheme_switched=true langsung ditulis ke disk sebelum
        // service dihentikan, supaya crash di tengah tidak
        // meninggalkan power plan berubah tanpa catatan restore.
        let already_high = scheme.eq_ignore_ascii_case(HIGH_PERF_GUID);
        let mut power_ok = already_high;
        if !already_high {
            match set_power_scheme("SCHEME_MIN") {
                Ok(guid) if guid.eq_ignore_ascii_case(HIGH_PERF_GUID) => {
                    power_ok = true;
                    state.scheme_switched = true;
                    if let Err(e) = write_profile_state(&state) {
                        failures.push(format!(
                            "power plan switched to High performance but scheme_switched could not be saved ({}); restore the previous power plan manually if Work restore does not",
                            e
                        ));
                    }
                }
                Ok(guid) => failures.push(format!(
                    "power plan read-back is {}, not High performance",
                    guid
                )),
                Err(e) => failures.push(format!("power plan switch failed: {}", e)),
            }
        }
        for name in &planned {
            match stop_profile_service(name) {
                Ok((verified, note)) => {
                    stopped.push(name.clone());
                    if verified {
                        verified_stopped += 1;
                    }
                    if let Some(note) = note {
                        failures.push(note);
                    }
                }
                Err(e) => failures.push(e),
            }
        }
        if stopped.is_empty() && !power_ok {
            // Tidak ada yang berubah: bersihkan state, lapor gagal.
            let cleared = ProfileState::default();
            let _ = write_profile_state(&cleared);
            return Err(format!(
                "Game profile not applied, nothing was changed. {}",
                failures.join("; ")
            ));
        }
        state.phase = "active".to_string();
        state.stopped = stopped.clone();
        let state_note = match write_profile_state(&state) {
            Ok(()) => String::new(),
            Err(e) => format!(
                " Warning: {} The earlier state still lists all planned services, Work restore will attempt each one.",
                e
            ),
        };
        let still_stopping = stopped.len() - verified_stopped;
        let mut msg = format!(
            "Game profile on: {} service(s) stopped and verified{}, power plan {}. Restore with Work profile.{}",
            verified_stopped,
            if still_stopping > 0 {
                format!(
                    ", {} recorded while still stopping",
                    still_stopping
                )
            } else {
                String::new()
            },
            if power_ok {
                "High performance verified"
            } else {
                "NOT switched"
            },
            state_note
        );
        if !failures.is_empty() {
            msg = format!("PARTIAL: {} Failed: {}", msg, failures.join("; "));
        }
        Ok(msg)
    }
}

fn restore_work_profile() -> Result<String, String> {
    #[cfg(not(windows))]
    {
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        if let Some(corrupt) = profile_state_corrupt() {
            return Err(corrupt);
        }
        let state = scan_profile();
        if !state.active {
            return Err("Game profile is not active".to_string());
        }
        let mut restored: Vec<String> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for name in &state.stopped {
            match start_profile_service(name) {
                Ok(()) => restored.push(name.clone()),
                Err(e) => failures.push(e),
            }
        }
        let remaining = remaining_after_restore(&state.stopped, &restored);
        let mut scheme_done = !state.scheme_switched;
        let mut scheme_note = String::new();
        if state.scheme_switched {
            if state.scheme.is_empty() {
                // State lama tanpa GUID: tidak bisa dipulihkan
                // otomatis dan tidak diklaim pulih.
                scheme_note = " Previous power plan was not recorded in the old state file, so it was NOT restored; check it manually in Windows Settings.".to_string();
                scheme_done = true;
            } else {
                match set_power_scheme(&state.scheme) {
                    Ok(guid) if guid.eq_ignore_ascii_case(&state.scheme) => {
                        scheme_done = true;
                    }
                    Ok(guid) => failures.push(format!(
                        "power plan read-back is {}, not the recorded {}",
                        guid, state.scheme
                    )),
                    Err(e) => failures.push(format!("power plan restore failed: {}", e)),
                }
            }
        }
        if remaining.is_empty() && scheme_done {
            let cleared = ProfileState::default();
            write_profile_state(&cleared).map_err(|e| {
                format!(
                    "Services and power plan restored, but the state file could not be cleared: {}. Click Restore again to re-verify.",
                    e
                )
            })?;
            return Ok(format!(
                "Work profile restored: {} service(s) running and verified{}.{}",
                restored.len(),
                if state.scheme_switched && !state.scheme.is_empty() {
                    ", previous power plan restored and verified"
                } else {
                    ""
                },
                scheme_note
            ));
        }
        // Gagal sebagian: state dipertahankan untuk retry, hanya
        // sisa yang belum pulih yang dicatat.
        let kept = ProfileState {
            active: true,
            phase: "restoring".to_string(),
            stopped: remaining.clone(),
            scheme: if scheme_done {
                String::new()
            } else {
                state.scheme.clone()
            },
            scheme_switched: !scheme_done,
            running: Vec::new(),
            note: String::new(),
        };
        let kept_note = match write_profile_state(&kept) {
            Ok(()) => " State kept: click Restore Work again to retry.".to_string(),
            Err(e) => format!(" Warning: could not update state file: {}", e),
        };
        Ok(format!(
            "PARTIAL: Work restore incomplete. {} service(s) restored, {} still not running. Failed: {}.{}{}",
            restored.len(),
            remaining.len(),
            failures.join("; "),
            scheme_note,
            kept_note
        ))
    }
}

// ---------- Context menu manager ----------

#[derive(Clone, Debug)]
struct CtxItem {
    kind: String, // handler | verb
    name: String,
    scope: String,
    key: String, // CLSID handler, atau nama verb
    enabled: bool,
    risky: bool,
}

const CTX_SCOPES: &[&str] = &[
    "*",
    "Directory",
    "Directory\\Background",
    "Drive",
    "Folder",
    "AllFileSystemObjects",
    "DesktopBackground",
];

/// Verb inti yang tidak pernah ditawarkan untuk dimatikan.
const CTX_PROTECTED_VERBS: &[&str] = &["open", "explore", "runas", "opennewprocess", "properties"];

const CTX_SCRIPT: &str = r#"
$items = @()
$blocked = @()
$bp = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked'
$bkey = Get-ItemProperty -LiteralPath $bp -ErrorAction SilentlyContinue
if ($bkey) { $blocked = @($bkey.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | ForEach-Object { $_.Name }) }
foreach ($scope in @('*','Directory','Directory\Background','Drive','Folder','AllFileSystemObjects','DesktopBackground')) {
    $hp = "Registry::HKEY_CLASSES_ROOT\$scope\shellex\ContextMenuHandlers"
    # -LiteralPath wajib: scope '*' adalah nama kunci harfiah,
    # bukan wildcard PowerShell yang mengembang ke semua subkunci HKCR.
    foreach ($sub in Get-ChildItem -LiteralPath $hp -ErrorAction SilentlyContinue) {
        $clsid = [string](Get-ItemProperty -LiteralPath $sub.PSPath -ErrorAction SilentlyContinue).'(default)'
        if (-not $clsid) { continue }
        $items += [PSCustomObject]@{ Kind='handler'; Name=[string]$sub.PSChildName; Scope=[string]$scope; Key=$clsid; Enabled=[bool]($blocked -notcontains $clsid) }
    }
    $vp = "Registry::HKEY_CLASSES_ROOT\$scope\shell"
    foreach ($sub in Get-ChildItem -LiteralPath $vp -ErrorAction SilentlyContinue) {
        $verb = [string]$sub.PSChildName
        if ($verb -in @('open','explore','runas','opennewprocess','properties')) { continue }
        $props = Get-ItemProperty -LiteralPath $sub.PSPath -ErrorAction SilentlyContinue
        $label = [string]$props.MUIVerb
        if (-not $label) { $label = [string]$props.'(default)' }
        if (-not $label) { $label = $verb }
        $disabled = $null -ne $props.LegacyDisable
        $items += [PSCustomObject]@{ Kind='verb'; Name=$label; Scope=[string]$scope; Key=$verb; Enabled=[bool](-not $disabled) }
    }
}
@($items) | ConvertTo-Json -Depth 3 -Compress
"#;

fn parse_ctx(text: &str) -> Vec<CtxItem> {
    json_items(text)
        .iter()
        .map(|v| {
            let name = jstr(v, "Name");
            let key = jstr(v, "Key");
            CtxItem {
                risky: risky_terms_match(&format!("{} {}", name, key)),
                kind: jstr(v, "Kind"),
                name,
                scope: jstr(v, "Scope"),
                key,
                enabled: jbool(v, "Enabled"),
            }
        })
        .filter(|i| {
            !i.name.is_empty()
                && CTX_SCOPES.contains(&i.scope.as_str())
                && !(i.kind == "verb"
                    && CTX_PROTECTED_VERBS.contains(&i.key.to_lowercase().as_str()))
        })
        .collect()
}

fn scan_ctx() -> Result<Vec<CtxItem>, String> {
    #[cfg(not(windows))]
    {
        return Ok(vec![
            CtxItem { kind: "handler".into(), name: "DEMO: Archiver".into(), scope: "*".into(), key: "{DEMO-CLSID}".into(), enabled: true, risky: false },
            CtxItem { kind: "verb".into(), name: "DEMO: Edit with Notepad".into(), scope: "*".into(), key: "editdemo".into(), enabled: false, risky: false },
        ]);
    }
    #[cfg(windows)]
    {
        let text = run_ps(CTX_SCRIPT)?;
        Ok(parse_ctx(&text))
    }
}

/// Skrip toggle handler (daftar Blocked per pengguna). Semua path
/// registry memakai -LiteralPath dan read-back mengambil seluruh
/// kunci lalu mengakses properti secara harfiah, supaya karakter
/// wildcard (* ? [ ]) di nama tidak pernah mengembang.
fn ctx_handler_script(key: &str, name: &str, enable: bool) -> String {
    let path = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Blocked";
    if enable {
        format!(
            "$p='{path}'; if (Test-Path -LiteralPath $p) {{ $cur=(Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).'{key}'; if ($null -ne $cur) {{ Remove-ItemProperty -LiteralPath $p -Name '{key}' }} }}; $check=$null; if (Test-Path -LiteralPath $p) {{ $check=(Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).'{key}' }}; if ($null -ne $check) {{ throw 'Blocked list read-back still contains the handler' }}",
            path = path,
            key = ps_escape(key)
        )
    } else {
        format!(
            "$p='{path}'; if (-not (Test-Path -LiteralPath $p)) {{ New-Item -Path $p -Force | Out-Null }}; New-ItemProperty -LiteralPath $p -Name '{key}' -Value '{name}' -Force | Out-Null; $check=(Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).'{key}'; if ($null -eq $check) {{ throw 'Blocked list read-back does not contain the handler' }}",
            path = path,
            key = ps_escape(key),
            name = ps_escape(name)
        )
    }
}

/// Skrip toggle verb (LegacyDisable). -LiteralPath wajib: scope
/// '*' dan nama verb yang mengandung * ? [ ] adalah nama kunci
/// harfiah. Tanpa itu PowerShell mengembang ke banyak ekstensi
/// HKCR dan toggle menulis/menghapus LegacyDisable massal.
fn ctx_verb_script(scope: &str, key: &str, enable: bool) -> String {
    let path = format!("Registry::HKEY_CLASSES_ROOT\\{}\\shell\\{}", scope, key);
    if enable {
        format!(
            "$p='{path}'; $cur=(Get-ItemProperty -LiteralPath $p -Name 'LegacyDisable' -ErrorAction SilentlyContinue).LegacyDisable; if ($null -ne $cur) {{ Remove-ItemProperty -LiteralPath $p -Name 'LegacyDisable' }}; $check=(Get-ItemProperty -LiteralPath $p -Name 'LegacyDisable' -ErrorAction SilentlyContinue).LegacyDisable; if ($null -ne $check) {{ throw 'LegacyDisable read-back still present' }}",
            path = ps_escape(&path)
        )
    } else {
        format!(
            "$p='{path}'; New-ItemProperty -LiteralPath $p -Name 'LegacyDisable' -Value '' -Force | Out-Null; $check=(Get-ItemProperty -LiteralPath $p -Name 'LegacyDisable' -ErrorAction SilentlyContinue).LegacyDisable; if ($null -eq $check) {{ throw 'LegacyDisable read-back missing' }}",
            path = ps_escape(&path)
        )
    }
}

/// Handler dimatikan lewat daftar Blocked per pengguna (cara
/// standar Windows, reversible). Verb lewat nilai LegacyDisable.
/// Keduanya diverifikasi read-back sebelum dilaporkan sukses.
fn toggle_ctx(item: &CtxItem, enable: bool) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = (item, enable);
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        if !CTX_SCOPES.contains(&item.scope.as_str()) {
            return Err("Unknown context menu scope".to_string());
        }
        let script = match item.kind.as_str() {
            "handler" => ctx_handler_script(&item.key, &item.name, enable),
            "verb" => {
                if CTX_PROTECTED_VERBS.contains(&item.key.to_lowercase().as_str()) {
                    return Err("Protected verb".to_string());
                }
                ctx_verb_script(&item.scope, &item.key, enable)
            }
            other => return Err(format!("Unknown context menu kind: {}", other)),
        };
        run_ps(&script)?;
        Ok(format!(
            "{} {} ({}) (verified)",
            if enable { "Enabled" } else { "Disabled" },
            item.name,
            item.scope
        ))
    }
}

// ---------- Winget ----------

#[derive(Clone, Debug)]
struct WingetItem {
    name: String,
    id: String,
    version: String,
    available: String,
}

/// Parse tabel `winget upgrade` dari posisi kolom header.
fn parse_winget_upgrade(text: &str) -> Vec<WingetItem> {
    let mut items = Vec::new();
    let mut cols: Option<(usize, usize, usize, usize)> = None;
    for line in text.lines() {
        let line = line.trim_end();
        if cols.is_none() {
            if line.contains("Name") && line.contains("Id") && line.contains("Version") {
                let id_at = line.find("Id").unwrap_or(0);
                let ver_at = line.find("Version").unwrap_or(0);
                let avail_at = line.find("Available").unwrap_or(ver_at + 8);
                cols = Some((0, id_at, ver_at, avail_at));
            }
            continue;
        }
        let (n_at, id_at, ver_at, avail_at) = cols.unwrap();
        if line.trim().is_empty()
            || line.trim_start().starts_with('-')
            || line.contains("upgrades available")
            || line.contains("No installed package")
        {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let slice = |from: usize, to: usize| -> String {
            if from >= chars.len() {
                return String::new();
            }
            chars[from..to.min(chars.len())]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let name = slice(n_at, id_at);
        let id = slice(id_at, ver_at);
        let version = slice(ver_at, avail_at);
        let available = slice(avail_at, chars.len())
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        if !name.is_empty() && !id.is_empty() && !available.is_empty() {
            items.push(WingetItem {
                name,
                id,
                version,
                available,
            });
        }
    }
    items
}

const WINGET_TASK: &str = "AetherToolbox Winget Upgrade";

/// Argumen upgrade nyata: tanpa --include-unknown, paket versi
/// tidak diketahui tidak ikut di-upgrade membabi buta. Preview
/// boleh menampilkannya dengan label jujur.
const WINGET_UPGRADE_ARGS: &str =
    "upgrade --all --silent --accept-package-agreements --accept-source-agreements";

/// Pisahkan baris EXITCODE=n yang ditambahkan skrip penangkap.
fn split_winget_exit(text: &str) -> (String, Option<i64>) {
    let mut code = None;
    let mut kept: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("EXITCODE=") {
            code = rest.trim().parse::<i64>().ok();
        } else {
            kept.push(line);
        }
    }
    (kept.join("\n"), code)
}

/// Bedakan cek gagal dari benar-benar up to date. Daftar kosong
/// hanya berarti up to date kalau winget keluar bersih atau
/// menyatakan tidak ada paket yang cocok.
fn winget_scan_decision(items: usize, exit: Option<i64>, output: &str) -> Result<(), String> {
    if items > 0 {
        return match exit {
            Some(0) => Ok(()),
            Some(code) => Err(format!(
                "winget check partially failed with exit {} ({} upgrade(s) were listed but the list may be incomplete): {}",
                code,
                items,
                output
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("no output")
                    .trim()
            )),
            None => Err("winget check failed: no exit code reported".to_string()),
        };
    }
    let lower = output.to_lowercase();
    if lower.contains("no installed package")
        || lower.contains("no applicable")
        || lower.contains("no available upgrade")
    {
        return Ok(());
    }
    match exit {
        Some(0) => Ok(()),
        Some(code) => Err(format!(
            "winget check failed with exit {}: {}",
            code,
            output
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("no output")
                .trim()
        )),
        None => Err("winget check failed: no exit code reported".to_string()),
    }
}

fn count_winget_success(text: &str) -> usize {
    text.lines()
        .filter(|l| l.contains("Successfully installed"))
        .count()
}

fn winget_task_present() -> Result<bool, String> {
    #[cfg(not(windows))]
    {
        return Ok(false);
    }
    #[cfg(windows)]
    {
        let text = run_ps(&format!(
            "if (@(Get-ScheduledTask | Where-Object {{ $_.TaskName -eq '{}' }}).Count -gt 0) {{ 'yes' }} else {{ 'no' }}",
            WINGET_TASK
        ))?;
        Ok(text.trim() == "yes")
    }
}

fn scan_winget() -> Result<(Vec<WingetItem>, bool), String> {
    #[cfg(not(windows))]
    {
        return Ok((
            vec![WingetItem {
                name: "DEMO: Example App".into(),
                id: "Demo.Example".into(),
                version: "1.0".into(),
                available: "1.1".into(),
            }],
            false,
        ));
    }
    #[cfg(windows)]
    {
        let check = run_ps(
            "if (Get-Command winget.exe -ErrorAction SilentlyContinue) { 'yes' } else { 'no' }",
        )?;
        if check.trim() != "yes" {
            return Err(
                "winget not found. Install App Installer from Microsoft Store first.".to_string(),
            );
        }
        // Preview termasuk versi tidak diketahui, dilabeli di UI.
        let raw = run_ps(
            "$o = & winget.exe upgrade --include-unknown --accept-source-agreements 2>&1 | Out-String; $c = $LASTEXITCODE; $o; \"EXITCODE=$c\"; $global:LASTEXITCODE = 0",
        )?;
        let (output, exit) = split_winget_exit(&raw);
        let items = parse_winget_upgrade(&output);
        winget_scan_decision(items.len(), exit, &output)?;
        let task = winget_task_present()?;
        Ok((items, task))
    }
}

fn winget_upgrade_all() -> Result<String, String> {
    #[cfg(not(windows))]
    {
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        let raw = run_ps(&format!(
            "$o = & winget.exe {} 2>&1 | Out-String; $c = $LASTEXITCODE; $o; \"EXITCODE=$c\"; $global:LASTEXITCODE = 0",
            WINGET_UPGRADE_ARGS
        ))?;
        let (output, exit) = split_winget_exit(&raw);
        let installed = count_winget_success(&output);
        let tail: Vec<&str> = output
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(4)
            .collect();
        let tail = tail.into_iter().rev().collect::<Vec<_>>().join(" | ");
        match exit {
            Some(0) => Ok(format!(
                "winget upgrade finished successfully ({} package(s) reported installed). {}",
                installed, tail
            )),
            Some(code) => Ok(format!(
                "PARTIAL: winget upgrade exited with code {} ({} package(s) reported installed, others may have failed or had no applicable upgrade). Rescan shows what remains. {}",
                code, installed, tail
            )),
            None => Err("winget upgrade result unknown: no exit code reported".to_string()),
        }
    }
}

/// Jadwal opsional pilihan pengguna: tugas terjadwal mingguan
/// RunLevel Highest (elevated), bukan background service Toolbox.
/// Register/unregister diverifikasi read-back.
fn set_winget_schedule(enable: bool) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = enable;
        return Err("Demo mode: real action only works on Windows".to_string());
    }
    #[cfg(windows)]
    {
        if enable {
            let script = format!(
                "$a=New-ScheduledTaskAction -Execute 'winget.exe' -Argument '{args}'; $t=New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 10:00; Register-ScheduledTask -TaskName '{task}' -Action $a -Trigger $t -RunLevel Highest -Force | Out-Null; $check=Get-ScheduledTask -TaskName '{task}'; if ($check.Principal.RunLevel -ne 'Highest') {{ throw \"Scheduled task read-back RunLevel is $($check.Principal.RunLevel), not Highest\" }}; $arg=[string]$check.Actions[0].Arguments; if ($arg -notlike '*upgrade --all*' -or $arg -like '*include-unknown*') {{ throw \"Scheduled task read-back arguments unexpected: $arg\" }}",
                args = WINGET_UPGRADE_ARGS,
                task = WINGET_TASK
            );
            run_ps(&script)?;
            if !winget_task_present()? {
                return Err("Weekly winget schedule read-back: task not found after registering".to_string());
            }
            Ok("Weekly winget upgrade scheduled and verified: Sunday 10:00, RunLevel Highest (elevated), silent, unknown-version packages skipped. Remove it here any time.".to_string())
        } else {
            let script = format!(
                "if (Get-ScheduledTask -TaskName '{task}' -ErrorAction SilentlyContinue) {{ Unregister-ScheduledTask -TaskName '{task}' -Confirm:$false }}; if (Get-ScheduledTask -TaskName '{task}' -ErrorAction SilentlyContinue) {{ throw 'Scheduled task still present after unregister' }}",
                task = WINGET_TASK
            );
            run_ps(&script)?;
            if winget_task_present()? {
                return Err("Weekly winget schedule read-back: task still present".to_string());
            }
            Ok("Weekly winget upgrade schedule removed and verified.".to_string())
        }
    }
}

// ---------- UI ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Disk,
    Startup,
    Profile,
    Ctx,
    Winget,
}

enum Ev {
    Log(String),
    Disk(Vec<DiskCat>),
    Map(Vec<MapEntry>, String),
    Startup(Vec<StartupItem>),
    Ctx(Vec<CtxItem>),
    Winget(Vec<WingetItem>, bool),
    WingetError(String),
    WingetTask(bool),
    WingetTaskUnknown,
    Profile(ProfileState),
    Done,
}

pub struct CleanupApp {
    terang: bool,
    english: bool,
    tab: Tab,
    tx: Sender<Ev>,
    rx: Receiver<Ev>,
    busy: Option<String>,
    log: Vec<String>,
    disk: Vec<DiskCat>,
    disk_scanned: bool,
    confirm_clean: bool,
    map_entries: Vec<MapEntry>,
    map_root_label: String,
    map_note: String,
    startup: Vec<StartupItem>,
    startup_scanned: bool,
    profile: ProfileState,
    profile_scanned: bool,
    confirm_profile: bool,
    ctx_items: Vec<CtxItem>,
    ctx_scanned: bool,
    winget: Vec<WingetItem>,
    winget_scanned: bool,
    winget_task: bool,
    winget_task_checked: bool,
    winget_task_unknown: bool,
    winget_error: Option<String>,
    confirm_winget: bool,
    confirm_schedule: bool,
    pending_confirm: Option<String>,
}

impl CleanupApp {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            terang: false,
            english: true,
            tab: Tab::Disk,
            tx,
            rx,
            busy: None,
            log: Vec::new(),
            disk: Vec::new(),
            disk_scanned: false,
            confirm_clean: false,
            map_entries: Vec::new(),
            map_root_label: String::new(),
            map_note: String::new(),
            startup: Vec::new(),
            startup_scanned: false,
            profile: ProfileState::default(),
            profile_scanned: false,
            confirm_profile: false,
            ctx_items: Vec::new(),
            ctx_scanned: false,
            winget: Vec::new(),
            winget_scanned: false,
            winget_task: false,
            winget_task_checked: false,
            winget_task_unknown: false,
            winget_error: None,
            confirm_winget: false,
            confirm_schedule: false,
            pending_confirm: None,
        }
    }

    pub fn set_prefs(&mut self, terang: bool, english: bool) {
        self.terang = terang;
        self.english = english;
    }

    fn t<'a>(&self, en: &'a str, id: &'a str) -> &'a str {
        if self.english {
            en
        } else {
            id
        }
    }

    fn muted(&self) -> egui::Color32 {
        if self.terang {
            egui::Color32::from_rgb(105, 98, 88)
        } else {
            egui::Color32::from_rgb(168, 159, 145)
        }
    }

    fn push_log(&mut self, line: String) {
        crate::append_log(&format!("Cleanup: {}", line));
        self.log.push(line);
        if self.log.len() > 200 {
            self.log.drain(0..50);
        }
    }

    pub fn poll(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Ev::Log(line) => self.push_log(line),
                Ev::Disk(cats) => {
                    self.disk = cats;
                    self.disk_scanned = true;
                    self.confirm_clean = false;
                }
                Ev::Map(entries, note) => {
                    self.map_entries = entries;
                    self.map_note = note;
                }
                Ev::Startup(items) => {
                    self.startup = items;
                    self.startup_scanned = true;
                }
                Ev::Ctx(items) => {
                    self.ctx_items = items;
                    self.ctx_scanned = true;
                }
                Ev::Winget(items, task) => {
                    self.winget = items;
                    self.winget_task = task;
                    self.winget_task_checked = true;
                    self.winget_task_unknown = false;
                    self.winget_error = None;
                    self.winget_scanned = true;
                    self.confirm_winget = false;
                }
                Ev::WingetError(e) => {
                    self.winget_error = Some(e);
                    self.winget_scanned = true;
                    self.confirm_winget = false;
                }
                Ev::WingetTask(task) => {
                    self.winget_task = task;
                    self.winget_task_checked = true;
                    self.winget_task_unknown = false;
                    self.confirm_schedule = false;
                }
                Ev::WingetTaskUnknown => {
                    // Cek gagal bukan berarti jadwal mati: tampil
                    // unknown, jangan tawarkan Schedule seolah off.
                    self.winget_task_checked = true;
                    self.winget_task_unknown = true;
                    self.confirm_schedule = false;
                }
                Ev::Profile(state) => {
                    self.profile = state;
                    self.profile_scanned = true;
                    self.confirm_profile = false;
                }
                Ev::Done => self.busy = None,
            }
        }
    }

    fn spawn<F>(&mut self, label: &str, work: F)
    where
        F: FnOnce(&Sender<Ev>) + Send + 'static,
    {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label.to_string());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            work(&tx);
            let _ = tx.send(Ev::Done);
        });
    }

    fn scan_disk(&mut self) {
        self.spawn("Scanning disk", |tx| {
            let cats = scan_disk_categories();
            let total: u64 = cats.iter().map(|c| c.bytes).sum();
            let _ = tx.send(Ev::Log(format!(
                "Disk scan done: {} reclaimable across {} categories.",
                format_size(total),
                cats.len()
            )));
            let _ = tx.send(Ev::Disk(cats));
        });
    }

    fn clean_selected(&mut self) {
        let ids: Vec<String> = self
            .disk
            .iter()
            .filter(|c| c.selected && c.bytes > 0)
            .map(|c| c.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.spawn("Cleaning", move |tx| {
            let mut freed = 0u64;
            let mut removed = 0u64;
            let mut skipped = 0u64;
            for id in &ids {
                let res = clean_category(id);
                freed += res.freed;
                removed += res.removed;
                skipped += res.skipped;
                let _ = tx.send(Ev::Log(format!(
                    "{}: freed {}, {} file(s) removed permanently, {} skipped.{}",
                    id,
                    format_size(res.freed),
                    res.removed,
                    res.skipped,
                    if res.note.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", res.note)
                    }
                )));
            }
            let _ = tx.send(Ev::Log(format!(
                "Clean done: {} freed, {} file(s) removed permanently, {} skipped.",
                format_size(freed),
                removed,
                skipped
            )));
            let _ = tx.send(Ev::Disk(scan_disk_categories()));
        });
    }

    fn scan_map(&mut self, label: String, root: PathBuf) {
        self.map_root_label = label.clone();
        self.spawn("Mapping disk", move |tx| {
            let (entries, note) = disk_map(&root);
            let _ = tx.send(Ev::Log(format!(
                "Disk map for {} done: {} folder(s) listed.",
                label,
                entries.len()
            )));
            let _ = tx.send(Ev::Map(entries, note));
        });
    }

    fn scan_startup(&mut self) {
        self.spawn("Scanning startup", |tx| match scan_startup() {
            Ok(items) => {
                let _ = tx.send(Ev::Log(format!("Startup scan: {} item(s).", items.len())));
                let _ = tx.send(Ev::Startup(items));
            }
            Err(e) => {
                let _ = tx.send(Ev::Log(e));
            }
        });
    }

    fn toggle_startup_item(&mut self, item: StartupItem) {
        let enable = !item.enabled;
        self.spawn("Updating startup", move |tx| {
            match toggle_startup(&item, enable) {
                Ok(msg) => {
                    let _ = tx.send(Ev::Log(msg));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!("Startup toggle failed: {}", e)));
                }
            }
            if let Ok(items) = scan_startup() {
                let _ = tx.send(Ev::Startup(items));
            }
        });
    }

    fn scan_profile(&mut self) {
        self.spawn("Checking profile", |tx| {
            let _ = tx.send(Ev::Profile(scan_profile()));
        });
    }

    fn apply_profile(&mut self, game: bool) {
        self.spawn("Applying profile", move |tx| {
            let result = if game {
                apply_game_profile()
            } else {
                restore_work_profile()
            };
            match result {
                Ok(msg) => {
                    let _ = tx.send(Ev::Log(msg));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!("Profile failed: {}", e)));
                }
            }
            let _ = tx.send(Ev::Profile(scan_profile()));
        });
    }

    fn scan_ctx(&mut self) {
        self.spawn("Scanning context menu", |tx| match scan_ctx() {
            Ok(items) => {
                let _ = tx.send(Ev::Log(format!(
                    "Context menu scan: {} item(s).",
                    items.len()
                )));
                let _ = tx.send(Ev::Ctx(items));
            }
            Err(e) => {
                let _ = tx.send(Ev::Log(e));
            }
        });
    }

    fn toggle_ctx_item(&mut self, item: CtxItem) {
        let enable = !item.enabled;
        self.spawn("Updating context menu", move |tx| {
            match toggle_ctx(&item, enable) {
                Ok(msg) => {
                    let _ = tx.send(Ev::Log(format!(
                        "{}. Restart Explorer or sign in again to see it everywhere.",
                        msg
                    )));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!("Context menu toggle failed: {}", e)));
                }
            }
            if let Ok(items) = scan_ctx() {
                let _ = tx.send(Ev::Ctx(items));
            }
        });
    }

    fn check_winget_task(&mut self) {
        self.spawn("Checking winget schedule", |tx| {
            match winget_task_present() {
                Ok(task) => {
                    let _ = tx.send(Ev::WingetTask(task));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!(
                        "winget schedule check failed: {}",
                        e
                    )));
                    let _ = tx.send(Ev::WingetTaskUnknown);
                }
            }
        });
    }

    fn scan_winget(&mut self) {
        self.spawn("Checking winget", |tx| match scan_winget() {
            Ok((items, task)) => {
                let _ = tx.send(Ev::Log(format!(
                    "winget: {} upgrade(s) available in preview (including unknown-version packages, which Upgrade all skips).",
                    items.len()
                )));
                let _ = tx.send(Ev::Winget(items, task));
            }
            Err(e) => {
                let _ = tx.send(Ev::Log(format!("winget check failed: {}", e)));
                let _ = tx.send(Ev::WingetError(e));
                // Jadwal tetap dicek supaya Remove selalu terjangkau.
                match winget_task_present() {
                    Ok(task) => {
                        let _ = tx.send(Ev::WingetTask(task));
                    }
                    Err(e) => {
                        let _ = tx.send(Ev::Log(format!(
                            "winget schedule check failed: {}",
                            e
                        )));
                        let _ = tx.send(Ev::WingetTaskUnknown);
                    }
                }
            }
        });
    }

    fn winget_all(&mut self) {
        self.spawn("Upgrading with winget", |tx| {
            match winget_upgrade_all() {
                Ok(msg) => {
                    let _ = tx.send(Ev::Log(msg));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!("winget upgrade failed: {}", e)));
                }
            }
            match scan_winget() {
                Ok((items, task)) => {
                    let _ = tx.send(Ev::Winget(items, task));
                }
                Err(e) => {
                    let _ = tx.send(Ev::WingetError(e));
                    match winget_task_present() {
                        Ok(task) => {
                            let _ = tx.send(Ev::WingetTask(task));
                        }
                        Err(e2) => {
                            let _ = tx.send(Ev::Log(format!(
                                "winget schedule check failed: {}",
                                e2
                            )));
                            let _ = tx.send(Ev::WingetTaskUnknown);
                        }
                    }
                }
            }
        });
    }

    fn winget_schedule(&mut self, enable: bool) {
        self.spawn("Updating winget schedule", move |tx| {
            match set_winget_schedule(enable) {
                Ok(msg) => {
                    let _ = tx.send(Ev::Log(msg));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!("winget schedule failed: {}", e)));
                }
            }
            match winget_task_present() {
                Ok(task) => {
                    let _ = tx.send(Ev::WingetTask(task));
                }
                Err(e) => {
                    let _ = tx.send(Ev::Log(format!(
                        "winget schedule read-back failed: {}",
                        e
                    )));
                    let _ = tx.send(Ev::WingetTaskUnknown);
                }
            }
        });
    }

    fn action_button(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        primary: bool,
        enabled: bool,
    ) -> bool {
        let fill = if primary {
            AKSI_UTAMA
        } else if self.terang {
            egui::Color32::from_rgb(235, 228, 214)
        } else {
            egui::Color32::from_rgb(48, 44, 38)
        };
        let text = if primary {
            egui::RichText::new(label).color(egui::Color32::WHITE)
        } else {
            egui::RichText::new(label)
        };
        ui.add_enabled(
            enabled && self.busy.is_none(),
            egui::Button::new(text)
                .fill(fill)
                .corner_radius(2.0)
                .min_size(egui::vec2(200.0, 42.0)),
        )
        .clicked()
    }

    fn card(&self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        let terang = self.terang;
        let fill = if terang {
            egui::Color32::from_rgb(255, 252, 246)
        } else {
            egui::Color32::from_rgb(36, 33, 28)
        };
        let stroke = if terang {
            egui::Color32::from_rgb(38, 34, 29)
        } else {
            egui::Color32::from_rgb(150, 140, 124)
        };
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0_f32, stroke))
            .corner_radius(2.0)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
        ui.add_space(6.0);
    }

    pub fn ui(&mut self, ctx: &egui::Context) {
        let latar = if self.terang {
            egui::Color32::from_rgb(245, 240, 232)
        } else {
            egui::Color32::from_rgb(24, 22, 19)
        };
        // Log bawah tetap terlihat di semua tab.
        egui::TopBottomPanel::bottom("cleanup-log")
            .exact_height(60.0)
            .frame(
                egui::Frame::new()
                    .fill(latar)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(match &self.busy {
                        Some(label) => format!("LOG  {}...", label),
                        None => "LOG".to_string(),
                    })
                    .size(12.0)
                    .family(egui::FontFamily::Monospace)
                    .color(self.muted()),
                );
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.log {
                            ui.label(
                                egui::RichText::new(line).size(12.5).color(self.muted()),
                            );
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(latar)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                if cfg!(not(windows)) {
                    ui.label(
                        egui::RichText::new(self.t(
                            "Demo mode: values below are examples, real actions only work on Windows.",
                            "Mode demo: nilai di bawah contoh, aksi nyata hanya bekerja di Windows.",
                        ))
                        .size(13.0)
                        .color(KUNING),
                    );
                    ui.add_space(4.0);
                }
                // Tab bar, semua tombol utama terlihat tanpa scroll.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let tabs = [
                        (Tab::Disk, self.t("Disk", "Disk")),
                        (Tab::Startup, self.t("Startup", "Startup")),
                        (Tab::Profile, self.t("Game / Work", "Game / Work")),
                        (Tab::Ctx, self.t("Context Menu", "Menu Klik Kanan")),
                        (Tab::Winget, "winget"),
                    ];
                    for (tab, label) in tabs {
                        let selected = self.tab == tab;
                        let fill = if selected {
                            AKSEN
                        } else if self.terang {
                            egui::Color32::from_rgb(235, 228, 214)
                        } else {
                            egui::Color32::from_rgb(48, 44, 38)
                        };
                        let text = if selected {
                            egui::RichText::new(label).color(egui::Color32::WHITE)
                        } else {
                            egui::RichText::new(label)
                        };
                        if ui
                            .add(
                                egui::Button::new(text)
                                    .fill(fill)
                                    .corner_radius(2.0)
                                    .min_size(egui::vec2(170.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.tab = tab;
                            self.confirm_clean = false;
                            self.confirm_profile = false;
                            self.confirm_winget = false;
                            self.confirm_schedule = false;
                            self.pending_confirm = None;
                        }
                    }
                });
                ui.add_space(8.0);
                match self.tab {
                    Tab::Disk => self.ui_disk(ui),
                    Tab::Startup => self.ui_startup(ui),
                    Tab::Profile => self.ui_profile(ui),
                    Tab::Ctx => self.ui_ctx(ui),
                    Tab::Winget => self.ui_winget(ui),
                }
            });
        if self.busy.is_some() {
            ctx.request_repaint();
        }
    }

    fn ui_disk(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.t(
                "Preview first: scan shows sizes, you pick categories, then clean. Cleaning is PERMANENT (files do not go to the Recycle Bin, and the Recycle Bin category empties it permanently). Only fixed cache and temp locations are touched, junction folders are never followed, locked files are skipped and reported.",
                "Preview dulu: pindai menampilkan ukuran, kamu pilih kategori, lalu bersihkan. Pembersihan PERMANEN (file tidak masuk Recycle Bin, dan kategori Recycle Bin mengosongkannya permanen). Hanya lokasi cache dan temp tetap yang disentuh, folder junction tidak pernah ditelusuri, file terkunci dilewati dan dilaporkan.",
            ))
            .size(13.0)
            .color(self.muted()),
        );
        ui.add_space(6.0);
        let selected_bytes: u64 = self
            .disk
            .iter()
            .filter(|c| c.selected)
            .map(|c| c.bytes)
            .sum();
        ui.horizontal(|ui| {
            if self.action_button(ui, self.t("Scan disk", "Pindai disk"), false, true) {
                self.scan_disk();
            }
            let label = if self.confirm_clean {
                format!(
                    "{} {}?",
                    self.t("Click again to clean", "Klik lagi untuk bersihkan"),
                    format_size(selected_bytes)
                )
            } else {
                format!(
                    "{} ({})",
                    self.t("Clean selected", "Bersihkan pilihan"),
                    format_size(selected_bytes)
                )
            };
            if self.action_button(ui, &label, true, selected_bytes > 0) {
                if self.confirm_clean {
                    self.confirm_clean = false;
                    self.clean_selected();
                } else {
                    self.confirm_clean = true;
                }
            }
            for (label, root) in map_roots() {
                if self.action_button(
                    ui,
                    &format!("{} {}", self.t("Map", "Peta"), label),
                    false,
                    true,
                ) {
                    self.scan_map(label, root);
                }
            }
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.disk_scanned {
                ui.label(
                    egui::RichText::new(self.t(
                        "Not scanned yet.",
                        "Belum dipindai.",
                    ))
                    .color(self.muted()),
                );
            }
            let mut toggled = false;
            for idx in 0..self.disk.len() {
                let cat = self.disk[idx].clone();
                let def = CATEGORIES.iter().find(|c| c.id == cat.id);
                let name = def
                    .map(|d| if self.english { d.en } else { d.idn })
                    .unwrap_or(&cat.id)
                    .to_string();
                let muted = self.muted();
                let english = self.english;
                let mut selected = cat.selected;
                self.card(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut selected, "").changed() {
                            toggled = true;
                        }
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&name).size(15.0).strong());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  ·  {} {}",
                                    format_size(cat.bytes),
                                    cat.files,
                                    if english { "file(s)" } else { "file" }
                                ))
                                .size(12.5)
                                .color(muted),
                            );
                            if !cat.note.is_empty() {
                                ui.label(
                                    egui::RichText::new(&cat.note).size(12.0).color(KUNING),
                                );
                            }
                        });
                    });
                });
                self.disk[idx].selected = selected;
            }
            if toggled {
                self.confirm_clean = false;
            }
            if !self.map_entries.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        self.t("DISK MAP", "PETA DISK"),
                        self.map_root_label
                    ))
                    .size(13.0)
                    .monospace()
                    .strong()
                    .color(self.muted()),
                );
                if !self.map_note.is_empty() {
                    ui.label(
                        egui::RichText::new(&self.map_note).size(12.5).color(KUNING),
                    );
                }
                let max = self.map_entries.iter().map(|e| e.bytes).max().unwrap_or(1);
                for entry in &self.map_entries {
                    let frac = entry.bytes as f32 / max.max(1) as f32;
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(320.0, 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    egui::RichText::new(&entry.name).size(13.5),
                                );
                            },
                        );
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(420.0, 14.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            rect,
                            2.0,
                            if self.terang {
                                egui::Color32::from_rgb(232, 224, 208)
                            } else {
                                egui::Color32::from_rgb(28, 25, 21)
                            },
                        );
                        let mut fill = rect;
                        fill.set_width(rect.width() * frac.clamp(0.0, 1.0));
                        ui.painter().rect_filled(fill, 2.0, AKSEN);
                        ui.label(
                            egui::RichText::new(format_size(entry.bytes))
                                .size(13.0)
                                .family(egui::FontFamily::Monospace),
                        );
                    });
                }
            }
        });
    }

    fn ui_startup(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.t(
                "Startup apps, logon tasks, and third-party auto services. Toggling uses the same StartupApproved switch as Task Manager (Run32 for 32-bit entries), is reversible, and is verified after every change. Critical, security, VPN/network, and audio services are never offered for disabling. Disabling a service or task asks for a second click. A service this app disabled stays listed so Enable can restore its original mode. Impact is an estimate.",
                "Aplikasi startup, tugas logon, dan service otomatis pihak ketiga. Toggle memakai saklar StartupApproved yang sama dengan Task Manager (Run32 untuk entri 32-bit), bisa dibalik, dan diverifikasi sesudah tiap perubahan. Service kritis, keamanan, VPN/jaringan, dan audio tidak pernah ditawarkan untuk dimatikan. Mematikan service atau tugas meminta klik kedua. Service yang dimatikan app ini tetap tampil supaya Enable bisa mengembalikan mode aslinya. Dampak adalah perkiraan.",
            ))
            .size(13.0)
            .color(self.muted()),
        );
        ui.add_space(6.0);
        if self.action_button(ui, self.t("Scan startup", "Pindai startup"), true, true) {
            self.scan_startup();
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.startup_scanned {
                ui.label(
                    egui::RichText::new(self.t("Not scanned yet.", "Belum dipindai."))
                        .color(self.muted()),
                );
            }
            let mut action: Option<StartupItem> = None;
            let mut arm: Option<String> = None;
            let pending = self.pending_confirm.clone();
            for item in &self.startup {
                let muted = self.muted();
                let english = self.english;
                let busy = self.busy.is_some();
                self.card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(820.0);
                            ui.label(
                                egui::RichText::new(&item.name).size(15.0).strong(),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  ·  {} {}  ·  {}{}  ·  {}",
                                    item.kind,
                                    if english { "impact" } else { "dampak" },
                                    item.impact,
                                    item.hive,
                                    if item.approved.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" {}", item.approved)
                                    },
                                    item.detail
                                ))
                                .size(12.0)
                                .color(muted),
                            );
                            if item.kind == "service" && !item.start_mode.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}: {}",
                                        if english { "Start mode" } else { "Mode start" },
                                        item.start_mode
                                    ))
                                    .size(12.0)
                                    .color(muted),
                                );
                            }
                        });
                        ui.label(
                            egui::RichText::new(if item.enabled {
                                if english { "On" } else { "Nyala" }
                            } else if english {
                                "Off"
                            } else {
                                "Mati"
                            })
                            .size(13.0)
                            .strong()
                            .color(if item.enabled { HIJAU } else { MERAH }),
                        );
                        let key = format!(
                            "startup:{}:{}:{}:{}",
                            item.kind, item.hive, item.approved, item.name
                        );
                        let armed = pending.as_deref() == Some(key.as_str());
                        if item.protected && item.enabled {
                            ui.label(
                                egui::RichText::new(if english {
                                    "Protected"
                                } else {
                                    "Dilindungi"
                                })
                                .size(13.0)
                                .strong()
                                .color(KUNING),
                            );
                        } else if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(if armed {
                                    if english {
                                        "Click again to disable"
                                    } else {
                                        "Klik lagi untuk matikan"
                                    }
                                } else if item.enabled {
                                    if english { "Disable" } else { "Matikan" }
                                } else if english {
                                    "Enable"
                                } else {
                                    "Hidupkan"
                                })
                                .corner_radius(2.0)
                                .min_size(egui::vec2(170.0, 38.0)),
                            )
                            .clicked()
                        {
                            if item.enabled && item.risky && !armed {
                                arm = Some(key);
                            } else {
                                action = Some(item.clone());
                            }
                        }
                    });
                });
            }
            if let Some(key) = arm {
                self.pending_confirm = Some(key);
            }
            if let Some(item) = action {
                self.pending_confirm = None;
                self.toggle_startup_item(item);
            }
        });
    }

    fn ui_profile(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.t(
                "Game profile temporarily stops the listed background services (never forcing dependent services) and switches to the High performance power plan. The state is saved before anything changes and every step is verified. Work profile starts exactly those services again and restores your previous power plan; if a restore step fails, the state is kept so you can retry. Nothing is disabled permanently.",
                "Profil Game menghentikan sementara service latar di daftar (tidak pernah memaksa service dependen) dan beralih ke power plan High performance. State disimpan sebelum apa pun berubah dan tiap langkah diverifikasi. Profil Work menghidupkan lagi service yang sama persis dan memulihkan power plan sebelumnya; kalau langkah restore gagal, state dipertahankan supaya bisa dicoba lagi. Tidak ada yang dimatikan permanen.",
            ))
            .size(13.0)
            .color(self.muted()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.action_button(ui, self.t("Check profile", "Cek profil"), false, true) {
                self.scan_profile();
            }
            if !self.profile.active {
                let label = if self.confirm_profile {
                    self.t("Click again: apply Game", "Klik lagi: terapkan Game")
                } else {
                    self.t("Apply Game profile", "Terapkan profil Game")
                };
                if self.action_button(ui, label, true, self.profile_scanned) {
                    if self.confirm_profile {
                        self.confirm_profile = false;
                        self.apply_profile(true);
                    } else {
                        self.confirm_profile = true;
                    }
                }
            } else {
                let label = if self.confirm_profile {
                    self.t("Click again: restore Work", "Klik lagi: pulihkan Work")
                } else {
                    self.t("Restore Work profile", "Pulihkan profil Work")
                };
                if self.action_button(ui, label, true, true) {
                    if self.confirm_profile {
                        self.confirm_profile = false;
                        self.apply_profile(false);
                    } else {
                        self.confirm_profile = true;
                    }
                }
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(if self.profile.active {
                self.t("Status: Game profile is ON", "Status: profil Game NYALA")
            } else {
                self.t("Status: Work profile (normal)", "Status: profil Work (normal)")
            })
            .size(15.0)
            .strong()
            .color(if self.profile.active { KUNING } else { HIJAU }),
        );
        if !self.profile.note.is_empty() {
            ui.label(
                egui::RichText::new(&self.profile.note).size(13.0).color(KUNING),
            );
        }
        ui.add_space(6.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.profile_scanned {
                ui.label(
                    egui::RichText::new(self.t(
                        "Check the profile to see service states.",
                        "Cek profil untuk melihat status service.",
                    ))
                    .color(self.muted()),
                );
            }
            for (name, label) in PROFILE_SERVICES {
                let running = self
                    .profile
                    .running
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, r)| r.clone());
                let muted = self.muted();
                let english = self.english;
                self.card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(820.0);
                            ui.label(egui::RichText::new(*label).size(15.0).strong());
                            ui.label(
                                egui::RichText::new(*name).size(12.0).color(muted),
                            );
                        });
                        ui.label(
                            egui::RichText::new(match running.as_deref() {
                                Some("Running") => {
                                    if english { "Running" } else { "Jalan" }
                                }
                                Some("Stopped") => {
                                    if english { "Stopped" } else { "Berhenti" }
                                }
                                Some("Missing") => {
                                    if english { "Not present" } else { "Tidak ada" }
                                }
                                Some(other) => other,
                                None => "-",
                            })
                            .size(13.0)
                            .strong()
                            .color(match running.as_deref() {
                                Some("Running") => HIJAU,
                                Some("Stopped") => MERAH,
                                _ => muted,
                            }),
                        );
                    });
                });
            }
        });
    }

    fn ui_ctx(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.t(
                "Right-click menu entries from apps. Disabling a handler uses the per-user Blocked list, disabling a verb uses LegacyDisable. Both reversible here and verified after every change. Core verbs like Open are never offered. Entries that look like security, network, or audio software ask for a second click before disabling.",
                "Item menu klik kanan dari aplikasi. Mematikan handler memakai daftar Blocked per pengguna, mematikan verb memakai LegacyDisable. Keduanya bisa dibalik di sini dan diverifikasi sesudah tiap perubahan. Verb inti seperti Open tidak pernah ditawarkan. Item yang terlihat seperti software keamanan, jaringan, atau audio meminta klik kedua sebelum dimatikan.",
            ))
            .size(13.0)
            .color(self.muted()),
        );
        ui.add_space(6.0);
        if self.action_button(
            ui,
            self.t("Scan context menu", "Pindai menu klik kanan"),
            true,
            true,
        ) {
            self.scan_ctx();
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.ctx_scanned {
                ui.label(
                    egui::RichText::new(self.t("Not scanned yet.", "Belum dipindai."))
                        .color(self.muted()),
                );
            }
            let mut action: Option<CtxItem> = None;
            let mut arm: Option<String> = None;
            let pending = self.pending_confirm.clone();
            for item in &self.ctx_items {
                let muted = self.muted();
                let english = self.english;
                let busy = self.busy.is_some();
                self.card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(820.0);
                            ui.label(
                                egui::RichText::new(&item.name).size(15.0).strong(),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  ·  {}",
                                    item.kind, item.scope
                                ))
                                .size(12.0)
                                .color(muted),
                            );
                        });
                        ui.label(
                            egui::RichText::new(if item.enabled {
                                if english { "On" } else { "Nyala" }
                            } else if english {
                                "Off"
                            } else {
                                "Mati"
                            })
                            .size(13.0)
                            .strong()
                            .color(if item.enabled { HIJAU } else { MERAH }),
                        );
                        let key = format!("ctx:{}:{}:{}", item.kind, item.scope, item.key);
                        let armed = pending.as_deref() == Some(key.as_str());
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(if armed {
                                    if english {
                                        "Click again to disable"
                                    } else {
                                        "Klik lagi untuk matikan"
                                    }
                                } else if item.enabled {
                                    if english { "Disable" } else { "Matikan" }
                                } else if english {
                                    "Enable"
                                } else {
                                    "Hidupkan"
                                })
                                .corner_radius(2.0)
                                .min_size(egui::vec2(170.0, 38.0)),
                            )
                            .clicked()
                        {
                            if item.enabled && item.risky && !armed {
                                arm = Some(key);
                            } else {
                                action = Some(item.clone());
                            }
                        }
                    });
                });
            }
            if let Some(key) = arm {
                self.pending_confirm = Some(key);
            }
            if let Some(item) = action {
                self.pending_confirm = None;
                self.toggle_ctx_item(item);
            }
        });
    }

    fn ui_winget(&mut self, ui: &mut egui::Ui) {
        // Status jadwal dicek walau belum Check upgrades, supaya
        // tombol Remove selalu terjangkau bila tugasnya ada.
        if !self.winget_task_checked && self.busy.is_none() {
            self.check_winget_task();
        }
        ui.label(
            egui::RichText::new(self.t(
                "App upgrades through winget, the official Windows package manager. Preview first: the list includes packages whose installed version is unknown, but Upgrade all and the weekly schedule skip unknown-version packages. The optional weekly schedule (Sunday 10:00) runs silent with RunLevel Highest (elevated) and can be removed here. Silent upgrades can close apps being updated.",
                "Upgrade aplikasi lewat winget, package manager resmi Windows. Preview dulu: daftar termasuk paket yang versi terpasangnya tidak diketahui, tetapi Upgrade semua dan jadwal mingguan melewati paket versi tidak diketahui. Jadwal mingguan opsional (Minggu 10:00) berjalan silent dengan RunLevel Highest (elevated) dan bisa dihapus di sini. Upgrade silent bisa menutup aplikasi yang sedang diperbarui.",
            ))
            .size(13.0)
            .color(self.muted()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.action_button(ui, self.t("Check upgrades", "Cek upgrade"), false, true) {
                self.scan_winget();
            }
            let label = if self.confirm_winget {
                self.t("Click again: upgrade all", "Klik lagi: upgrade semua")
            } else {
                self.t("Upgrade all now", "Upgrade semua sekarang")
            };
            if self.action_button(ui, label, true, !self.winget.is_empty()) {
                if self.confirm_winget {
                    self.confirm_winget = false;
                    self.winget_all();
                } else {
                    self.confirm_winget = true;
                }
            }
            if !self.winget_task_checked {
                ui.label(
                    egui::RichText::new(self.t(
                        "Checking weekly schedule...",
                        "Mengecek jadwal mingguan...",
                    ))
                    .color(self.muted()),
                );
            } else if self.winget_task_unknown {
                if self.action_button(
                    ui,
                    self.t("Retry schedule check", "Ulangi cek jadwal"),
                    false,
                    true,
                ) {
                    self.winget_task_checked = false;
                    self.winget_task_unknown = false;
                    self.check_winget_task();
                }
            } else if self.winget_task {
                if self.action_button(
                    ui,
                    self.t("Remove weekly schedule", "Hapus jadwal mingguan"),
                    false,
                    true,
                ) {
                    self.winget_schedule(false);
                }
            } else {
                let label = if self.confirm_schedule {
                    self.t(
                        "Click again: schedule (elevated)",
                        "Klik lagi: jadwalkan (elevated)",
                    )
                } else {
                    self.t("Schedule weekly upgrade", "Jadwalkan upgrade mingguan")
                };
                if self.action_button(ui, label, false, true) {
                    if self.confirm_schedule {
                        self.confirm_schedule = false;
                        self.winget_schedule(true);
                    } else {
                        self.confirm_schedule = true;
                    }
                }
            }
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(if !self.winget_task_checked {
                self.t(
                    "Weekly schedule: checking...",
                    "Jadwal mingguan: mengecek...",
                )
            } else if self.winget_task_unknown {
                self.t(
                    "Weekly schedule: unknown (check failed, see log)",
                    "Jadwal mingguan: tidak diketahui (cek gagal, lihat log)",
                )
            } else if self.winget_task {
                self.t(
                    "Weekly schedule: ON (Sunday 10:00, RunLevel Highest/elevated, silent)",
                    "Jadwal mingguan: NYALA (Minggu 10:00, RunLevel Highest/elevated, silent)",
                )
            } else {
                self.t("Weekly schedule: off", "Jadwal mingguan: mati")
            })
            .size(13.5)
            .strong()
            .color(if self.winget_task_unknown {
                MERAH
            } else if self.winget_task {
                KUNING
            } else {
                self.muted()
            }),
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(err) = &self.winget_error {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        self.t("Check failed", "Cek gagal"),
                        err
                    ))
                    .color(MERAH),
                );
            } else if !self.winget_scanned {
                ui.label(
                    egui::RichText::new(self.t("Not checked yet.", "Belum dicek."))
                        .color(self.muted()),
                );
            } else if self.winget.is_empty() {
                ui.label(
                    egui::RichText::new(self.t(
                        "Everything is up to date (winget check succeeded, no upgrades found).",
                        "Semua sudah terbaru (cek winget berhasil, tidak ada upgrade).",
                    ))
                    .color(HIJAU),
                );
            }
            for item in &self.winget {
                let muted = self.muted();
                let english = self.english;
                self.card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(820.0);
                            ui.label(
                                egui::RichText::new(&item.name).size(15.0).strong(),
                            );
                            ui.label(
                                egui::RichText::new(&item.id).size(12.0).color(muted),
                            );
                            if item.version.eq_ignore_ascii_case("unknown") {
                                ui.label(
                                    egui::RichText::new(if english {
                                        "Installed version unknown: shown in preview, skipped by Upgrade all"
                                    } else {
                                        "Versi terpasang tidak diketahui: tampil di preview, dilewati Upgrade semua"
                                    })
                                    .size(12.0)
                                    .color(KUNING),
                                );
                            }
                        });
                        ui.label(
                            egui::RichText::new(format!(
                                "{} -> {}",
                                item.version, item.available
                            ))
                            .size(13.5)
                            .family(egui::FontFamily::Monospace),
                        );
                    });
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_size_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn disk_cleaner_allowlist_only() {
        for def in CATEGORIES {
            assert!(is_allowlisted(def.id));
        }
        assert!(!is_allowlisted("downloads"));
        assert!(!is_allowlisted("documents"));
        assert!(!is_allowlisted("c:\\windows\\system32"));
        let refused = clean_category("downloads");
        assert_eq!((refused.freed, refused.removed), (0, 0));
        assert!(refused.note.contains("not an allowlisted"));
        // Tidak ada kategori yang menunjuk folder pengguna.
        for def in CATEGORIES {
            for p in category_paths(def.id) {
                let s = p.to_string_lossy().to_lowercase();
                assert!(!s.contains("downloads"), "{}", s);
                assert!(!s.contains("documents"), "{}", s);
                assert!(!s.contains("desktop"), "{}", s);
            }
        }
    }

    #[test]
    fn parse_startup_json_object_and_array() {
        let none = std::collections::HashSet::new();
        let one = r#"{"Kind":"run","Name":"Spotify","Detail":"C:\\Spotify.exe","Hive":"HKCU","Approved":"Run","Enabled":true}"#;
        let items = parse_startup(one, &none);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].impact, "High");
        assert_eq!(items[0].approved, "Run");
        let many = r#"[{"Kind":"task","Name":"Updater","Detail":"\\","Hive":"\\","Enabled":false},{"Kind":"service","Name":"Vendor","Detail":"svc | Running | C:\\Vendor\\svc.exe","Hive":"svc","Enabled":true,"StartMode":"Auto"}]"#;
        let items = parse_startup(many, &none);
        assert_eq!(items.len(), 2);
        assert!(!items[0].enabled);
        assert_eq!(items[1].impact, "Medium");
        assert!(items[1].enabled);
        assert!(items[1].risky);
        assert!(parse_startup("bukan json", &none).is_empty());
    }

    #[test]
    fn profile_services_are_safe() {
        let banned = [
            "WinDefend", "SecurityHealthService", "Dhcp", "Dnscache", "Audiosrv",
            "AudioEndpointBuilder", "RpcSs", "EventLog", "LSM", "ProfSvc",
            "wuauserv", "BITS", "CryptSvc", "TrustedInstaller", "sppsvc",
        ];
        for (name, _) in PROFILE_SERVICES {
            assert!(!banned.contains(name), "{}", name);
        }
    }

    #[test]
    fn parse_power_scheme_guid() {
        let text = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        assert_eq!(
            parse_power_scheme(text),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_eq!(parse_power_scheme("tidak ada"), "");
    }

    #[test]
    fn parse_ctx_filters_protected_and_unknown_scope() {
        let text = r#"[
            {"Kind":"handler","Name":"Archiver","Scope":"*","Key":"{AAA}","Enabled":true},
            {"Kind":"verb","Name":"Open","Scope":"*","Key":"open","Enabled":true},
            {"Kind":"verb","Name":"Edit","Scope":"*","Key":"edit","Enabled":false},
            {"Kind":"verb","Name":"X","Scope":"HKEY_LOCAL_MACHINE","Key":"x","Enabled":true}
        ]"#;
        let items = parse_ctx(text);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Archiver");
        assert!(!items[1].enabled);
    }

    #[test]
    fn parse_winget_table() {
        let text = "Name                 Id                    Version    Available  Source\n\
                    -------------------------------------------------------------------\n\
                    Mozilla Firefox      Mozilla.Firefox       120.0      121.0      winget\n\
                    Git                  Git.Git               2.43.0     2.44.0     winget\n\
                    2 upgrades available.\n";
        let items = parse_winget_upgrade(text);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Mozilla Firefox");
        assert_eq!(items[0].id, "Mozilla.Firefox");
        assert_eq!(items[0].version, "120.0");
        assert_eq!(items[0].available, "121.0");
        assert_eq!(items[1].available, "2.44.0");
        assert!(parse_winget_upgrade("No installed package found").is_empty());
    }

    #[test]
    fn disk_map_sorts_and_caps() {
        let dir = std::env::temp_dir().join("aether-cleanup-map-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("small")).unwrap();
        std::fs::create_dir_all(dir.join("big")).unwrap();
        std::fs::write(dir.join("small").join("a.bin"), vec![0u8; 100]).unwrap();
        std::fs::write(dir.join("big").join("b.bin"), vec![0u8; 5000]).unwrap();
        let (entries, note) = disk_map(&dir);
        assert_eq!(entries[0].name, "big");
        assert_eq!(entries[0].bytes, 5000);
        assert!(note.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn validate_category_path_rejects_dangerous_env() {
        let home = Path::new(r"C:\Users\Imanuel");
        // TEMP menunjuk root / folder pengguna / relatif: tolak.
        assert!(validate_category_path("user-temp", Path::new(r"C:\"), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new(r"C:\Users\Imanuel"), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new(r"C:\Users"), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new("Temp"), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new(""), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new(r"\\server\share\Temp"), Some(home)).is_err());
        assert!(validate_category_path("user-temp", Path::new(r"C:\Users\Imanuel\..\Temp"), Some(home)).is_err());
        // TEMP sah di dalam profil dan di drive lain.
        assert!(validate_category_path(
            "user-temp",
            Path::new(r"C:\Users\Imanuel\AppData\Local\Temp"),
            Some(home)
        )
        .is_ok());
        assert!(validate_category_path("user-temp", Path::new(r"D:\Scratch\Temp"), Some(home)).is_ok());
        // SystemRoot palsu menunjuk folder pengguna: tolak.
        assert!(validate_category_path(
            "windows-temp",
            Path::new(r"C:\Users\Imanuel\Temp"),
            Some(home)
        )
        .is_err());
        assert!(validate_category_path(
            "windows-temp",
            Path::new(r"C:\Windows\Temp"),
            Some(home)
        )
        .is_ok());
        assert!(validate_category_path(
            "update-cache",
            Path::new(r"C:\Windows\SoftwareDistribution\Download"),
            Some(home)
        )
        .is_ok());
        assert!(validate_category_path(
            "update-cache",
            Path::new(r"C:\Users\Imanuel\Download"),
            Some(home)
        )
        .is_err());
        assert!(validate_category_path(
            "thumbcache",
            Path::new(r"C:\Users\Imanuel\AppData\Local\Microsoft\Windows\Explorer"),
            Some(home)
        )
        .is_ok());
        assert!(validate_category_path(
            "shader-cache",
            Path::new(r"C:\Users\Imanuel\AppData\Local\D3DSCache"),
            Some(home)
        )
        .is_ok());
        assert!(validate_category_path(
            "crash-dumps",
            Path::new(r"C:\Windows\Minidump"),
            Some(home)
        )
        .is_ok());
    }

    #[test]
    fn run32_mapping_and_same_name_both_keys() {
        assert_eq!(approved_sub_for_run_key(false), "Run");
        assert_eq!(approved_sub_for_run_key(true), "Run32");
        let none = std::collections::HashSet::new();
        let text = r#"[
            {"Kind":"run","Name":"Same","Detail":"C:\\a.exe","Hive":"HKLM","Approved":"Run","Enabled":true},
            {"Kind":"run","Name":"Same","Detail":"C:\\b.exe","Hive":"HKLM","Approved":"Run32","Enabled":false}
        ]"#;
        let items = parse_startup(text, &none);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].approved, "Run");
        assert!(items[0].enabled);
        assert_eq!(items[1].approved, "Run32");
        assert!(!items[1].enabled);
    }

    #[test]
    fn service_denylist_and_backup_visibility() {
        // Kritis, Windows folder, antivirus, VPN, audio: dilindungi.
        assert!(service_block_reason("WinDefend", "Windows Defender", "").is_some());
        assert!(service_block_reason("Audiosrv", "Windows Audio", "").is_some());
        assert!(service_block_reason(
            "VendorSvc",
            "Vendor",
            r"C:\Windows\SystemApps\Vendor\svc.exe"
        )
        .is_some());
        assert!(service_block_reason(
            "AvastSvc",
            "Avast Antivirus",
            r"C:\Program Files\Avast\svc.exe"
        )
        .is_some());
        assert!(service_block_reason(
            "NordVPNService",
            "NordVPN",
            r"C:\Program Files\NordVPN\svc.exe"
        )
        .is_some());
        assert!(service_block_reason(
            "RtkAudioUniversalService",
            "Realtek Audio Universal Service",
            r"C:\Program Files\Realtek\svc.exe"
        )
        .is_some());
        // Vendor biasa boleh.
        assert!(service_block_reason(
            "SteamClientService",
            "Steam Client Service",
            r"C:\Program Files\Steam\svc.exe"
        )
        .is_none());

        // Service terlindungi tidak tampil, kecuali yang dimatikan
        // app ini (ada di backup) supaya bisa dihidupkan balik.
        let text = r#"[
            {"Kind":"service","Name":"Avast Antivirus","Detail":"AvastSvc | Running | C:\\Avast\\svc.exe","Hive":"AvastSvc","Enabled":true,"StartMode":"Auto"},
            {"Kind":"service","Name":"Vendor","Detail":"VendorSvc | Stopped | C:\\Vendor\\svc.exe","Hive":"VendorSvc","Enabled":false,"StartMode":"Manual"}
        ]"#;
        let none = std::collections::HashSet::new();
        let items = parse_startup(text, &none);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].hive, "VendorSvc");
        assert!(!items[0].enabled);
        let backup: std::collections::HashSet<String> =
            ["AvastSvc".to_string()].into_iter().collect();
        let items = parse_startup(text, &backup);
        assert_eq!(items.len(), 2);
        assert!(items[0].protected);
    }

    #[test]
    fn service_status_parse_is_exact() {
        assert_eq!(parse_service_status("Running"), "Running");
        assert_eq!(parse_service_status(" Stopped "), "Stopped");
        assert_eq!(parse_service_status("StartPending"), "StartPending");
        assert_eq!(parse_service_status("StopPending"), "StopPending");
        assert_eq!(parse_service_status(""), "Unknown");
        assert_eq!(parse_service_status("running"), "Unknown");
    }

    #[test]
    fn profile_state_roundtrip_and_legacy() {
        let state = ProfileState {
            active: true,
            phase: "applying".to_string(),
            stopped: vec!["SysMain".to_string(), "WSearch".to_string()],
            scheme: "381b4222-f694-41f0-9685-ff5bb260df2e".to_string(),
            scheme_switched: false,
            running: Vec::new(),
            note: String::new(),
        };
        let parsed = parse_profile_state(&profile_state_to_json(&state).to_string()).unwrap();
        assert!(parsed.active);
        assert_eq!(parsed.phase, "applying");
        assert_eq!(parsed.stopped, state.stopped);
        assert_eq!(parsed.scheme, state.scheme);
        assert!(!parsed.scheme_switched);
        // State lama 0.4.0 tanpa phase/scheme_switched.
        let legacy = parse_profile_state(
            r#"{"active":true,"stopped":["SysMain"],"scheme":"381b4222-f694-41f0-9685-ff5bb260df2e"}"#,
        )
        .unwrap();
        assert!(legacy.active);
        assert_eq!(legacy.phase, "active");
        assert!(legacy.scheme_switched);
        assert!(parse_profile_state("bukan json").is_none());
        // Sisa restore untuk retry.
        assert_eq!(
            remaining_after_restore(
                &["A".to_string(), "B".to_string(), "C".to_string()],
                &["A".to_string(), "C".to_string()]
            ),
            vec!["B".to_string()]
        );
    }

    #[test]
    fn winget_exit_and_decision() {
        let (out, code) = split_winget_exit("baris\nEXITCODE=-1978335212\n");
        assert_eq!(out, "baris");
        assert_eq!(code, Some(-1978335212));
        // Cek gagal tidak boleh tampil up to date.
        assert!(winget_scan_decision(0, Some(1), "Failed to open source").is_err());
        assert!(winget_scan_decision(0, None, "").is_err());
        assert!(winget_scan_decision(0, Some(0), "").is_ok());
        assert!(winget_scan_decision(
            0,
            Some(-1978335212),
            "No installed package found matching input criteria."
        )
        .is_ok());
        assert!(winget_scan_decision(3, Some(0), "tabel").is_ok());
        assert!(winget_scan_decision(3, Some(1), "tabel").is_err());
        assert_eq!(
            count_winget_success("Successfully installed\nSuccessfully installed\ngagal"),
            2
        );
        // Upgrade nyata tidak membawa --include-unknown.
        assert!(!WINGET_UPGRADE_ARGS.contains("include-unknown"));
    }

    #[test]
    fn ctx_scripts_are_literal_path_only() {
        // Scope '*' harfiah: scan dan toggle tidak boleh memakai
        // -Path yang mengembang wildcard ke semua subkunci HKCR.
        assert!(CTX_SCRIPT.contains("Get-ChildItem -LiteralPath $hp"));
        assert!(CTX_SCRIPT.contains("Get-ChildItem -LiteralPath $vp"));
        assert!(!CTX_SCRIPT.contains("-Path $"), "{}", CTX_SCRIPT);
        for enable in [true, false] {
            let verb = ctx_verb_script("*", "edit[demo]?", enable);
            assert!(verb.contains(r"Registry::HKEY_CLASSES_ROOT\*\shell\edit[demo]?"), "{}", verb);
            assert!(verb.contains("-LiteralPath $p"), "{}", verb);
            assert!(!verb.contains(" -Path $p"), "{}", verb);
            let handler = ctx_handler_script("{AAA-BBB}", "Archiver", enable);
            assert!(handler.contains("-LiteralPath $p"), "{}", handler);
            assert!(!handler.contains("Get-ItemProperty -Path"), "{}", handler);
            assert!(!handler.contains("Remove-ItemProperty -Path"), "{}", handler);
            assert!(!handler.contains("New-ItemProperty -Path"), "{}", handler);
        }
        // Startup script juga literal untuk path registry/folder.
        let startup = startup_script(&["VendorSvc".to_string()]);
        assert!(startup.contains("Get-ItemProperty -LiteralPath $p"));
        assert!(startup.contains("Get-ChildItem -LiteralPath $folder"));
        assert!(!startup.contains("Get-ChildItem -Path"), "{}", startup);
    }

    #[test]
    fn stop_timeout_recorded_states() {
        assert!(stop_status_recorded("Stopped"));
        assert!(stop_status_recorded("StopPending"));
        assert!(!stop_status_recorded("Running"));
        assert!(!stop_status_recorded("StartPending"));
        assert!(!stop_status_recorded("Missing"));
        assert!(!stop_status_recorded("Unknown"));
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join("aether-cleanup-atomic-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        write_file_atomic(&path, "{\"a\":1}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\":1}");
        write_file_atomic(&path, "{\"a\":2}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\":2}");
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{:?}", leftovers);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn delete_contents_never_crosses_symlink() {
        let base = std::env::temp_dir().join("aether-cleanup-symlink-test");
        let _ = std::fs::remove_dir_all(&base);
        let outside = base.join("outside");
        let inside = base.join("inside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::write(outside.join("keep.bin"), vec![0u8; 100]).unwrap();
        std::fs::write(inside.join("junk.bin"), vec![0u8; 50]).unwrap();
        std::os::unix::fs::symlink(&outside, inside.join("link")).unwrap();
        let (freed, removed, skipped) = delete_contents(&inside);
        assert_eq!(freed, 50);
        assert_eq!(removed, 1);
        assert_eq!(skipped, 1);
        assert!(outside.join("keep.bin").exists());
        // dir_size juga tidak menelusuri symlink.
        let mut cap = 1000u64;
        let (bytes, files, reparse) = dir_size(&inside, &mut cap);
        assert_eq!((bytes, files, reparse), (0, 0, 1));
        let _ = std::fs::remove_dir_all(&base);
    }
}

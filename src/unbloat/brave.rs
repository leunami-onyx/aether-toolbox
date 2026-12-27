//! Download dan install Brave dari URL resmi vendor.
//!
//! URL terverifikasi dari VM build pada 11 Des 2026: permintaan HEAD ke
//! https://laptop-updates.brave.com/latest/winx64 mengalihkan ke
//! https://laptop-updates.brave.com/latest/winx64 dengan
//! status 200 dan Content-Type application/x-msdownload.

use std::io::{Read, Write};
use std::path::PathBuf;

pub const BRAVE_URL: &str = "https://laptop-updates.brave.com/latest/winx64";
pub const BRAVE_INSTALLER_NAME: &str = "BraveBrowserSetup.exe";
#[allow(dead_code)]
pub const BRAVE_SILENT_ARGS: [&str; 2] = ["/silent", "/install"];

#[derive(Clone, Debug)]
pub enum BraveEvent {
    Progress { downloaded: u64, total: Option<u64> },
    Status(String),
    Done(String),
    Failed(String),
}

pub fn is_mz_header(bytes: &[u8]) -> bool {
    bytes.len() >= 2 && bytes[0] == b'M' && bytes[1] == b'Z'
}

pub fn progress_percent(downloaded: u64, total: Option<u64>) -> Option<f32> {
    match total {
        Some(t) if t > 0 => Some((downloaded as f32 / t as f32 * 100.0).min(100.0)),
        _ => None,
    }
}

pub fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

fn installer_path() -> PathBuf {
    std::env::temp_dir().join(BRAVE_INSTALLER_NAME)
}

/// Unduh installer Brave ke folder temp, verifikasi header MZ, lalu
/// jalankan secara senyap di Windows. Di Linux hanya unduh dan
/// verifikasi, installer tidak dijalankan.
#[allow(unused_mut)]
pub fn download_and_install<F: FnMut(BraveEvent)>(mut report: F) {
    // Di Windows, bila download langsung gagal, coba cara cadangan
    // bawaan Windows. Di luar Windows tidak ada fallback.
    #[cfg(windows)]
    {
        let mut gagal: Option<String> = None;
        download_langsung(|event| match &event {
            BraveEvent::Failed(pesan) => gagal = Some(pesan.clone()),
            _ => report(event),
        });
        if let Some(pesan) = gagal {
            report(BraveEvent::Status(format!(
                "Download langsung gagal, mencoba cara cadangan Windows. Detail awal: {}",
                pesan
            )));
            download_via_powershell(&mut report);
        }
    }
    #[cfg(not(windows))]
    {
        download_langsung(report);
    }
}

#[cfg(windows)]
fn download_via_powershell<F: FnMut(BraveEvent)>(report: &mut F) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let path = installer_path();
    let script = format!(
        "Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing",
        BRAVE_URL,
        path.display()
    );
    let hasil = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match hasil {
        Ok(out) if out.status.success() => {
            let ukuran = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let mut head = [0u8; 2];
            let mz_ok = std::fs::File::open(&path)
                .and_then(|mut f| f.read_exact(&mut head))
                .map(|_| is_mz_header(&head))
                .unwrap_or(false);
            if ukuran == 0 || !mz_ok {
                report(BraveEvent::Failed(
                    "File hasil download cadangan bukan installer yang valid. Coba lagi."
                        .to_string(),
                ));
                return;
            }
            report(BraveEvent::Progress {
                downloaded: ukuran,
                total: Some(ukuran),
            });
            pasang_brave(&path, report);
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            report(BraveEvent::Failed(format!(
                "Download Brave gagal juga lewat cara cadangan. Periksa koneksi internet kamu, lalu coba lagi. Detail: {}",
                err.trim()
            )));
        }
        Err(e) => {
            report(BraveEvent::Failed(format!(
                "Gagal menjalankan cara cadangan download. Detail: {}",
                e
            )));
        }
    }
}

fn download_langsung<F: FnMut(BraveEvent)>(mut report: F) {
    report(BraveEvent::Status(
        "Menghubungi server resmi Brave...".to_string(),
    ));
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(true)
        .timeout_connect(std::time::Duration::from_secs(30))
        .build();
    let response = match agent.get(BRAVE_URL).set("User-Agent", "Unbloat/0.1").call() {
        Ok(r) => r,
        Err(e) => {
            report(BraveEvent::Failed(format!(
                "Gagal menghubungi server Brave. Periksa koneksi internet kamu, lalu coba lagi. Detail: {}",
                e
            )));
            return;
        }
    };
    let total: Option<u64> = response
        .header("Content-Length")
        .and_then(|v| v.parse().ok());
    let path = installer_path();
    let mut file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => {
            report(BraveEvent::Failed(format!(
                "Gagal membuat file installer di folder temp. Detail: {}",
                e
            )));
            return;
        }
    };
    let mut reader = response.into_reader();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = file.write_all(&buffer[..n]) {
                    report(BraveEvent::Failed(format!(
                        "Gagal menulis file installer. Detail: {}",
                        e
                    )));
                    return;
                }
                downloaded += n as u64;
                report(BraveEvent::Progress { downloaded, total });
            }
            Err(e) => {
                report(BraveEvent::Failed(format!(
                    "Download terputus di tengah jalan. Periksa koneksi internet kamu, lalu coba lagi. Detail: {}",
                    e
                )));
                return;
            }
        }
    }
    drop(file);

    if downloaded == 0 {
        report(BraveEvent::Failed(
            "File installer kosong. Coba lagi.".to_string(),
        ));
        return;
    }
    let mut head = [0u8; 2];
    let mz_ok = std::fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map(|_| is_mz_header(&head))
        .unwrap_or(false);
    if !mz_ok {
        report(BraveEvent::Failed(
            "File yang terdownload bukan installer Windows yang valid. Coba lagi.".to_string(),
        ));
        return;
    }
    report(BraveEvent::Status(format!(
        "Download selesai, {} terverifikasi sebagai installer Windows.",
        format_mb(downloaded)
    )));

    pasang_brave(&path, &mut report);
}

fn pasang_brave<F: FnMut(BraveEvent)>(path: &std::path::Path, report: &mut F) {
    #[cfg(windows)]
    {
        report(BraveEvent::Status(
            "Memasang Brave secara senyap, tunggu sebentar...".to_string(),
        ));
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        match std::process::Command::new(path)
            .args(BRAVE_SILENT_ARGS)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
        {
            Ok(status) if status.success() => {
                report(BraveEvent::Done(
                    "Brave berhasil dipasang. Kamu bisa membuka Brave dari menu Start.".to_string(),
                ));
            }
            Ok(status) => {
                report(BraveEvent::Failed(format!(
                    "Installer Brave selesai dengan kode keluar {}. Coba jalankan lagi, atau pasang manual dari file di folder temp.",
                    status.code().unwrap_or(-1)
                )));
            }
            Err(e) => {
                report(BraveEvent::Failed(format!(
                    "Gagal menjalankan installer Brave. Detail: {}",
                    e
                )));
            }
        }
    }
    #[cfg(not(windows))]
    {
        report(BraveEvent::Done(format!(
            "Mode uji di Linux: installer terdownload dan terverifikasi di {}, tidak dijalankan karena ini bukan Windows.",
            path.display()
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_resmi_brave() {
        assert!(BRAVE_URL.starts_with("https://"));
        assert!(BRAVE_URL.contains("brave.com"));
        assert_eq!(BRAVE_INSTALLER_NAME, "BraveBrowserSetup.exe");
        assert_eq!(BRAVE_SILENT_ARGS, ["/silent", "/install"]);
    }

    #[test]
    fn header_mz() {
        assert!(is_mz_header(b"MZ\x90\x00"));
        assert!(!is_mz_header(b"PK\x03\x04"));
        assert!(!is_mz_header(b"M"));
        assert!(!is_mz_header(b""));
    }

    #[test]
    fn persen_progress() {
        assert_eq!(progress_percent(50, Some(100)), Some(50.0));
        assert_eq!(progress_percent(200, Some(100)), Some(100.0));
        assert_eq!(progress_percent(50, None), None);
        assert_eq!(progress_percent(50, Some(0)), None);
    }

    #[test]
    fn format_mb_benar() {
        assert_eq!(format_mb(1_278_304), "1.3 MB");
        assert_eq!(format_mb(0), "0.0 MB");
    }
}

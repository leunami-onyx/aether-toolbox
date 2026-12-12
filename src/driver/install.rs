//! Unduh CAB resmi, ekstrak, buat restore point, lalu pasang
//! manual dengan pnputil. Tidak menyentuh kebijakan Windows
//! Update sama sekali, jadi blokir driver Unbloat tetap utuh.

use crate::driver::catalog::{self, Candidate};
use crate::driver::model::Device;
use std::path::{Path, PathBuf};

pub enum InstallEvent {
    Log(String),
    Progress(f32, String),
    Done(Result<String, String>),
}

fn work_dir() -> PathBuf {
    let base = std::env::var_os("TEMP")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("aether-toolbox")
}

/// Jalankan seluruh alur pemasangan di thread pekerja.
/// Sukses hanya dilaporkan bila pnputil benar-benar sukses.
pub fn run_install(
    device: Device,
    candidate: Candidate,
    make_restore_point: bool,
    send: &dyn Fn(InstallEvent),
) {
    let log = |s: String| send(InstallEvent::Log(s));
    let result = run_install_inner(&device, &candidate, make_restore_point, send, &log);
    send(InstallEvent::Done(result));
}

#[allow(unreachable_code)]
fn run_install_inner(
    device: &Device,
    candidate: &Candidate,
    make_restore_point: bool,
    send: &dyn Fn(InstallEvent),
    log: &dyn Fn(String),
) -> Result<String, String> {
    // Catat driver sebelumnya untuk jalan pulang manual.
    log(format!(
        "Device: {} [{}]",
        device.name, device.instance_id
    ));
    log(format!(
        "Previous driver: version '{}' date '{}' provider '{}' inf '{}'",
        device.driver_version, device.driver_date, device.driver_provider, device.inf_name
    ));
    log(format!(
        "Chosen candidate: {} version {} date {} size {} bytes update {}",
        candidate.title, candidate.version, candidate.date, candidate.size_bytes,
        candidate.update_id
    ));

    let dir = work_dir().join(&candidate.update_id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create work folder: {}", e))?;

    send(InstallEvent::Progress(0.02, "links".to_string()));
    let files = catalog::download_links(&candidate.update_id)?;
    log(format!("Catalog gave {} download file(s)", files.len()));

    let mut cab_paths: Vec<PathBuf> = Vec::new();
    for (i, file) in files.iter().enumerate() {
        let name = file
            .url
            .rsplit('/')
            .next()
            .unwrap_or("driver.cab")
            .to_string();
        let dest = dir.join(&name);
        log(format!("Downloading {} from {}", name, file.url));
        if !file.sha256_base64.is_empty() {
            log(format!("Catalog sha256 (base64): {}", file.sha256_base64));
        }
        let base = 0.05 + 0.55 * (i as f32 / files.len().max(1) as f32);
        let span = 0.55 / files.len().max(1) as f32;
        let bytes = catalog::download_file(&file.url, &dest, candidate.size_bytes, &mut |p| {
            send(InstallEvent::Progress(base + span * p, "download".to_string()));
        })?;
        log(format!("Downloaded {} bytes to {}", bytes, dest.display()));
        cab_paths.push(dest);
    }

    #[cfg(not(windows))]
    {
        let _ = make_restore_point;
        return Err(
            "Demo mode: download worked, extract and install only run on Windows".to_string(),
        );
    }

    // Ekstrak CAB dengan expand.exe bawaan Windows.
    send(InstallEvent::Progress(0.65, "extract".to_string()));
    let extract_dir = dir.join("extracted");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Cannot create extract folder: {}", e))?;
    for cab in &cab_paths {
        let out = run_command(
            "expand.exe",
            &[
                "-F:*".to_string(),
                cab.display().to_string(),
                extract_dir.display().to_string(),
            ],
        )?;
        log(format!("expand {} exit {:?}: {}", cab.display(), out.0, out.1.trim()));
        if out.0 != Some(0) {
            return Err(format!("expand.exe failed with exit {:?}", out.0));
        }
    }
    let infs = find_infs(&extract_dir);
    if infs.is_empty() {
        return Err("No .inf file inside the downloaded package".to_string());
    }
    log(format!("Found {} .inf file(s)", infs.len()));
    for inf in &infs {
        log(format!("  {}", inf.display()));
    }

    #[cfg(windows)]
    let hasil_akhir = {
        if make_restore_point {
            send(InstallEvent::Progress(0.75, "restore".to_string()));
            log("Creating restore point".to_string());
            match create_restore_point() {
                Ok(msg) => log(format!("Restore point: {}", msg)),
                Err(e) => {
                    return Err(format!(
                        "Restore point failed, install stopped: {}. Uncheck the restore point option only if you accept the risk.",
                        e
                    ));
                }
            }
        } else {
            log("Restore point skipped by user choice".to_string());
        }

        send(InstallEvent::Progress(0.85, "install".to_string()));
        let mut last_ok = String::new();
        for inf in &infs {
            log(format!("pnputil /add-driver {} /install", inf.display()));
            let (code, text) = run_command(
                "pnputil.exe",
                &[
                    "/add-driver".to_string(),
                    inf.display().to_string(),
                    "/install".to_string(),
                ],
            )?;
            log(format!("pnputil exit {:?}:\n{}", code, text.trim()));
            // pnputil: 0 sukses, 3010 sukses tapi perlu restart,
            // 259 tidak ada driver yang cocok untuk device hadir.
            match code {
                Some(0) => last_ok = "installed".to_string(),
                Some(3010) => last_ok = "installed, restart needed".to_string(),
                Some(259) => {
                    log("pnputil: package added, no matching device was updated".to_string());
                    if last_ok.is_empty() {
                        last_ok = "package added, no device updated".to_string();
                    }
                }
                _ => {
                    return Err(format!(
                        "pnputil failed with exit {:?}. See log for its output.",
                        code
                    ));
                }
            }
        }
        send(InstallEvent::Progress(1.0, "done".to_string()));
        Ok(last_ok)
    };
    #[cfg(not(windows))]
    let hasil_akhir: Result<String, String> =
        Err("Demo mode: install only runs on Windows".to_string());
    hasil_akhir
}

fn find_infs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&current) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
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
    out.sort();
    out
}

fn run_command(program: &str, args: &[String]) -> Result<(Option<i32>, String), String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Cannot start {}: {}", program, e))?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.code(), text))
}

#[cfg(windows)]
fn create_restore_point() -> Result<String, String> {
    let script = "Checkpoint-Computer -Description 'Aether Driver before driver install' -RestorePointType 'MODIFY_SETTINGS'";
    let (code, text) = run_command(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-Command".to_string(),
            script.to_string(),
        ],
    )?;
    if code == Some(0) {
        Ok("created".to_string())
    } else {
        Err(format!("exit {:?}: {}", code, text.trim()))
    }
}

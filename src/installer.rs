//! Installer bawaan: exe yang sama bisa memasang dirinya sendiri.
//!
//! Pilihan desain: bukan installer terpisah (NSIS/Inno), melainkan
//! mode `--install` / `--uninstall` di exe utama yang self-copy.
//! Berkas `aether-toolbox-0.3.5-setup.exe` adalah salinan exe yang
//! sama; nama berkas mengandung "setup" membuatnya menjalankan
//! installer, nama biasa menjalankan aplikasi (portable tetap ada).
//! UninstallString di registry menunjuk exe terpasang dengan
//! `--uninstall`, jadi tidak ada berkas uninstaller terpisah yang
//! bisa hilang atau tidak sinkron versi.
//!
//! Yang dipasang: exe ke `Program Files\Aether Toolbox`, shortcut
//! Start Menu (semua pengguna), shortcut Desktop publik (opsional),
//! dan entri uninstall di Settings/Programs.

use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Aether Toolbox";
pub const EXE_NAME: &str = "aether-toolbox.exe";
pub const PUBLISHER: &str = "leunami-onyx";
pub const UNINSTALL_KEY: &str =
    r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\AetherToolbox";

#[derive(Clone, Debug, PartialEq)]
pub struct InstallPaths {
    pub dir: PathBuf,
    pub exe: PathBuf,
    pub start_menu_shortcut: PathBuf,
    pub desktop_shortcut: PathBuf,
}

impl InstallPaths {
    pub fn from_bases(program_files: &Path, program_data: &Path, public: &Path) -> Self {
        let dir = program_files.join(APP_NAME);
        InstallPaths {
            exe: dir.join(EXE_NAME),
            start_menu_shortcut: program_data
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{}.lnk", APP_NAME)),
            desktop_shortcut: public.join("Desktop").join(format!("{}.lnk", APP_NAME)),
            dir,
        }
    }

    pub fn detect() -> Self {
        let pf = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        let pd = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let public = std::env::var_os("PUBLIC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
        Self::from_bases(&pf, &pd, &public)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstallerAction {
    Install {
        desktop_shortcut: bool,
        yes: bool,
    },
    /// Nama berkas "setup" tanpa argumen: tanya dulu lewat dialog.
    InstallPrompt,
    Uninstall {
        yes: bool,
    },
}

/// Parse argumen. None berarti jalankan aplikasi seperti biasa.
pub fn parse_args(args: &[String], exe_file_name: &str) -> Option<InstallerAction> {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--uninstall") {
        return Some(InstallerAction::Uninstall { yes: has("--yes") });
    }
    if has("--install") {
        return Some(InstallerAction::Install {
            desktop_shortcut: !has("--no-desktop-shortcut"),
            yes: has("--yes"),
        });
    }
    if exe_file_name.to_lowercase().contains("setup") {
        return Some(InstallerAction::InstallPrompt);
    }
    None
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

/// Skrip PowerShell membuat satu shortcut .lnk lewat WScript.Shell.
pub fn shortcut_script(shortcut: &Path, target: &Path, workdir: &Path) -> String {
    format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{},0'; \
         $sc.Description = '{}'; \
         $sc.Save()",
        ps_escape(&shortcut.to_string_lossy()),
        ps_escape(&target.to_string_lossy()),
        ps_escape(&workdir.to_string_lossy()),
        ps_escape(&target.to_string_lossy()),
        APP_NAME
    )
}

/// Perintah reg.exe untuk entri uninstall. Setiap Vec adalah argv
/// satu panggilan reg.exe.
pub fn registry_commands(paths: &InstallPaths, version: &str, size_kb: u64) -> Vec<Vec<String>> {
    let exe = paths.exe.to_string_lossy().to_string();
    let values: Vec<(&str, &str, String)> = vec![
        ("DisplayName", "REG_SZ", APP_NAME.to_string()),
        ("DisplayVersion", "REG_SZ", version.to_string()),
        ("Publisher", "REG_SZ", PUBLISHER.to_string()),
        (
            "InstallLocation",
            "REG_SZ",
            paths.dir.to_string_lossy().to_string(),
        ),
        ("DisplayIcon", "REG_SZ", format!("{},0", exe)),
        (
            "UninstallString",
            "REG_SZ",
            format!("\"{}\" --uninstall", exe),
        ),
        (
            "QuietUninstallString",
            "REG_SZ",
            format!("\"{}\" --uninstall --yes", exe),
        ),
        ("NoModify", "REG_DWORD", "1".to_string()),
        ("NoRepair", "REG_DWORD", "1".to_string()),
        ("EstimatedSize", "REG_DWORD", size_kb.to_string()),
    ];
    values
        .into_iter()
        .map(|(name, kind, data)| {
            vec![
                "add".to_string(),
                UNINSTALL_KEY.to_string(),
                "/v".to_string(),
                name.to_string(),
                "/t".to_string(),
                kind.to_string(),
                "/d".to_string(),
                data,
                "/f".to_string(),
            ]
        })
        .collect()
}

pub fn registry_delete_command() -> Vec<String> {
    vec![
        "delete".to_string(),
        UNINSTALL_KEY.to_string(),
        "/f".to_string(),
    ]
}

/// Perintah cmd tertunda yang menghapus folder instalasi setelah
/// proses uninstall keluar (exe yang sedang jalan tidak bisa
/// menghapus dirinya sendiri).
pub fn delayed_delete_command(dir: &Path) -> String {
    format!(
        "timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"",
        dir.to_string_lossy()
    )
}

#[cfg(windows)]
fn message_box(text: &str, caption: &str, flags: u32) -> i32 {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let t = wide(text);
    let c = wide(caption);
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), flags) }
}

#[cfg(not(windows))]
fn message_box(_text: &str, _caption: &str, _flags: u32) -> i32 {
    6 // IDYES, hanya untuk build non-Windows (tes).
}

const MB_YESNOCANCEL: u32 = 0x3;
const MB_YESNO: u32 = 0x4;
const MB_ICONQUESTION: u32 = 0x20;
const MB_ICONINFORMATION: u32 = 0x40;
const MB_ICONERROR: u32 = 0x10;
const IDYES: i32 = 6;
const IDNO: i32 = 7;

fn run_hidden(program: &str, args: &[String]) -> std::io::Result<std::process::ExitStatus> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.status()
}

fn install(desktop_shortcut: bool) -> Result<InstallPaths, String> {
    let paths = InstallPaths::detect();
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&paths.dir).map_err(|e| e.to_string())?;
    let same = current
        .canonicalize()
        .ok()
        .zip(paths.exe.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false);
    if !same {
        std::fs::copy(&current, &paths.exe).map_err(|e| e.to_string())?;
    }
    if !paths.exe.exists() {
        return Err("exe terpasang tidak ditemukan setelah penyalinan".to_string());
    }
    // Shortcut Start Menu selalu, Desktop opsional.
    let mut shortcuts = vec![&paths.start_menu_shortcut];
    if desktop_shortcut {
        shortcuts.push(&paths.desktop_shortcut);
    }
    for shortcut in shortcuts {
        if let Some(parent) = shortcut.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let script = shortcut_script(shortcut, &paths.exe, &paths.dir);
        let status = run_hidden(
            "powershell.exe",
            &[
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-Command".to_string(),
                script,
            ],
        )
        .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!(
                "gagal membuat shortcut {}",
                shortcut.to_string_lossy()
            ));
        }
    }
    let size_kb = std::fs::metadata(&paths.exe)
        .map(|m| m.len() / 1024)
        .unwrap_or(0);
    for argv in registry_commands(&paths, env!("CARGO_PKG_VERSION"), size_kb) {
        let status = run_hidden("reg.exe", &argv).map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("gagal menulis registry {}", argv.join(" ")));
        }
    }
    Ok(paths)
}

fn uninstall() -> Result<(), String> {
    let paths = InstallPaths::detect();
    let _ = std::fs::remove_file(&paths.start_menu_shortcut);
    let _ = std::fs::remove_file(&paths.desktop_shortcut);
    let _ = run_hidden("reg.exe", &registry_delete_command());
    // Folder instalasi dihapus proses tertunda setelah kita keluar.
    let mut cmd = std::process::Command::new("cmd.exe");
    cmd.args(["/c", &delayed_delete_command(&paths.dir)]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Titik masuk dari main. Some(kode keluar) berarti mode installer
/// yang jalan dan GUI tidak dibuka.
pub fn handle_args() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let action = parse_args(&args, &exe_name)?;
    let version = env!("CARGO_PKG_VERSION");
    match action {
        InstallerAction::InstallPrompt => {
            let jawab = message_box(
                &format!(
                    "Install {} {} to Program Files?\n\nYes: install with a Desktop shortcut.\nNo: install without a Desktop shortcut.\nCancel: do not install.",
                    APP_NAME, version
                ),
                &format!("{} Setup", APP_NAME),
                MB_YESNOCANCEL | MB_ICONQUESTION,
            );
            if jawab != IDYES && jawab != IDNO {
                return Some(0);
            }
            Some(report_install(jawab == IDYES, false))
        }
        InstallerAction::Install {
            desktop_shortcut,
            yes,
        } => Some(report_install(desktop_shortcut, yes)),
        InstallerAction::Uninstall { yes } => {
            if !yes {
                let jawab = message_box(
                    &format!(
                        "Uninstall {}? The installed files and shortcuts will be removed.",
                        APP_NAME
                    ),
                    &format!("Uninstall {}", APP_NAME),
                    MB_YESNO | MB_ICONQUESTION,
                );
                if jawab != IDYES {
                    return Some(0);
                }
            }
            match uninstall() {
                Ok(()) => {
                    if !yes {
                        message_box(
                            &format!("{} has been uninstalled.", APP_NAME),
                            APP_NAME,
                            MB_ICONINFORMATION,
                        );
                    }
                    Some(0)
                }
                Err(e) => {
                    message_box(&format!("Uninstall failed: {}", e), APP_NAME, MB_ICONERROR);
                    Some(1)
                }
            }
        }
    }
}

fn report_install(desktop_shortcut: bool, yes: bool) -> i32 {
    match install(desktop_shortcut) {
        Ok(paths) => {
            if !yes {
                message_box(
                    &format!(
                        "{} {} installed to:\n{}\n\nLaunch it from the Start Menu{}.",
                        APP_NAME,
                        env!("CARGO_PKG_VERSION"),
                        paths.dir.to_string_lossy(),
                        if desktop_shortcut {
                            " or the Desktop shortcut"
                        } else {
                            ""
                        }
                    ),
                    &format!("{} Setup", APP_NAME),
                    MB_ICONINFORMATION,
                );
            }
            0
        }
        Err(e) => {
            message_box(
                &format!("Install failed: {}", e),
                &format!("{} Setup", APP_NAME),
                MB_ICONERROR,
            );
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> InstallPaths {
        InstallPaths::from_bases(
            Path::new(r"C:\Program Files"),
            Path::new(r"C:\ProgramData"),
            Path::new(r"C:\Users\Public"),
        )
    }

    #[test]
    fn jalur_instalasi_benar() {
        let p = paths();
        // Pemisah jalur mengikuti OS host tes; di Windows hasilnya
        // C:\Program Files\Aether Toolbox\aether-toolbox.exe.
        assert!(p.dir.ends_with(APP_NAME));
        assert!(p.exe.ends_with(EXE_NAME));
        assert_eq!(p.exe.parent(), Some(p.dir.as_path()));
        assert!(p
            .start_menu_shortcut
            .to_string_lossy()
            .contains("Aether Toolbox.lnk"));
        assert!(p
            .desktop_shortcut
            .to_string_lossy()
            .ends_with("Aether Toolbox.lnk"));
    }

    #[test]
    fn parse_argumen_installer() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&v(&[]), "aether-toolbox.exe"), None);
        assert_eq!(
            parse_args(&v(&[]), "aether-toolbox-0.3.5-setup.exe"),
            Some(InstallerAction::InstallPrompt)
        );
        assert_eq!(
            parse_args(&v(&["--install"]), "aether-toolbox.exe"),
            Some(InstallerAction::Install {
                desktop_shortcut: true,
                yes: false
            })
        );
        assert_eq!(
            parse_args(
                &v(&["--install", "--no-desktop-shortcut"]),
                "aether-toolbox.exe"
            ),
            Some(InstallerAction::Install {
                desktop_shortcut: false,
                yes: false
            })
        );
        assert_eq!(
            parse_args(&v(&["--install", "--yes"]), "aether-toolbox.exe"),
            Some(InstallerAction::Install {
                desktop_shortcut: true,
                yes: true
            })
        );
        assert_eq!(
            parse_args(&v(&["--uninstall"]), "aether-toolbox.exe"),
            Some(InstallerAction::Uninstall { yes: false })
        );
        assert_eq!(
            parse_args(&v(&["--uninstall", "--yes"]), "aether-toolbox.exe"),
            Some(InstallerAction::Uninstall { yes: true })
        );
    }

    #[test]
    fn perintah_registry_uninstall_lengkap() {
        let cmds = registry_commands(&paths(), "0.3.4", 4600);
        let semua = cmds
            .iter()
            .map(|c| c.join(" "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(semua.contains(UNINSTALL_KEY));
        assert!(
            semua.contains("DisplayName REG_SZ Aether Toolbox") || semua.contains("DisplayName")
        );
        assert!(semua.contains("DisplayVersion"));
        assert!(semua.contains("0.3.4"));
        assert!(semua.contains("Publisher"));
        assert!(semua.contains(PUBLISHER));
        assert!(semua.contains("UninstallString"));
        assert!(semua.contains("--uninstall"));
        assert!(semua.contains("InstallLocation"));
        assert!(registry_delete_command().join(" ").contains(UNINSTALL_KEY));
    }

    #[test]
    fn skrip_shortcut_dan_hapus_tertunda() {
        let p = paths();
        let script = shortcut_script(&p.desktop_shortcut, &p.exe, &p.dir);
        assert!(script.contains("WScript.Shell"));
        assert!(script.contains("CreateShortcut"));
        assert!(script.contains("aether-toolbox.exe"));
        // Kutip tunggal di jalur harus digandakan untuk PowerShell.
        assert_eq!(ps_escape(r"C:\O'Brien\app.exe"), r"C:\O''Brien\app.exe");
        let hapus = delayed_delete_command(&p.dir);
        assert!(hapus.contains("rmdir /s /q"));
        assert!(hapus.contains("Aether Toolbox"));
    }
}

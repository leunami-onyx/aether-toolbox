//! Mesin eksekusi: menyusun rencana perintah, menjalankannya satu per
//! satu di thread latar, dan mencatat log.

use crate::unbloat::actions::{
    catalog, explorer_restart_command, restore_point_command, update_commands, Action, Category,
    UpdateMode, WindowsVersion,
};
use crate::unbloat::detect::DetectedApp;
use std::collections::HashSet;
use std::io::Write;
use std::sync::mpsc::{Receiver, Sender};

#[derive(Clone, Debug)]
pub struct PlanItem {
    pub id: String,
    pub name: String,
    pub commands: Vec<String>,
    pub is_restore_point: bool,
}

pub fn build_plan(
    selected: &HashSet<String>,
    update_mode: UpdateMode,
    versi: Option<&WindowsVersion>,
    restore_point: bool,
    detected_selected: &[DetectedApp],
) -> Vec<PlanItem> {
    build_plan_internal(
        None,
        selected,
        update_mode,
        versi,
        restore_point,
        detected_selected,
    )
}

/// Rencana hanya untuk satu kategori yang sedang dibuka. Item
/// tercentang di kategori lain tidak ikut dijalankan dan tidak
/// dihapus dari pilihan, mereka menunggu sampai kategorinya dibuka
/// dan diterapkan di sana. Kategori kosong menghasilkan rencana
/// kosong, tanpa restore point sendirian.
pub fn build_plan_kategori(
    kategori: Category,
    selected: &HashSet<String>,
    update_mode: UpdateMode,
    versi: Option<&WindowsVersion>,
    restore_point: bool,
    detected_selected: &[DetectedApp],
) -> Vec<PlanItem> {
    build_plan_internal(
        Some(kategori),
        selected,
        update_mode,
        versi,
        restore_point,
        detected_selected,
    )
}

fn build_plan_internal(
    kategori: Option<Category>,
    selected: &HashSet<String>,
    update_mode: UpdateMode,
    versi: Option<&WindowsVersion>,
    restore_point: bool,
    detected_selected: &[DetectedApp],
) -> Vec<PlanItem> {
    let dalam_kategori = |kat: Category| kategori.map(|k| k == kat).unwrap_or(true);
    let mut items = Vec::new();
    let cat = catalog();
    let mut ada_explorer = false;
    for action in cat
        .iter()
        .filter(|a| selected.contains(a.id))
        .filter(|a| dalam_kategori(a.category))
    {
        if action.category == Category::Explorer {
            ada_explorer = true;
        }
        items.push(plan_item_aksi(action));
    }
    // Aplikasi terpasang hasil pindaian hanya milik kategori
    // Aplikasi Pihak Ketiga.
    if dalam_kategori(Category::PihakKetiga) {
        for app in detected_selected {
            items.push(plan_item_terdeteksi(app));
        }
    }
    // Mode Windows Update hanya dijalankan dari kategorinya sendiri,
    // tidak ikut rencana kategori lain atau rencana gabungan.
    if kategori == Some(Category::Update) {
        let update_cmds = update_commands(update_mode, versi);
        if !update_cmds.is_empty() {
            items.push(PlanItem {
                id: "windows-update".to_string(),
                name: format!("Windows Update: {}", update_mode.label()),
                commands: update_cmds,
                is_restore_point: false,
            });
        }
    }
    if items.is_empty() {
        return Vec::new();
    }
    let mut plan = Vec::new();
    if restore_point {
        plan.push(PlanItem {
            id: "restore-point".to_string(),
            name: crate::unbloat::lang::t("Create a restore point", "Buat restore point")
                .to_string(),
            commands: vec![restore_point_command()],
            is_restore_point: true,
        });
    }
    plan.extend(items);
    if ada_explorer {
        plan.push(PlanItem {
            id: "restart-explorer".to_string(),
            name: crate::unbloat::lang::t(
                "Restart Explorer so tweaks apply immediately",
                "Mulai ulang Explorer agar tweak langsung berlaku",
            )
            .to_string(),
            commands: vec![explorer_restart_command()],
            is_restore_point: false,
        });
    }
    plan
}

/// Jumlah item yang benar-benar diterapkan dalam rencana, tidak
/// menghitung restore point dan mulai ulang Explorer. Ini angka
/// yang ditampilkan di tombol Terapkan.
pub fn hitung_item_rencana(plan: &[PlanItem]) -> usize {
    plan.iter()
        .filter(|p| !p.is_restore_point && p.id != "restart-explorer")
        .count()
}

/// Satu item rencana dari aksi katalog. Dipakai rencana batch dan
/// tombol Uninstall per aplikasi, supaya perintahnya selalu sama.
pub fn plan_item_aksi(action: &Action) -> PlanItem {
    PlanItem {
        id: action.id.to_string(),
        name: action.name.clone(),
        commands: action.commands.clone(),
        is_restore_point: false,
    }
}

/// Folder instalasi yang cukup spesifik untuk dijadikan batas
/// mematikan proses. Folder akar, folder bersama seperti
/// Program Files, dan apa pun di bawah folder Windows ditolak,
/// supaya proses aplikasi lain tidak ikut mati.
pub fn folder_instal_aman(folder: &str) -> bool {
    let f = folder
        .trim()
        .trim_matches('"')
        .trim()
        .trim_end_matches('\\');
    let rendah = f.to_lowercase();
    // Harus path drive absolut, misalnya C:\Program Files\Dropbox.
    let bytes = rendah.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || &rendah[1..3] != ":\\" {
        return false;
    }
    let segmen: Vec<&str> = rendah[3..].split('\\').filter(|s| !s.is_empty()).collect();
    if segmen.len() < 2 {
        return false;
    }
    if segmen[0] == "windows" || segmen.contains(&"windowsapps") {
        return false;
    }
    !matches!(
        rendah.as_str(),
        "c:\\program files"
            | "c:\\program files (x86)"
            | "c:\\programdata"
            | "c:\\users"
            | "c:\\windows"
    )
}

/// Nama exe utama aplikasi terdeteksi untuk cadangan mematikan
/// proses bila folder instalasinya tidak diketahui: dari path
/// ikon bila berupa exe, selain itu dari exe pertama perintah
/// uninstall. Nama generik uninstaller dan nama terlindung
/// ditolak. Brave hanya boleh bila aplikasi yang dihapus memang
/// Brave sendiri.
pub fn nama_exe_utama(app: &DetectedApp) -> Option<String> {
    fn basename_exe(path: &str) -> Option<String> {
        let bersih = path.trim().trim_matches('"').trim();
        let nama = bersih.rsplit('\\').next()?.trim();
        let nama = nama
            .strip_suffix(".exe")
            .or_else(|| nama.strip_suffix(".EXE"))?;
        if nama.is_empty() {
            None
        } else {
            Some(nama.to_string())
        }
    }
    let kandidat = app
        .icon_path
        .as_deref()
        .and_then(basename_exe)
        .or_else(|| {
            let cmd = app.uninstall_command.trim();
            let token = if let Some(sisa) = cmd.strip_prefix('"') {
                sisa.split('"').next().unwrap_or("")
            } else {
                cmd.split_whitespace().next().unwrap_or("")
            };
            basename_exe(token)
        })?;
    let rendah = kandidat.to_lowercase();
    const GENERIK: &[&str] = &[
        "unins",
        "uninstall",
        "setup",
        "install",
        "msiexec",
        "update",
        "updater",
        "helper",
        "launcher",
        "bootstrap",
        "vcredist",
        "dxsetup",
    ];
    if GENERIK.iter().any(|g| rendah.starts_with(g)) {
        return None;
    }
    if crate::unbloat::actions::proses_terlindung(&kandidat) {
        // Satu-satunya pengecualian: menghapus Brave sendiri.
        // Nama harus diawali Brave, aplikasi lain yang kebetulan
        // mengandung kata itu tidak ikut lolos.
        let nama_rendah = app.name.trim().to_lowercase();
        if rendah == "brave" && (nama_rendah == "brave" || nama_rendah.starts_with("brave ")) {
            return Some(kandidat);
        }
        return None;
    }
    Some(kandidat)
}

/// Perintah mematikan proses aplikasi terdeteksi tepat sebelum
/// uninstaller-nya jalan. Utamakan batas folder instalasi dari
/// registry, cadangannya nama exe utama. None bila keduanya tidak
/// diketahui dengan aman, langkah ini dilewati diam-diam.
pub fn perintah_matikan_proses_terdeteksi(app: &DetectedApp) -> Option<String> {
    if let Some(folder) = app
        .install_location
        .as_deref()
        .map(|f| f.trim().trim_matches('"').trim().trim_end_matches('\\'))
        .filter(|f| folder_instal_aman(f))
    {
        // Daftar terlindung ikut tertanam di skrip sebagai pengaman
        // kedua, di luar batas folder. Brave tidak ada di daftar
        // ini karena batas folder sudah memastikan hanya proses
        // dari folder aplikasi yang dihapus yang dimatikan.
        let terlindung = crate::unbloat::actions::PROSES_TERLINDUNGI
            .iter()
            .filter(|p| **p != "brave")
            .map(|p| format!("'{}'", p))
            .collect::<Vec<_>>()
            .join(",");
        let folder_ps = folder.replace('\'', "''");
        let nama_ps = app.name.replace('\'', "''");
        return Some(format!(
            "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"$folder = '{folder_ps}'; \
             $terlindung = @({terlindung}); \
             $proses = Get-Process -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -and $_.Id -ne $PID -and $_.Path.StartsWith($folder + '\\', [System.StringComparison]::OrdinalIgnoreCase) -and $terlindung -notcontains $_.ProcessName }}; \
             if ($proses) {{ foreach ($p in $proses) {{ Write-Output ('Menghentikan proses ' + $p.ProcessName + ' (' + $p.Path + ') sebelum uninstall {nama_ps}.'); \
             Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }} }} \
             else {{ Write-Output 'Tidak ada proses {nama_ps} yang berjalan dari folder instalasinya.' }}\""
        ));
    }
    let exe = nama_exe_utama(app)?;
    // perintah_matikan_proses menyaring nama terlindung, termasuk
    // Brave. Pengecualian Brave menghapus dirinya sendiri dibuat
    // eksplisit di sini supaya penyaringan umum tetap ketat.
    if exe.eq_ignore_ascii_case("brave") {
        let nama = app.name.replace('\'', "");
        return Some(format!(
            "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"Write-Output 'Menghentikan proses {nama} sebelum dihapus.'; \
             $p = Get-Process -Name 'brave' -ErrorAction SilentlyContinue; \
             if ($p) {{ Write-Output ('  Proses brave dihentikan (' + @($p).Count + ' proses).'); \
             Stop-Process -Name 'brave' -Force -ErrorAction SilentlyContinue }} \
             else {{ Write-Output '  Proses brave tidak berjalan.' }}\""
        ));
    }
    crate::unbloat::actions::perintah_matikan_proses(&app.name, &[&exe])
}

/// Satu item rencana dari aplikasi terpasang hasil pindaian.
/// Proses aplikasinya dimatikan dulu tepat sebelum uninstaller
/// jalan, sama di tombol Uninstall tunggal dan batch kategori.
pub fn plan_item_terdeteksi(app: &DetectedApp) -> PlanItem {
    let mut commands = Vec::new();
    if let Some(matikan) = perintah_matikan_proses_terdeteksi(app) {
        commands.push(matikan);
    }
    commands.push(app.uninstall_command.clone());
    PlanItem {
        id: format!("pihak-ketiga:{}", app.name),
        name: format!(
            "{}: {}",
            crate::unbloat::lang::t("Remove third-party app", "Hapus aplikasi pihak ketiga"),
            app.name
        ),
        commands,
        is_restore_point: false,
    }
}

/// Aturan tombol Uninstall per aplikasi: hanya aktif di Windows
/// sebagai administrator, itemnya belum bersih, dan tidak ada
/// proses lain yang sedang berjalan (batch Terapkan atau uninstall
/// tunggal lain), supaya tidak ada dua aksi jalan bersamaan.
pub fn tombol_uninstall_aktif(windows: bool, admin: bool, sudah_bersih: bool, sibuk: bool) -> bool {
    windows && admin && !sudah_bersih && !sibuk
}

pub fn plan_as_text(plan: &[PlanItem]) -> String {
    let mut out = String::new();
    let mut nomor = 1;
    for item in plan {
        out.push_str(&format!("# {}\n", item.name));
        for cmd in &item.commands {
            out.push_str(&format!("{}. {}\n", nomor, cmd));
            nomor += 1;
        }
        out.push('\n');
    }
    if plan.is_empty() {
        out.push_str(crate::unbloat::lang::t(
            "No actions selected.",
            "Tidak ada tindakan yang dipilih.",
        ));
    }
    out
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    Log(String),
    ItemStarted(String),
    ItemDone {
        id: String,
        name: String,
        ok: bool,
    },
    RestorePointFailed(String),
    Finished {
        ok: usize,
        gagal: usize,
        dibatalkan: bool,
    },
}

/// Cap waktu lokal untuk log. Di Windows offset zona waktu dibaca
/// dari sistem, di luar Windows (mode uji) tetap UTC.
pub fn timestamp_local() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    #[cfg(windows)]
    {
        if let Some(offset) = offset_zona_waktu_detik() {
            return format_timestamp_offset(secs, offset);
        }
    }
    format_timestamp(secs)
}

/// Offset zona waktu lokal dalam detik dari UTC, misalnya 25200
/// untuk WIB. None bila gagal dibaca.
#[cfg(windows)]
fn offset_zona_waktu_detik() -> Option<i64> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTime,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTime,
        daylight_bias: i32,
    }
    extern "system" {
        fn GetTimeZoneInformation(tzi: *mut TimeZoneInformation) -> u32;
    }
    let mut tzi = TimeZoneInformation {
        bias: 0,
        standard_name: [0; 32],
        standard_date: SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        },
        standard_bias: 0,
        daylight_name: [0; 32],
        daylight_date: SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        },
        daylight_bias: 0,
    };
    // 1 = waktu standar, 2 = daylight saving, 0 = tidak diketahui,
    // u32::MAX = gagal. UTC = waktu lokal + bias efektif (menit).
    let status = unsafe { GetTimeZoneInformation(&mut tzi) };
    if status == u32::MAX {
        return None;
    }
    let bias_menit = tzi.bias
        + match status {
            1 => tzi.standard_bias,
            2 => tzi.daylight_bias,
            _ => 0,
        };
    Some(-(bias_menit as i64) * 60)
}

fn pecah_waktu(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Algoritme civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, d, h, m, s)
}

pub fn format_timestamp(secs: i64) -> String {
    let (year, month, d, h, m, s) = pecah_waktu(secs);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        year, month, d, h, m, s
    )
}

/// Format waktu lokal dari detik UTC dan offset zona waktu,
/// misalnya "2026-12-11 15:53:23 +07:00" untuk WIB.
pub fn format_timestamp_offset(secs_utc: i64, offset_secs: i64) -> String {
    let (year, month, d, h, m, s) = pecah_waktu(secs_utc + offset_secs);
    let tanda = if offset_secs < 0 { '-' } else { '+' };
    let abs = offset_secs.abs();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}{:02}:{:02}",
        year,
        month,
        d,
        h,
        m,
        s,
        tanda,
        abs / 3600,
        (abs % 3600) / 60
    )
}

pub fn log_file_path() -> std::path::PathBuf {
    crate::toolbox_log_path()
}

fn tulis_log_file(baris: &str) {
    // Log berkas ikut bahasa terpilih, sama seperti log UI.
    let baris = crate::unbloat::lang::terjemahkan_log(baris.to_string());
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path())
    {
        let _ = writeln!(f, "[{}] {}", timestamp_local(), baris);
    }
}

/// Pisah string perintah menjadi argumen argv mengikuti aturan
/// quoting Windows (CRT): spasi di dalam tanda kutip ganda bukan
/// pemisah, tanda kutipnya sendiri dibuang, backslash sebelum tanda
/// kutip mengikuti aturan CRT. Ini yang membuat kunci registry
/// ber-spasi seperti "Windows Search" tetap satu argumen.
pub fn pisah_argumen(cmd: &str) -> Vec<String> {
    let chars: Vec<char> = cmd.chars().collect();
    let mut args: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut ada_token = false;
    let mut dalam_kutip = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let mut n = 0;
            while i + n < chars.len() && chars[i + n] == '\\' {
                n += 1;
            }
            if i + n < chars.len() && chars[i + n] == '"' {
                // Deretan backslash sebelum tanda kutip: separuh jadi
                // backslash literal, sisanya menentukan kutip literal
                // atau pembuka/penutup kutip.
                for _ in 0..n / 2 {
                    cur.push('\\');
                }
                if n % 2 == 1 {
                    cur.push('"');
                } else {
                    dalam_kutip = !dalam_kutip;
                }
                ada_token = true;
                i += n + 1;
            } else {
                for _ in 0..n {
                    cur.push('\\');
                }
                ada_token = true;
                i += n;
            }
        } else if c == '"' {
            dalam_kutip = !dalam_kutip;
            ada_token = true;
            i += 1;
        } else if c.is_whitespace() && !dalam_kutip {
            if ada_token {
                args.push(std::mem::take(&mut cur));
                ada_token = false;
            }
            i += 1;
        } else {
            cur.push(c);
            ada_token = true;
            i += 1;
        }
    }
    if ada_token {
        args.push(cur);
    }
    args
}

/// Pisah rantai perintah yang digabung "&" di luar tanda kutip,
/// misalnya "taskkill.exe ... & start explorer.exe". Ampersand di
/// dalam skrip PowerShell aman karena berada di dalam tanda kutip.
pub fn pisah_rantai(cmd: &str) -> Vec<String> {
    let mut bagian = Vec::new();
    let mut cur = String::new();
    let mut dalam_kutip = false;
    for c in cmd.chars() {
        match c {
            '"' => {
                dalam_kutip = !dalam_kutip;
                cur.push(c);
            }
            '&' if !dalam_kutip => {
                let t = cur.trim().to_string();
                if !t.is_empty() {
                    bagian.push(t);
                }
                cur = String::new();
            }
            _ => cur.push(c),
        }
    }
    let t = cur.trim().to_string();
    if !t.is_empty() {
        bagian.push(t);
    }
    bagian
}

fn jalankan_perintah(cmd: &str) -> (bool, String) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Spawn langsung tanpa cmd.exe. Melewatkan string utuh ke
        // cmd.exe /C merusak quoting: Rust meng-escape tanda kutip
        // menjadi \" yang tidak dipahami cmd.exe, sehingga argumen
        // ber-spasi seperti kunci "Windows Search" terpecah dan
        // skrip PowerShell hanya tercetak sebagai string, tidak
        // pernah dieksekusi.
        let mut semua_ok = true;
        let mut keluaran = String::new();
        for bagian in pisah_rantai(cmd) {
            let argv = pisah_argumen(&bagian);
            if argv.is_empty() {
                continue;
            }
            // "start <program>" adalah builtin cmd.exe: jalankan
            // programnya langsung tanpa menunggu, misalnya
            // menghidupkan lagi explorer.exe setelah dimatikan.
            if argv[0].eq_ignore_ascii_case("start") {
                if argv.len() < 2 {
                    semua_ok = false;
                    keluaran.push_str("Perintah start tanpa program.\n");
                    continue;
                }
                match std::process::Command::new(&argv[1])
                    .args(&argv[2..])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    Ok(_) => {}
                    Err(e) => {
                        semua_ok = false;
                        keluaran.push_str(&format!("Gagal menjalankan {}: {}\n", argv[1], e));
                    }
                }
                continue;
            }
            match std::process::Command::new(&argv[0])
                .args(&argv[1..])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                Ok(out) => {
                    keluaran.push_str(&String::from_utf8_lossy(&out.stdout));
                    let err = String::from_utf8_lossy(&out.stderr);
                    if !err.trim().is_empty() {
                        keluaran.push_str(&err);
                    }
                    if !out.status.success() {
                        semua_ok = false;
                    }
                }
                Err(e) => {
                    semua_ok = false;
                    keluaran.push_str(&format!("Gagal menjalankan perintah: {}\n", e));
                }
            }
        }
        (semua_ok, keluaran.trim().to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
        (
            false,
            "Mode uji di Linux: perintah tidak dijalankan.".to_string(),
        )
    }
}

/// Jalankan semua perintah satu item, catat ke log file dan kirim
/// event ke UI. True bila semua perintahnya sukses. Jalur eksekusi
/// sama untuk batch dan uninstall tunggal: spawn langsung tanpa
/// cmd.exe, jadi tidak ada regresi bug quoting versi lama.
fn jalankan_item(item: &PlanItem, tx: &Sender<EngineEvent>) -> bool {
    let _ = tx.send(EngineEvent::ItemStarted(item.name.clone()));
    let mut item_ok = true;
    for cmd in &item.commands {
        let pesan = format!("Menjalankan: {}", cmd);
        tulis_log_file(&pesan);
        let _ = tx.send(EngineEvent::Log(pesan));
        let (sukses, keluaran) = jalankan_perintah(cmd);
        if !keluaran.is_empty() {
            // Buang baris keluaran yang hanya menggemakan perintah
            // atau skrip PowerShell-nya sendiri, supaya log tidak
            // dobel. Dengan spawn langsung gema ini seharusnya
            // tidak muncul lagi, ini pengaman saja.
            let argv = pisah_argumen(cmd);
            let skrip = if argv
                .first()
                .map(|p| p.eq_ignore_ascii_case("powershell.exe"))
                .unwrap_or(false)
            {
                argv.last().cloned()
            } else {
                None
            };
            for baris in keluaran
                .lines()
                .filter(|b| b.trim() != cmd.trim())
                .filter(|b| skrip.as_deref() != Some(b.trim()))
                .take(20)
            {
                tulis_log_file(baris);
                let _ = tx.send(EngineEvent::Log(baris.to_string()));
            }
        }
        if !sukses {
            item_ok = false;
            let pesan = format!("Perintah gagal (kode keluar bukan 0): {}", cmd);
            tulis_log_file(&pesan);
            let _ = tx.send(EngineEvent::Log(pesan));
        }
    }
    item_ok
}

/// Jalankan rencana di thread saat ini (panggil dari thread latar).
/// Bila restore point gagal, kirim RestorePointFailed lalu tunggu
/// jawaban lewat `lanjut_rx`: true lanjut, false batal.
pub fn run_plan(plan: Vec<PlanItem>, tx: Sender<EngineEvent>, lanjut_rx: Receiver<bool>) {
    let mut ok = 0usize;
    let mut gagal = 0usize;
    tulis_log_file("=== Unbloat mulai menerapkan perubahan ===");
    for item in &plan {
        let item_ok = jalankan_item(item, &tx);
        if item.is_restore_point && !item_ok {
            let _ = tx.send(EngineEvent::RestorePointFailed(
                "Restore point gagal dibuat. Windows membatasi pembuatan restore point, biasanya satu kali per 24 jam, atau System Restore belum aktif. Tetap lanjut tanpa restore point?".to_string(),
            ));
            let lanjut = lanjut_rx.recv().unwrap_or(false);
            if !lanjut {
                tulis_log_file("Pengguna membatalkan setelah restore point gagal.");
                let _ = tx.send(EngineEvent::Finished {
                    ok,
                    gagal,
                    dibatalkan: true,
                });
                return;
            }
            tulis_log_file("Pengguna memilih lanjut tanpa restore point.");
            continue;
        }
        if item_ok {
            ok += 1;
        } else {
            gagal += 1;
        }
        let _ = tx.send(EngineEvent::ItemDone {
            id: item.id.clone(),
            name: item.name.clone(),
            ok: item_ok,
        });
    }
    tulis_log_file(&format!(
        "=== Selesai: {} berhasil, {} dengan catatan gagal ===",
        ok, gagal
    ));
    let _ = tx.send(EngineEvent::Finished {
        ok,
        gagal,
        dibatalkan: false,
    });
}

/// Uninstall satu aplikasi saja dari tombol di barisnya, tanpa
/// restore point dan tanpa item lain. Log dan event sama seperti
/// batch, jadi hasil dan cap waktu lokalnya tercatat di
/// aether-toolbox.log.
pub fn run_single_uninstall(item: PlanItem, tx: Sender<EngineEvent>) {
    tulis_log_file(&format!(
        "=== Unbloat uninstall satu aplikasi: {} ===",
        item.name
    ));
    let item_ok = jalankan_item(&item, &tx);
    let _ = tx.send(EngineEvent::ItemDone {
        id: item.id.clone(),
        name: item.name.clone(),
        ok: item_ok,
    });
    tulis_log_file(&format!(
        "=== Selesai uninstall satu aplikasi: {} {} ===",
        item.name,
        if item_ok {
            "berhasil"
        } else {
            "dengan catatan gagal"
        }
    ));
    let _ = tx.send(EngineEvent::Finished {
        ok: usize::from(item_ok),
        gagal: usize::from(!item_ok),
        dibatalkan: false,
    });
}

/// Apakah proses berjalan sebagai administrator. Di luar Windows
/// selalu false, aplikasi masuk mode pratinjau saja.
pub fn is_admin() -> bool {
    #[cfg(windows)]
    {
        extern "system" {
            fn IsUserAnAdmin() -> i32;
        }
        unsafe { IsUserAnAdmin() != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Nomor build Windows dari registry. Build 22000 ke atas adalah
/// Windows 11. Di luar Windows hasilnya None.
pub fn windows_build() -> Option<u32> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("reg.exe")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "/v",
                "CurrentBuild",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let teks = String::from_utf8_lossy(&out.stdout);
        parse_current_build(&teks)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[allow(dead_code)]
pub fn parse_current_build(teks: &str) -> Option<u32> {
    for baris in teks.lines() {
        if baris.contains("CurrentBuild") {
            if let Some(angka) = baris.split_whitespace().last() {
                return angka.trim().parse().ok();
            }
        }
    }
    None
}

pub fn action_visible(action: &Action, build: Option<u32>) -> bool {
    // Aksi khusus Windows 11 disembunyikan di Windows 10 yang terdeteksi.
    // Bila versi tidak diketahui (Linux), tetap ditampilkan dengan label.
    if action.win11_only {
        if let Some(b) = build {
            return b >= 22000;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rencana_urutan_dan_isi() {
        // Pilihan manual seperti pengguna mencentang sendiri.
        let selected: HashSet<String> = ["candy-crush", "clipchamp", "show-extensions"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let plan = build_plan(&selected, UpdateMode::Normal, None, true, &[]);
        assert_eq!(plan[0].id, "restore-point");
        assert!(plan.iter().any(|p| p.id == "candy-crush"));
        assert!(!plan.iter().any(|p| p.id == "xbox-app"));
        assert!(!plan.iter().any(|p| p.id == "windows-update"));
        // Ada tweak Explorer terpilih, jadi ada restart di akhir.
        assert_eq!(plan.last().unwrap().id, "restart-explorer");
    }

    #[test]
    fn rencana_update_dan_tanpa_restore() {
        let selected = HashSet::new();
        let plan = build_plan_kategori(
            Category::Update,
            &selected,
            UpdateMode::FullyOff,
            None,
            false,
            &[],
        );
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].id, "windows-update");
        assert!(plan[0]
            .commands
            .iter()
            .any(|c| c.contains("start= disabled")));
    }

    #[test]
    fn teks_pratinjau_memuat_perintah_persis() {
        let selected: HashSet<String> = ["candy-crush".to_string()].into_iter().collect();
        let plan = build_plan(&selected, UpdateMode::Normal, None, false, &[]);
        let teks = plan_as_text(&plan);
        assert!(teks.contains("Remove-AppxPackage"));
        assert!(teks.contains("# Hapus Candy Crush Saga"));
    }

    #[test]
    fn aturan_tombol_uninstall() {
        // Aktif hanya di Windows, admin, belum bersih, tidak sibuk.
        assert!(tombol_uninstall_aktif(true, true, false, false));
        assert!(!tombol_uninstall_aktif(false, true, false, false));
        assert!(!tombol_uninstall_aktif(true, false, false, false));
        // Sudah didebloat atau tidak terpasang: nonaktif.
        assert!(!tombol_uninstall_aktif(true, true, true, false));
        // Batch atau uninstall lain sedang jalan: nonaktif.
        assert!(!tombol_uninstall_aktif(true, true, false, true));
    }

    #[test]
    fn rencana_uninstall_tunggal_aksi() {
        let cat = catalog();
        let edge = cat.iter().find(|a| a.id == "microsoft-edge").unwrap();
        let item = plan_item_aksi(edge);
        assert_eq!(item.id, "microsoft-edge");
        assert_eq!(item.commands, edge.commands);
        assert!(!item.is_restore_point);
        // Sama persis dengan item yang sama di rencana batch.
        let selected: HashSet<String> = ["microsoft-edge".to_string()].into_iter().collect();
        let plan = build_plan(&selected, UpdateMode::Normal, None, false, &[]);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].commands, item.commands);
    }

    #[test]
    fn rencana_uninstall_tunggal_terdeteksi() {
        let app = DetectedApp {
            name: "Contoh Aplikasi".to_string(),
            publisher: "Contoh".to_string(),
            size_kb: None,
            uninstall_command: "\"C:\\Program Files\\Contoh\\uninstall.exe\" /S".to_string(),
            icon_path: None,
            install_location: None,
            tier: crate::unbloat::actions::Tier::Opsional,
            warning: String::new(),
            group: crate::unbloat::detect::AppGroup::Pengguna,
        };
        let item = plan_item_terdeteksi(&app);
        assert_eq!(item.id, "pihak-ketiga:Contoh Aplikasi");
        // Tanpa folder instalasi dan exe utama hanya uninstaller
        // generik, langkah matikan proses dilewati.
        assert_eq!(item.commands, vec![app.uninstall_command.clone()]);
        assert!(!item.is_restore_point);
    }

    fn app_terdeteksi(nama: &str, ikon: Option<&str>, folder: Option<&str>) -> DetectedApp {
        DetectedApp {
            name: nama.to_string(),
            publisher: "Contoh".to_string(),
            size_kb: None,
            uninstall_command: "\"C:\\Program Files\\Contoh\\uninstall.exe\" /S".to_string(),
            icon_path: ikon.map(|s| s.to_string()),
            install_location: folder.map(|s| s.to_string()),
            tier: crate::unbloat::actions::Tier::Opsional,
            warning: String::new(),
            group: crate::unbloat::detect::AppGroup::Pengguna,
        }
    }

    #[test]
    fn matikan_proses_terdeteksi_dari_folder() {
        let app = app_terdeteksi(
            "Dropbox",
            None,
            Some("C:\\Program Files (x86)\\Dropbox\\Client"),
        );
        let item = plan_item_terdeteksi(&app);
        assert_eq!(item.commands.len(), 2);
        let matikan = &item.commands[0];
        assert!(matikan.contains("C:\\Program Files (x86)\\Dropbox\\Client"));
        assert!(matikan.contains("StartsWith($folder"));
        assert!(matikan.contains("Menghentikan proses"));
        assert!(matikan.contains("sebelum uninstall Dropbox"));
        // Pengaman kedua: proses inti dan Unbloat sendiri terlindung.
        for terlindung in ["'explorer'", "'csrss'", "'lsass'", "'svchost'", "'unbloat'"] {
            assert!(
                matikan.contains(terlindung),
                "tidak terlindung: {}",
                terlindung
            );
        }
        assert_eq!(item.commands[1], app.uninstall_command);
        // Folder bersama atau folder Windows tidak pernah dipakai
        // sebagai batas mematikan proses.
        assert!(!folder_instal_aman("C:\\Program Files"));
        assert!(!folder_instal_aman("C:\\Program Files (x86)"));
        assert!(!folder_instal_aman("C:\\Windows\\System32"));
        assert!(!folder_instal_aman("C:\\Dropbox"));
        assert!(!folder_instal_aman(""));
        assert!(folder_instal_aman("C:\\Program Files\\Dropbox"));
        assert!(folder_instal_aman(
            "C:\\Users\\Imanuel\\AppData\\Local\\Programs\\Contoh"
        ));
    }

    #[test]
    fn matikan_proses_terdeteksi_cadangan_nama_exe() {
        // Folder tidak diketahui, nama exe utama dari ikon dipakai.
        let app = app_terdeteksi("Spotify", Some("C:\\Users\\X\\Spotify\\Spotify.exe"), None);
        let item = plan_item_terdeteksi(&app);
        assert_eq!(item.commands.len(), 2);
        assert!(item.commands[0].contains("Get-Process -Name $nama"));
        assert!(item.commands[0].contains("'Spotify'"));
        // Ikon menunjuk proses terlindung: tidak ada langkah matikan.
        let app = app_terdeteksi("Aneh", Some("C:\\Windows\\explorer.exe"), None);
        assert_eq!(plan_item_terdeteksi(&app).commands.len(), 1);
        let app = app_terdeteksi("Aneh", Some("C:\\Windows\\System32\\svchost.exe"), None);
        assert_eq!(plan_item_terdeteksi(&app).commands.len(), 1);
        // Brave aplikasi lain tidak dimatikan, Brave sendiri boleh.
        let app = app_terdeteksi("Bukan Brave", Some("C:\\Brave\\brave.exe"), None);
        assert_eq!(plan_item_terdeteksi(&app).commands.len(), 1);
        let app = app_terdeteksi("Brave", Some("C:\\Brave\\brave.exe"), None);
        let item = plan_item_terdeteksi(&app);
        assert_eq!(item.commands.len(), 2);
        assert!(item.commands[0].contains("Get-Process -Name 'brave'"));
    }

    fn contoh_terdeteksi() -> DetectedApp {
        DetectedApp {
            name: "Contoh Aplikasi".to_string(),
            publisher: "Contoh".to_string(),
            size_kb: None,
            uninstall_command: "\"C:\\Program Files\\Contoh\\uninstall.exe\" /S".to_string(),
            icon_path: None,
            install_location: None,
            tier: crate::unbloat::actions::Tier::Opsional,
            warning: String::new(),
            group: crate::unbloat::detect::AppGroup::Pengguna,
        }
    }

    #[test]
    fn rencana_kategori_bloatware_saja() {
        // Tercentang di banyak kategori, yang jalan hanya Bloatware.
        let selected: HashSet<String> = [
            "candy-crush",
            "clipchamp",
            "diagtrack",
            "sysmain",
            "netflix",
            "show-extensions",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let detected = vec![contoh_terdeteksi()];
        let plan = build_plan_kategori(
            Category::Bloatware,
            &selected,
            UpdateMode::RecommendedFull,
            None,
            true,
            &detected,
        );
        let ids: Vec<&str> = plan.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["restore-point", "candy-crush", "clipchamp"]);
        assert_eq!(hitung_item_rencana(&plan), 2);
        // Pilihan kategori lain tetap tersimpan, tidak dibuang.
        assert!(selected.contains("diagtrack"));
        assert!(selected.contains("netflix"));
        assert_eq!(selected.len(), 6);
    }

    #[test]
    fn rencana_kategori_update_saja() {
        let selected: HashSet<String> = ["candy-crush", "diagtrack"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let plan = build_plan_kategori(
            Category::Update,
            &selected,
            UpdateMode::RecommendedHalf,
            None,
            true,
            &[contoh_terdeteksi()],
        );
        let ids: Vec<&str> = plan.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["restore-point", "windows-update"]);
        assert_eq!(hitung_item_rencana(&plan), 1);
        // Mode Normal dari kategori Update tetap rencana nyata:
        // melepas kebijakan kita adalah tindakan eksplisit.
        let normal = build_plan_kategori(
            Category::Update,
            &selected,
            UpdateMode::Normal,
            None,
            true,
            &[],
        );
        let ids: Vec<&str> = normal.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["restore-point", "windows-update"]);
    }

    #[test]
    fn rencana_kategori_pihak_ketiga_dan_explorer() {
        let selected: HashSet<String> = ["netflix", "candy-crush", "show-extensions"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let detected = vec![contoh_terdeteksi()];
        let plan = build_plan_kategori(
            Category::PihakKetiga,
            &selected,
            UpdateMode::Normal,
            None,
            false,
            &detected,
        );
        let ids: Vec<&str> = plan.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["netflix", "pihak-ketiga:Contoh Aplikasi"]);
        assert_eq!(hitung_item_rencana(&plan), 2);

        let plan = build_plan_kategori(
            Category::Explorer,
            &selected,
            UpdateMode::Normal,
            None,
            false,
            &detected,
        );
        let ids: Vec<&str> = plan.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["show-extensions", "restart-explorer"]);
        // Mulai ulang Explorer tidak dihitung sebagai item.
        assert_eq!(hitung_item_rencana(&plan), 1);
    }

    #[test]
    fn rencana_kategori_kosong_bila_tidak_ada_yang_dicentang() {
        let selected: HashSet<String> = ["candy-crush"].iter().map(|s| s.to_string()).collect();
        for kategori in [Category::Privasi, Category::Layanan, Category::Explorer] {
            let plan =
                build_plan_kategori(kategori, &selected, UpdateMode::Normal, None, true, &[]);
            assert!(plan.is_empty(), "kategori {:?}", kategori);
        }
    }

    #[test]
    fn parse_build() {
        let contoh = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\r\n    CurrentBuild    REG_SZ    26100\r\n";
        assert_eq!(parse_current_build(contoh), Some(26100));
        assert_eq!(parse_current_build("tidak ada"), None);
    }

    #[test]
    fn format_waktu() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00:00 UTC");
        // 2026-12-11 08:00:00 UTC
        assert_eq!(format_timestamp(1_796_976_000), "2026-12-11 08:00:00 UTC");
    }

    #[test]
    fn format_waktu_lokal() {
        // 2026-12-11 08:00:00 UTC adalah 15:00:00 WIB.
        assert_eq!(
            format_timestamp_offset(1_796_976_000, 7 * 3600),
            "2026-12-11 15:00:00 +07:00"
        );
        assert_eq!(
            format_timestamp_offset(0, -5 * 3600),
            "1969-12-31 19:00:00 -05:00"
        );
    }

    #[test]
    fn argumen_cortana_kunci_ber_spasi_satu_argumen() {
        // Regresi bug nyata di laptop pengguna: kunci "Windows
        // Search" terpecah dua saat perintah dilewatkan cmd.exe /C,
        // reg.exe menolak dengan "Invalid syntax".
        let cat = catalog();
        let cmd = cat
            .iter()
            .flat_map(|a| a.commands.iter())
            .find(|c| c.contains("AllowCortana"))
            .expect("perintah AllowCortana harus ada di katalog");
        assert_eq!(
            pisah_argumen(cmd),
            vec![
                "reg.exe",
                "add",
                r"HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                "/v",
                "AllowCortana",
                "/t",
                "REG_DWORD",
                "/d",
                "0",
                "/f",
            ]
        );
    }

    #[test]
    fn argumen_spasi_dan_nilai_kosong() {
        assert_eq!(
            pisah_argumen(
                r#"reg.exe add "HKCU\Control Panel\Keyboard" /v InitialKeyboardIndicators /t REG_SZ /d 2 /f"#
            ),
            vec![
                "reg.exe",
                "add",
                r"HKCU\Control Panel\Keyboard",
                "/v",
                "InitialKeyboardIndicators",
                "/t",
                "REG_SZ",
                "/d",
                "2",
                "/f",
            ]
        );
        // Nilai kosong /d "" harus tetap jadi argumen kosong.
        let argv = pisah_argumen(
            r#"reg.exe add "HKCU\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32" /ve /t REG_SZ /d "" /f"#,
        );
        assert_eq!(argv[argv.len() - 2], "");
        assert_eq!(argv[argv.len() - 3], "/d");
        // Data REG_SZ ber-spasi tetap satu argumen.
        let argv = pisah_argumen(
            r#"reg.exe add "HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate" /v ProductVersion /t REG_SZ /d "Windows 10" /f"#,
        );
        assert!(argv.contains(&"Windows 10".to_string()));
    }

    #[test]
    fn argumen_powershell_skrip_satu_argumen() {
        let argv = pisah_argumen(
            "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"Get-AppxPackage -AllUsers *TikTok* | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue\"",
        );
        assert_eq!(argv.len(), 6);
        assert_eq!(argv[0], "powershell.exe");
        assert_eq!(argv[4], "-Command");
        assert_eq!(
            argv[5],
            "Get-AppxPackage -AllUsers *TikTok* | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue"
        );
    }

    #[test]
    fn rantai_explorer_terpisah() {
        let bagian = pisah_rantai(&explorer_restart_command());
        assert_eq!(
            bagian,
            vec!["taskkill.exe /f /im explorer.exe", "start explorer.exe",]
        );
        // Ampersand di dalam skrip PowerShell tidak memecah rantai.
        let ps = "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"A; B & C\"";
        assert_eq!(pisah_rantai(ps), vec![ps]);
    }

    #[test]
    fn audit_semua_perintah_katalog() {
        use crate::unbloat::actions::{edge_commands, webview2_commands};
        let mut semua: Vec<String> = catalog()
            .iter()
            .flat_map(|a| a.commands.iter().cloned())
            .collect();
        semua.extend(edge_commands());
        semua.extend(webview2_commands());
        semua.push(restore_point_command());
        semua.push(explorer_restart_command());
        let win10 = WindowsVersion {
            product: "Windows 10".to_string(),
            display: "22H2".to_string(),
            build: 19045,
        };
        let win11 = WindowsVersion {
            product: "Windows 11".to_string(),
            display: "24H2".to_string(),
            build: 26100,
        };
        for mode in UpdateMode::all() {
            semua.extend(update_commands(mode, None));
            semua.extend(update_commands(mode, Some(&win10)));
            semua.extend(update_commands(mode, Some(&win11)));
        }
        assert!(semua.len() > 100, "audit terlalu sedikit: {}", semua.len());
        for cmd in &semua {
            for bagian in pisah_rantai(cmd) {
                let argv = pisah_argumen(&bagian);
                assert!(!argv.is_empty(), "argv kosong untuk: {}", cmd);
                let prog = argv[0].to_lowercase();
                assert!(
                    prog.ends_with(".exe") || prog == "start",
                    "program tidak dikenal {} pada: {}",
                    argv[0],
                    cmd
                );
                for (i, token) in argv.iter().enumerate() {
                    assert!(
                        !token.contains('"'),
                        "token masih mengandung tanda kutip {:?} pada: {}",
                        token,
                        cmd
                    );
                    if token.is_empty() {
                        assert_eq!(
                            argv[i - 1],
                            "/d",
                            "argumen kosong hanya boleh sesudah /d pada: {}",
                            cmd
                        );
                    }
                }
                if prog == "powershell.exe" {
                    assert_eq!(argv.len(), 6, "bentuk powershell salah: {}", cmd);
                    assert_eq!(argv[4], "-Command");
                    assert!(!argv[5].trim().is_empty());
                }
            }
        }
    }

    #[test]
    fn visibilitas_win11() {
        let cat = catalog();
        let recall = cat.iter().find(|a| a.id == "recall-off").unwrap();
        assert!(action_visible(recall, Some(26100)));
        assert!(!action_visible(recall, Some(19045)));
        assert!(action_visible(recall, None));
    }
}

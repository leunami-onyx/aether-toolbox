//! Ikon aplikasi untuk daftar, seperti uninstaller modern.
//!
//! Di Windows, ikon diekstrak di thread latar lewat PowerShell
//! System.Drawing: dari file exe/ico/dll (DisplayIcon atau uninstaller)
//! atau dari aset logo di folder instalasi paket AppX. Hasilnya raw
//! BGRA 32x32 yang di-cache di folder temp, jadi tidak perlu decoder
//! gambar di dalam exe. Di luar Windows tidak ada ikon, UI memakai
//! fallback huruf pertama.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

pub const UKURAN: usize = 32;

#[derive(Clone, Debug)]
pub enum IconSource {
    /// File exe, ico, dll, atau gambar langsung.
    File(String),
    /// Folder instalasi paket AppX, cari aset logo di dalamnya.
    AppxFolder(String),
}

pub struct IconRequest {
    pub key: String,
    pub source: IconSource,
}

/// Nama file cache yang aman dari kunci apa pun.
pub fn cache_name(key: &str) -> String {
    let mut hasil = String::new();
    for c in key.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            hasil.push(c.to_ascii_lowercase());
        } else {
            hasil.push('_');
        }
    }
    format!("{}.rgba", hasil)
}

fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("unbloat-icons")
}

/// Ubah BGRA menjadi RGBA di tempat.
pub fn bgra_ke_rgba(data: &mut [u8]) {
    for piksel in data.chunks_exact_mut(4) {
        piksel.swap(0, 2);
    }
}

/// Minta ikon untuk daftar permintaan. Hasil dikirim satu per satu
/// sebagai (kunci, RGBA 32x32). Tidak memblokir pemanggil.
pub fn request_icons(permintaan: Vec<IconRequest>, tx: Sender<(String, Vec<u8>)>) {
    if permintaan.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let dir = cache_dir();
        let _ = std::fs::create_dir_all(&dir);
        let mut perlu_ekstrak: Vec<IconRequest> = Vec::new();
        for req in permintaan {
            let berkas = dir.join(cache_name(&req.key));
            match std::fs::read(&berkas) {
                Ok(mut data) if data.len() == UKURAN * UKURAN * 4 => {
                    bgra_ke_rgba(&mut data);
                    let _ = tx.send((req.key, data));
                }
                _ => perlu_ekstrak.push(req),
            }
        }
        if perlu_ekstrak.is_empty() {
            return;
        }
        #[cfg(windows)]
        {
            ekstrak_windows(&perlu_ekstrak, &dir);
            for req in &perlu_ekstrak {
                let berkas = dir.join(cache_name(&req.key));
                if let Ok(mut data) = std::fs::read(&berkas) {
                    if data.len() == UKURAN * UKURAN * 4 {
                        bgra_ke_rgba(&mut data);
                        let _ = tx.send((req.key.clone(), data));
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = &perlu_ekstrak;
        }
    });
}

#[cfg(windows)]
fn ekstrak_windows(permintaan: &[IconRequest], dir: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut skrip = String::from(
        "Add-Type -AssemblyName System.Drawing\n\
         function Simpan-Ikon($gambar, $tujuan) {\n\
           $bmp = New-Object System.Drawing.Bitmap 32,32\n\
           $g = [System.Drawing.Graphics]::FromImage($bmp)\n\
           $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic\n\
           $g.DrawImage($gambar, 0, 0, 32, 32)\n\
           $g.Dispose()\n\
           $rect = New-Object System.Drawing.Rectangle 0,0,32,32\n\
           $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)\n\
           $bytes = New-Object byte[] (32*32*4)\n\
           [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)\n\
           $bmp.UnlockBits($data)\n\
           [System.IO.File]::WriteAllBytes($tujuan, $bytes)\n\
           $bmp.Dispose()\n\
         }\n\
         function Dari-File($path, $tujuan) {\n\
           try {\n\
             if ($path -match '\\.(png|jpg|jpeg|bmp)$') {\n\
               $img = [System.Drawing.Image]::FromFile($path)\n\
               Simpan-Ikon $img $tujuan\n\
               $img.Dispose()\n\
             } else {\n\
               $ikon = [System.Drawing.Icon]::ExtractAssociatedIcon($path)\n\
               if ($ikon) { $bmp = $ikon.ToBitmap(); Simpan-Ikon $bmp $tujuan; $bmp.Dispose(); $ikon.Dispose() }\n\
             }\n\
           } catch {}\n\
         }\n",
    );
    let kutip = |s: &str| s.replace('\'', "''");
    for req in permintaan {
        let tujuan = dir.join(cache_name(&req.key));
        let tujuan = kutip(&tujuan.to_string_lossy());
        match &req.source {
            IconSource::File(path) => {
                skrip.push_str(&format!("Dari-File '{}' '{}'\n", kutip(path), tujuan));
            }
            IconSource::AppxFolder(folder) => {
                skrip.push_str(&format!(
                    "$folder = '{}'\n\
                     $logo = Get-ChildItem -Path $folder -Recurse -File -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -match 'Square44x44Logo.*\\.png$' }} | Select-Object -First 1\n\
                     if (-not $logo) {{ $logo = Get-ChildItem -Path $folder -Recurse -File -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -match '(StoreLogo|Square150x150Logo|Logo).*\\.png$' }} | Select-Object -First 1 }}\n\
                     if ($logo) {{ Dari-File $logo.FullName '{}' }}\n",
                    kutip(folder),
                    tujuan
                ));
            }
        }
    }
    let berkas_skrip = dir.join("ekstrak-ikon.ps1");
    if std::fs::write(&berkas_skrip, skrip).is_err() {
        return;
    }
    let _ = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&berkas_skrip)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nama_cache_aman() {
        assert_eq!(cache_name("tp:McAfee LiveSafe"), "tp_mcafee_livesafe.rgba");
        assert_eq!(cache_name("cortana-app"), "cortana-app.rgba");
    }

    #[test]
    fn konversi_bgra() {
        let mut data = vec![10, 20, 30, 255, 1, 2, 3, 4];
        bgra_ke_rgba(&mut data);
        assert_eq!(data, vec![30, 20, 10, 255, 3, 2, 1, 4]);
    }
}

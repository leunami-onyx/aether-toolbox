//! Scan device Windows lewat PowerShell dan CIM.
//! Win32_PnPEntity memberi status dan kode masalah,
//! Win32_PnPSignedDriver memberi versi driver terpasang.

#[cfg(windows)]
use crate::driver::model::parse_scan_json;
use crate::driver::model::{Device, SystemInfo};

#[cfg(windows)]
const SCAN_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$drivers = @{}
Get-CimInstance Win32_PnPSignedDriver | ForEach-Object {
    if ($_.DeviceID) { $drivers[$_.DeviceID.ToUpper()] = $_ }
}
$cs = Get-CimInstance Win32_ComputerSystem
$bios = Get-CimInstance Win32_BIOS
$produk = Get-CimInstance Win32_ComputerSystemProduct
$board = Get-CimInstance Win32_BaseBoard
$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$gpu = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Basic' } | Select-Object -First 1
if (-not $gpu) { $gpu = Get-CimInstance Win32_VideoController | Select-Object -First 1 }
$ramGb = if ($cs.TotalPhysicalMemory) { [math]::Round($cs.TotalPhysicalMemory / 1GB) } else { 0 }
$komputer = [PSCustomObject]@{
    Manufacturer    = [string]$cs.Manufacturer
    Model           = [string]$cs.Model
    BiosSerial      = [string]$bios.SerialNumber
    ProductSerial   = [string]$produk.IdentifyingNumber
    BaseBoardSerial = [string]$board.SerialNumber
    Windows         = ([string]$os.Caption + ' ' + [string]$os.Version + ' build ' + [string]$os.BuildNumber).Trim()
    Cpu             = [string]$cpu.Name
    Ram             = if ($ramGb -gt 0) { "$ramGb GB" } else { '' }
    Gpu             = [string]$gpu.Name
}
$hasil = foreach ($d in Get-CimInstance Win32_PnPEntity) {
    $drv = $drivers[$d.DeviceID.ToUpper()]
    $tanggal = ''
    if ($drv -and $drv.DriverDate) { $tanggal = $drv.DriverDate.ToString('yyyy-MM-dd') }
    [PSCustomObject]@{
        Name           = [string]$d.Name
        Class          = [string]$d.PNPClass
        Status         = [string]$d.Status
        ProblemCode    = [int]$d.ConfigManagerErrorCode
        InstanceId     = [string]$d.DeviceID
        HardwareIDs    = @($d.HardwareID | Where-Object { $_ })
        CompatibleIDs  = @($d.CompatibleID | Where-Object { $_ })
        DriverVersion  = if ($drv) { [string]$drv.DriverVersion } else { '' }
        DriverDate     = $tanggal
        DriverProvider = if ($drv) { [string]$drv.DriverProviderName } else { '' }
        InfName        = if ($drv) { [string]$drv.InfName } else { '' }
    }
}
# Daftar signed driver terpisah: join exact DeviceID di atas gagal
# untuk SoftwareComponent yang bentuk ID-nya beda segmen {GUID}#
# (SWD\DRIVERENUM), jadi Rust mencocokkan ulang secara longgar.
$signed = foreach ($s in Get-CimInstance Win32_PnPSignedDriver) {
    $tgl = ''
    if ($s.DriverDate) { $tgl = $s.DriverDate.ToString('yyyy-MM-dd') }
    [PSCustomObject]@{
        DeviceID       = [string]$s.DeviceID
        DeviceName     = [string]$s.DeviceName
        DriverVersion  = [string]$s.DriverVersion
        DriverDate     = $tgl
        DriverProvider = [string]$s.DriverProviderName
        InfName        = [string]$s.InfName
    }
}
[PSCustomObject]@{ Computer = $komputer; Devices = @($hasil); Drivers = @($signed) } | ConvertTo-Json -Depth 4 -Compress
"#;

#[cfg(windows)]
pub fn scan_devices(log: &mut dyn FnMut(&str)) -> Result<(SystemInfo, Vec<Device>), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    log("Scanning devices with PowerShell CIM");
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            SCAN_SCRIPT,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Cannot start PowerShell: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() || stdout.trim().is_empty() {
        return Err(format!(
            "Device scan failed (exit {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }
    let (system, devices) = parse_scan_json(&stdout)?;
    log(&format!("Scan found {} device(s)", devices.len()));
    Ok((system, devices))
}

#[cfg(not(windows))]
pub fn scan_devices(log: &mut dyn FnMut(&str)) -> Result<(SystemInfo, Vec<Device>), String> {
    log("Demo mode: real device scan only works on Windows");
    Ok((
        SystemInfo {
            manufacturer: "Acer".to_string(),
            model: "the test machine PT315-51 (DEMO)".to_string(),
            serial: "NHQ2XAA0012345678".to_string(),
            windows: "DEMO Windows 10 22H2 build 19045".to_string(),
            cpu: "DEMO Intel Core i5".to_string(),
            ram: "16 GB (DEMO)".to_string(),
            gpu: "DEMO NVIDIA GeForce GTX 1650".to_string(),
        },
        demo_devices(),
    ))
}

/// Contoh device untuk mode demo di luar Windows. Jelas
/// berlabel DEMO, tidak pernah ditampilkan sebagai hasil nyata.
#[cfg(not(windows))]
fn demo_devices() -> Vec<Device> {
    use crate::driver::model::DeviceStatus;
    let mk = |name: &str,
              class: &str,
              status: DeviceStatus,
              code: u32,
              hwid: &str,
              version: &str,
              provider: &str| Device {
        name: format!("DEMO: {}", name),
        class: class.to_string(),
        status,
        problem_code: code,
        instance_id: hwid.to_string(),
        hardware_ids: vec![hwid.to_string()],
        compatible_ids: Vec::new(),
        driver_version: version.to_string(),
        driver_date: "2025-11-20".to_string(),
        driver_provider: provider.to_string(),
        inf_name: "oem0.inf".to_string(),
    };
    vec![
        mk(
            "Unknown device",
            "",
            DeviceStatus::MissingDriver,
            28,
            "PCI\\VEN_8086&DEV_9D3A&SUBSYS_00000000&REV_21",
            "",
            "",
        ),
        mk(
            "NVIDIA GeForce GTX 1650",
            "Display",
            DeviceStatus::Ok,
            0,
            "PCI\\VEN_10DE&DEV_1F99&SUBSYS_3A2B1462&REV_A1",
            "32.0.15.9652",
            "NVIDIA",
        ),
        mk(
            "Realtek PCIe GbE Family Controller",
            "Net",
            DeviceStatus::Ok,
            0,
            "PCI\\VEN_10EC&DEV_8168&SUBSYS_00000000&REV_15",
            "10.68.815.2023",
            "Realtek",
        ),
    ]
}

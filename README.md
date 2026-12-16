# Aether Toolbox

One lightweight Rust executable for Windows 10/11 64-bit, from Aether Studio
by Imanuel.

**Tested on Windows 10 22H2** on Imanuel's Acer Predator Triton 300
(PT315-51). Aether Toolbox brings together the Unbloat debloater and the
Aether Driver list, and adds OEM companion apps and device information.
It succeeds the standalone [Unbloat](https://github.com/leunami-onyx/unbloat)
project, which is archived; Unbloat lives on as a module here.

## Modules

- **Unbloat**: removes bloatware for real, including Microsoft Edge, calms
  telemetry and background processes, downloads Brave from the official
  server, per-app uninstall, visible restore point control before applying.
  Fully manual, no presets. Items are labelled by tier and status.
- **Driver**: scans devices, checks every device against the Microsoft
  Update Catalog by exact hardware ID over direct HTTPS (no embedded
  browser), and lists installed versus available versions with the
  official download link for each candidate. Copy a link per driver or
  export the full list as text to `Downloads\AetherToolbox`. The app
  does not download, install, or uninstall drivers.
- **OEM Apps**: companion apps per brand and model from a curated catalog of
  official vendor links only. Brands without a catalog entry yet get a link
  to the vendor's official support page.
- **Device Info**: manufacturer, model, masked serial number
  (Show/Hide/Copy; Dell shows as Service Tag), Windows version, CPU, RAM,
  GPU, and a driver summary.
- **About**: version, module summary, technology, links, license, log
  location.

The interface is a full Aether skin, including a custom title bar: minimize,
maximize/restore, and close are drawn in the app theme. Drag the title bar to
move the window, double-click to maximize or restore, resize from any edge
or corner. English is the default language with a full Indonesian toggle.
Light and dark themes keep a stable layout.

## Windows Update modes (Unbloat module)

Four options, applied only after Apply and confirmation. The active mode is
detected from the registry; if it matches no mode exactly, the app says
Custom / unknown instead of guessing.

- **Normal**: Windows default. Updates and drivers download automatically,
  major upgrades are free. Applying this removes every Windows Update policy
  this app set.
- **Recommended Half**: Windows updates keep running, drivers do not
  download automatically, major upgrades are free.
- **Recommended Full**: security and quality updates keep running, drivers
  do not download automatically, and major upgrades (for example Windows 10
  to 11) are blocked by pinning the target release version.
- **Fully Off**: Windows Update is fully off. No security patches arrive in
  this mode. Fully reversible by applying Normal.

Recommended Half and Full pair with the Driver module: Windows Update skips
drivers, and the Driver module lists the official download links.

## Official sources and privacy

- Drivers come only from the Microsoft Update Catalog, matched by hardware
  ID.
- OEM apps come only from official vendor links. Predator Sense 3.00.3136
  for the Acer PT315-51 is shown with a warning: Acer removed version 3 from
  its support pages over a security vulnerability, so installing it is your
  choice.
- The serial number is never sent anywhere automatically, is masked in the
  log, and is only included on a vendor support page if you click that
  button and confirm a second time.
- Shared log: `%LOCALAPPDATA%\AetherToolbox\aether-toolbox.log`.
  OEM downloads go to `Downloads\AetherToolbox` with size and SHA256 in the
  log, and installers run only after your confirmation.

## Download

Get `aether-toolbox-0.3.3.exe` from the
[v0.3.3 release](https://github.com/leunami-onyx/aether-toolbox/releases/tag/v0.3.3).
No installer, no extra runtime. The app requests administrator rights on
start.

The executable is signed with a self-signed certificate (publisher
leunami-onyx), so Windows SmartScreen may warn that the publisher is not
verified. That is expected for a small independent tool. Verify the file
before running it:

- SHA256 (v0.3.3):
  `e0aaf0e66e80632774ceaea975e3cfb974dfb71d880f8f6b1c18c42dce7e594d`

## Technology

Rust, one executable, egui/eframe GUI. No installer, no embedded browser,
no bundled runtime. MIT license, Copyright (c) 2026 Imanuel.

## Honest limits of v0.3.3

- The OEM catalog grows in stages; not every model of every brand is covered
  yet.
- Driver catalog search reads the first page only (up to 25 candidates).
- The Driver module does not download, install, or uninstall drivers.
  It lists status and official download links, and exports that list
  as text.
- With the custom title bar, Windows snap (drag to screen edge, Win+arrow)
  may be less complete than with the standard title bar.

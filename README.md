# Aether Toolbox

One lightweight Rust executable for Windows 10/11 64-bit, from Aether Studio
by Imanuel.

**v0.4.4 is an Experimental pre-release.** Core modules were tested on
Windows 10/11 hardware. Cleanup disk scan and clean were proven on a real
machine on 2026-12-23; the rest of Cleanup and the v0.4.4 driver
optimal-candidate fixes are ready to test, not yet proven. Skip v0.4.1 for
context menu verb toggles: its scope `*` handling was unsafe (see
Honest limits).
Aether Toolbox brings together the Unbloat debloater and the
Aether Driver list, and adds OEM companion apps and device information.
It succeeds the standalone [Unbloat](https://github.com/leunami-onyx/unbloat)
project, which is archived; Unbloat lives on as a module here.

## Modules

- **Unbloat**: removes bloatware for real, including Microsoft Edge, calms
  telemetry and background processes, downloads Brave from the official
  server, per-app uninstall, visible restore point control before applying.
  Fully manual, no presets. Items are labelled by tier and status.
- **Driver**: scans devices and checks them against the Microsoft
  Update Catalog by exact hardware ID over direct HTTPS (no embedded
  browser), one query at a time with successful results cached for
  6 hours and inbox/virtual devices skipped, so repeated scans do
  not hammer the catalog into blocking. The goal is the most
  optimal driver that is not installed yet, not simply the highest
  catalog version: only an applicable, functional candidate newer
  than the bound installed driver counts as an update, exact SUBSYS
  matches beat generic VEN/DEV at the same version, and a candidate
  whose package was proven inapplicable (null INF, no model for
  this Windows build, unsigned) is recorded, stops counting as an
  update, and shows only as inactive info with the reason. Copy a
  link per driver, export the full list as text to
  `Downloads\AetherToolbox`, or clean install one driver at a time:
  the official catalog package is downloaded, SHA256-verified, and
  validated as functional, signed, and carrying a model for this
  device on this Windows build before anything is uninstalled.
  Ordinary hardware then uninstalls the old driver and its package
  first; software components stage and bind the new package first
  and remove the old package only after the bound version verifies.
  Success is only reported when the bound version is the target; a
  package that only staged in the driver store is reported as
  staged, not installed, and the old driver is restored. Critical
  devices (display, network, storage, keyboard, mouse, chipset)
  carry a hard warning and explicit confirmation before uninstall.
- **Cleanup**: disk cleaner with preview (fixed temp/cache categories
  only, paths validated, junction folders never followed, locked
  files skipped and reported) and a disk map of the largest folders,
  startup manager (Run and Run32 keys, Startup folder, logon tasks,
  third-party auto services) using the same StartupApproved switch
  as Task Manager, a reversible Game/Work speed profile (temporarily
  stops listed background services without forcing dependents and
  switches the power plan, Work restores both, state saved before
  any change), a context menu manager (per-user Blocked list for
  handlers, LegacyDisable for verbs, core verbs never offered), and
  winget upgrades with preview, manual upgrade-all, and an optional
  weekly scheduled upgrade (Sunday 10:00, RunLevel Highest/elevated)
  you can remove in the app. Everything is manual and every change
  is verified by read-back before success is reported. Toggles and
  profiles are reversible; disk cleaning and Recycle Bin emptying
  are permanent. Critical, security, VPN/network, and audio
  services are never offered for disabling. No background service,
  no shell replacement.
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

Five options, applied only after Apply and confirmation. The active mode is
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
- **No Auto Update**: nothing updates automatically. Windows Update
  automatic updates are off by policy, drivers and major upgrades are
  blocked, and Microsoft Store apps do not auto-download. Update
  services stay alive, so manual checks in Settings still work.
  Security patches only arrive when you check yourself. Fully
  reversible by applying Normal, which also removes the Store policy.
- **Fully Off**: Windows Update is fully off. No security patches arrive in
  this mode. Fully reversible by applying Normal.

Recommended Half and Full pair with the Driver module: Windows Update skips
drivers, and the Driver module lists official download links and clean
installs one driver at a time when you choose it.

## Official sources and privacy

- Drivers come only from the Microsoft Update Catalog, matched by hardware
  ID.
- OEM apps come only from official vendor links. One legacy Acer companion app is shown with a warning: Acer removed version 3 from
  its support pages over a security vulnerability, so installing it is your
  choice.
- The serial number is never sent anywhere automatically, is masked in the
  log, and is only included on a vendor support page if you click that
  button and confirm a second time.
- Shared log: `%LOCALAPPDATA%\AetherToolbox\aether-toolbox.log`.
  OEM downloads go to `Downloads\AetherToolbox` with size and SHA256 in the
  log, and installers run only after your confirmation.

## Download and install

v0.4.4 ships two files with the same binary inside:

- `aether-toolbox-0.4.4-setup.exe`: the installer. Run it and it
  installs Aether Toolbox to `Program Files\Aether Toolbox`, adds a
  Start Menu shortcut, asks whether you also want a Desktop shortcut,
  and registers an uninstall entry in Settings, Apps. Uninstalling
  from Settings removes the installed files and shortcuts.
- `aether-toolbox-0.4.4.exe`: the portable build. Run it from anywhere,
  nothing is installed.

No extra runtime either way. The app requests administrator rights on
start.

The executable is not code-signed, so Windows SmartScreen may warn
that the publisher is not verified. That is expected for a small
independent tool. Verify the file before running it:

- SHA256 (v0.4.4 setup): `c73189dddb7e83f9d105f16b376a419880c23bc3ad5f084f1826021322057d9f`
- SHA256 (v0.4.4 portable): `c73189dddb7e83f9d105f16b376a419880c23bc3ad5f084f1826021322057d9f`

## Technology

Rust, one executable, egui/eframe GUI. Installer and portable builds, no embedded browser,
no bundled runtime. MIT license, Copyright (c) 2026 Imanuel.

## Honest limits of v0.4.4

- Driver applicability is proven from the downloaded package
  itself, so a candidate can still appear as an update on the
  first scan; it is recorded as not applicable only after an
  install attempt downloads the package, validates it, and
  rejects it before uninstall. After that it no longer counts
  as an update. Catalog results are cached for 6 hours, so a
  brand-new catalog release can take that long to appear in
  automatic checks; Find driver always searches fresh. If the
  catalog blocks requests, the check stops early and says so
  instead of claiming everything is up to date.
- The Cleanup module is ready to test, not yet proven on a real
  machine. Skip v0.4.0 (false success reporting and unsafe edges,
  fixed in v0.4.1) and skip v0.4.1 context menu verb toggles: an
  audit found its scope `*` was passed to PowerShell as a wildcard,
  so scanning and toggling could expand across many HKCR keys
  instead of only the literal `*` key. v0.4.2 uses literal registry
  paths everywhere in Cleanup, records Game profile services that
  stop after the timeout for Work restore, persists the power plan
  switch before stopping services, writes backup/state JSON
  atomically, and shows a failed winget schedule check as unknown
  instead of off. None of that is proven on Windows yet. Disk
  cleaner only touches its fixed allowlist of temp and cache
  locations and deletes permanently; the Recycle Bin category
  empties files you already deleted, permanently. Startup impact
  is an estimate. The Game profile stops only its listed services,
  never forces dependents, saves state before changing anything,
  and keeps state for retry if a restore step fails. Context menu
  changes may need an Explorer restart or sign-in to show
  everywhere. winget silent upgrades can close apps being updated;
  unknown-version packages show in preview but are skipped by
  upgrade-all and the weekly schedule.
- The OEM catalog grows in stages; not every model of every brand is covered
  yet.
- Driver catalog search reads the first page only (up to 25 candidates).
- Clean install reverses the v0.3.3 list-only decision at Imanuel's
  direction on 2026-12-20. It is ready to test, not yet proven on a
  real driver: success requires the installed version to verify as
  the catalog target, failure shows a red banner naming the stage and
  restores the old driver from its exported backup. Uninstalling a
  display or network driver can blank the screen or drop the
  connection until the new driver binds.
- v0.3.5 fixed the black bar above the custom title bar on Windows 10.
  v0.3.6 removed maximize gaps but overlapped the taskbar, which
  Windows hid as if full-screen. v0.3.7 pinned the window to the
  work area but refused rects more than 32px past it, which the
  1366x768 test machine exceeded, so the taskbar stayed covered.
  v0.3.8 always pins a zoomed window exactly to the work area and
  answers WM_GETMINMAXINFO with the work area. Ready to test, not
  yet proven visually.
  `--install --yes` is fully silent.
- With the custom title bar, Windows snap (drag to screen edge, Win+arrow)
  may be less complete than with the standard title bar.

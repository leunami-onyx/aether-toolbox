# Changelog

## v0.4.4 (2026-12-23)

- Driver fixes from Imanuel's real 0.4.3 test on the the test machine
  the same night, plus his product direction: find the most
  optimal driver that is not installed yet, not simply the
  highest catalog version. Ready to test, not yet proven on
  Windows. Cleanup module and the small log panel are
  unchanged.
- INF model applicability is validated before backup or
  uninstall. The Realtek Audio Effects Component package
  12.0.6000.1905 passed 0.4.3 validation, then only staged
  as oem19.inf without binding: RealtekAPO.inf registers an
  empty ApoComponents.NTamd64.10.0...22000 models section
  and lists SWC\VEN_10EC&AID_0001 only under ...16299, so on
  Windows build 26300 the empty newer section wins and the
  package has no model for this build. The parser now reads
  [Manufacturer] models sections and TargetOSVersion
  decorations (NTamd64, NTamd64.10.0, ...<minimum build>,
  ..<maximum build>), applies the highest applicable
  section exactly like Windows, and requires the device
  HWID there. Unsigned packages without a CatalogFile are
  also rejected before uninstall.
- Optimal candidate selection: candidates are filtered
  first (not proven inapplicable or non-functional, signed
  package validation at install time, version truly newer
  than the bound installed driver), then the highest
  remaining version wins, with exact SUBSYS hardware match
  beating generic VEN/DEV at the same version. A candidate
  whose package was proven inapplicable (null INF, no model
  for this Windows build, unsigned) is recorded, no longer
  counts as need update, gets no install button, and only
  shows as inactive info with the reason. With no optimal
  candidate, the installed driver is reported up to date /
  optimal instead of forcing an update. Honest limit:
  applicability is proven from the downloaded package, so a
  candidate can still show as an update on the first scan
  and is only recorded as not applicable after an install
  attempt validates its package and rejects it before
  uninstall.
- SoftwareComponent install order: components are created
  by Windows from their parent/extension, so remove-device
  is no longer used for them. The new package is staged and
  bound while the component stays present, the bound
  version is verified, and only then is the old package
  removed from the driver store. Failure reports honestly
  that the new package was only staged (with its published
  oemNN.inf name), not installed, and restores the old
  driver. Ordinary hardware keeps the clean-install order:
  uninstall the old driver and its package first, one at a
  time, then install and verify.
- The catalog is no longer hammered: automatic checks run
  one query at a time with a delay, successful results are
  cached per hardware ID for 6 hours in
  %LOCALAPPDATA%\AetherToolbox\catalog-cache.json, manual
  Find driver bypasses the cache, inbox/virtual enumerators
  (ACPI_HAL, SW, PRINTENUM, STORAGE, MMDEVAPI, COMPUTER,
  UEFI, generic HID without a third-party VID, generic
  class codes) are skipped, querying stops after 3
  consecutive blocked pages, and failure logging is a short
  summary with a few examples instead of 55 full lines. The
  FAILED/INCOMPLETE banner from 0.4.3 stays.

## v0.4.3 (2026-12-23)

- Driver clean-install fixes from a real the test machine test the same
  night. Ready to test, not yet proven on Windows. Cleanup module
  and the small log panel are unchanged.
- Null INF packages are rejected before uninstall: the catalog
  package for Intel Management Engine Interface 9900.9.0.0 only
  contained NULL_HECISystem_wF.inf, a placeholder that installs
  no functional driver. Every INF is now analyzed after expand
  (NULL_* name, Needs=NO_DRV, or no source files and no
  CopyFiles/AddService means null), and only functional INFs
  whose DriverVer matches the catalog target may install.
- SoftwareComponent versions are read correctly: scan now merges
  the Win32_PnPSignedDriver list with loose instance matching
  (SWD\DRIVERENUM\{GUID}#... versus the same ID without the GUID
  segment), so Intel DAL reads 1.48.2026.223 and catalog
  1.46.2024.221 is no longer offered as an update. An unreadable
  installed version on a device that has a driver is now
  "installed version unknown": never counted as missing or as an
  update, and clean install stays disabled with the reason shown.
  Post-install verification uses the same loose matching, so an
  instance index change (&1 to &0) no longer reports a false
  'none'.
- No remove-device without a recovery path: OEM packages must
  export first, identified inbox packages stay in the store for
  scan recovery, additive install is only for devices with no
  driver at all, and an unidentified current package aborts
  before uninstall. A preflight also refuses candidates that are
  not newer than the known installed version.
- Catalog check failures are no longer swallowed: an unexpected
  or blocked catalog page (HTTP 200 with no result table) is an
  error instead of an empty success, every failed query is logged
  with its hardware ID and reason, and the summary counts
  succeeded/failed queries. All queries failing shows a red
  "Catalog check FAILED" banner and partial failure an incomplete
  banner; 0 updates from failed queries is never shown as up to
  date.

## v0.4.2 (2026-12-23)

- Audit fix release for the Cleanup module. Ready to test, not yet
  proven on a real Windows machine. Skip v0.4.1 context menu verb
  toggles (and v0.4.0 entirely).
- Context menu (high severity): scope `*` was passed to PowerShell
  as a wildcard, so the scan expanded across all HKCR subkeys and a
  verb toggle could write or delete LegacyDisable across many
  extensions. Scan and toggle now use -LiteralPath, and every other
  registry path construction in Cleanup (StartupApproved, Run keys,
  Startup folder, Blocked list) is literal-safe for names containing
  * ? [ ] too. Only the literal `*` key is scanned or toggled.
- Game/Work profile: a service still StopPending at the 10s timeout
  is re-checked; if it stopped late or is still stopping it is
  recorded for Work restore and reported as partial, not dropped.
  The power plan now switches first and scheme_switched=true is
  persisted to disk immediately after the verified switch, before
  services are stopped, closing the crash window where the plan had
  changed with no restore record.
- Backup/state JSON (startup-backup.json, speed-profile.json) is
  written atomically via temp file plus rename. A corrupt backup
  file is reported as an error and left untouched instead of being
  silently treated as empty; a corrupt profile state blocks Game
  and Work actions instead of being overwritten.
- winget: a failed weekly-schedule check now shows unknown with a
  retry button instead of off, so Schedule is not offered on a
  guess.
- No UI layout changes, no other features changed. 122 unit tests
  pass on the build machine; Windows behaviour is unproven until
  tested on a real machine.

## v0.4.1 (2026-12-21)

- Audit fix release for the Cleanup module. Skip v0.4.0: do not
  test its toggles or disk cleaning. v0.4.1 is ready to test, not
  yet proven on a real Windows machine.
- No more false success: PowerShell runs with
  ErrorActionPreference Stop, native exit codes (sc.exe, powercfg,
  winget) are checked, and every toggle, schedule, and profile
  step is verified by read-back before the log claims success.
  Failures and partial results are reported as they are.
- Startup: a service this app disables stays listed and Enable
  restores its original mode (auto or delayed-auto). Critical,
  security, VPN/network, and audio services are never offered for
  disabling; disabling a service or task needs a second click.
  32-bit Run entries now toggle StartupApproved Run32, so the same
  name in both Run keys no longer collides.
- Disk cleaner: category paths from environment variables are
  validated (absolute, not root, not the user folder, expected
  folder name) and refused with a visible note otherwise.
  Junction/reparse folders are never followed or deleted across;
  deletion is recursive in-app, freed size counts only files
  proven deleted. Recycle Bin emptying is labelled permanent and
  verified by before/after count.
- Game/Work profile: state is written before any change, services
  are stopped without forcing dependents, power plan switches are
  verified by GUID both ways, and a failed restore keeps its
  state so it can be retried instead of claiming success.
- winget: a failed check is shown as failed, never as up to date;
  upgrade results report the real exit code and installed count;
  the weekly schedule is verified by read-back, its RunLevel
  Highest (elevated) nature is stated in the UI with a second
  click to confirm, Remove is reachable without running Check
  first, and unknown-version packages are preview-only, skipped
  by upgrade-all and the schedule.
- Claims corrected: disk cleaning and Recycle Bin emptying are
  permanent, only toggles and profiles are reversible; the
  Windows 10 22H2 tested claim covers the core modules, not
  Cleanup.

## v0.4.0 (2026-12-21)

- New Cleanup module, clean-room features at Imanuel's direction:
  disk cleaner with preview over a fixed allowlist of temp/cache
  categories (locked files skipped and reported) plus a disk map
  of the largest folders; startup manager for Run keys, Startup
  folder, logon tasks, and third-party auto services using the
  StartupApproved switch, reversible; Game/Work speed profile that
  temporarily stops listed background services and switches the
  power plan, recording exactly what it stopped so Work restores
  it; context menu manager via the per-user Blocked list and
  LegacyDisable, core verbs never offered; winget upgrades with
  preview, manual upgrade-all, and an optional weekly scheduled
  upgrade removable in the app. No background service, no shell
  replacement, no irreversible purge, no VBS/Defender changes.
  Ready to test, not yet proven on a real machine.
- Log panels are small in every module (60-72px, was 98-168px)
  at Imanuel's direction, so content gets the space.
- Title bar navigation now has six modules; buttons narrowed so
  everything fits a 1366x768 work area with the taskbar visible.

## v0.3.8 (2026-12-20)

- Fix maximize still covering the taskbar on Windows 10, found by
  A v0.3.7 test on a 1366x768 laptop (taskbar 30px). The
  maximized window rect extends past the work area by the taskbar
  plus frame compensation, more than the 32px guard limit in
  v0.3.7, so the guard refused to pin it. The limit is gone: while
  zoomed the rect is always pinned exactly to the work area, and
  the window now subclasses WM_GETMINMAXINFO so Windows itself
  computes maximize as the work area instead of restoring a
  full-monitor rect. Default window height is now 700px so the
  window fits a 1366x768 work area. Ready to test, not yet proven
  visually.
- Download and clean install now sits beside Find driver in the
  action row and is always rendered: disabled with a hint before
  a candidate is picked, disabled with the honest reason for a
  same-or-older candidate, active for a newer candidate, with the
  same confirmation flow. Before, the button only rendered when a
  candidate was selected, so with no candidates it never appeared
  at all.

## v0.3.7 (2026-12-20)

- Fix maximize covering the taskbar on Windows 10: v0.3.6 frame
  compensation let the window rect overlap the taskbar and the shell
  read it as a full-screen app, hiding the taskbar. The guard now
  drops the resize frame only while maximized and pins the window
  rect exactly to the work area, so the client area fills the work
  area with no gaps, no black line, and no taskbar overlap. The
  resize frame returns on restore. Ready to test, not yet proven
  visually.
- Download and clean install is now visible without hunting: the
  button sits directly under the candidate list instead of below
  the download link, the candidate list height reserves room for it
  responsively (1366x768 included), and a same-or-older candidate
  shows an honest reason instead of a silently missing button.

## v0.3.6 (2026-12-20)

- Driver module gains Download and clean install, one driver at a
  time, reversing the v0.3.3 list-only decision at Imanuel's
  direction on 2026-12-20. Flow: download the official Microsoft
  Update Catalog package and verify its SHA256, expand it, export
  the old driver package as a recovery backup, create a restore
  point, uninstall the device and the old driver package, install
  the new driver, and verify the installed version. Success only
  when the installed version is exactly the target version; failure
  shows a red banner naming the stage and restores the old driver
  from the exported backup. Critical devices (display, network,
  storage, keyboard, mouse, chipset) require explicit confirmation
  after a hard warning. Ready to test, not yet proven on a real
  driver.
- Fix maximize gaps on Windows 10: the 0.3.5 taskbar trim removed
  Windows' resize-frame compensation, leaving left, right, and
  bottom gaps with a thin black frame line while the top was flush.
  The guard now pins the client area exactly to the work area and
  lets the window rect extend by the frame, the standard Windows
  compensation, without covering the taskbar. Ready to test, not
  yet proven visually.

## v0.3.5 (2026-12-20)

- Fix black bar above the custom title bar on Windows 10: winit 0.30
  leaves `WS_CAPTION | WS_BORDER` on undecorated windows and hides the
  non-client area via `WM_NCCALCSIZE`; some Windows 10 compositors
  still reserve that frame, offsetting the content under a black bar.
  A per-frame guard now strips the caption style (resize, snap, and
  window buttons kept) and trims a parked maximize clear of the
  taskbar. Ready to test, not yet proven visually on Imanuel's
  Windows 10 laptop.
- `--install --yes` is now fully silent (no success dialog), so
  scripted installs no longer hang on an invisible MessageBox.

## v0.3.4 (2026-12-20)

- New Windows Update mode, No Auto Update: automatic updates off by
  policy (NoAutoUpdate), drivers and major upgrades blocked, and
  Microsoft Store auto-download off, while update services stay alive
  for manual checks in Settings. Normal, Recommended Half, and
  Recommended Full remove these policies again, including the Store
  policy, so the mode is fully reversible. Active-mode detection
  recognizes the new mode.
- Real installer: `aether-toolbox-0.3.4-setup.exe` installs to
  Program Files with a Start Menu shortcut, an optional Desktop
  shortcut, and an uninstall entry in Settings, Apps. The portable
  exe remains available. Ready to test, not yet proven on Imanuel's
  Windows machine.

## v0.3.3 (2026-12-16)

- Driver module is now list and links only, per Imanuel: installed
  versus available versions from Microsoft Update Catalog, copy the
  official download link per driver, and Export text saves the full
  driver list with candidate versions, status, and download links to
  `Downloads\AetherToolbox\aether-toolbox-driver-list.txt`. Driver
  download, install, force install, and uninstall are removed.

## v0.3.2 (2026-12-16)

- Driver install now forces the selected package onto the exact
  device when pnputil adds it to the driver store but Windows
  keeps the current driver because the package ranks lower.
  First DiInstallDevice targets the device instance with the
  published INF and version from the compatible driver list,
  then UpdateDriverForPlugAndPlayDevices with INSTALLFLAG_FORCE
  for the exact hardware ID and selected INF. The old driver
  package is never deleted, forcing is skipped for a package
  older than the installed driver, and success still requires
  the read-back device version to match or increase. Failure
  stays a visible red result with the Windows error in the log.

## v0.3.1 (2026-12-15)

- Audit fixes before device testing, no new features. Install
  success now requires the read-back version to match the chosen
  package or increase; an INF change alone or a downgrade to a
  version that was not chosen is reported as not updated.
- Keyboard and Mouse device classes are critical for uninstall
  even when the device name does not say keyboard or mouse, for
  example a touchpad. The result banner and automatic rescan now
  happen after failure too, a rescan requested during a scan or
  driver action is queued instead of dropped, and install and
  uninstall can no longer run at the same time.
- Uninstall verification no longer passes when the verification
  query or pnputil /enum-drivers fails, package listing is matched
  as a whole token, and delete-package also fails if the device
  still reports the same driver. The extracted package folder is
  cleaned up on every exit path and catalog CAB file names are
  sanitized before writing to the work folder.

## v0.3.0 (2026-12-14)

- Driver install now really executes and proves it: administrator check,
  clean extraction, SHA256 check, the INF must match the device hardware
  ID, pnputil runs from System32, and success is only reported after the
  device driver version is read back and verified. A package that adds
  without updating the device is reported as not updated, with the reason
  in a visible result banner and the log.
- Restore point creation enables System Protection first and accepts a
  recent restore point when Windows enforces its 24 hour frequency limit.
  If no restore point is possible, pnputil is not run and the banner says so.
- New uninstall for one selected driver, like removing one bloatware
  item: provider, version, INF, class, and hardware ID shown first,
  device-only or delete-package choice, shared-package warning, inbox
  Microsoft packages cannot be deleted, critical drivers need an explicit
  acknowledgement, force is opt-in only, restore point first, and the
  result is verified and rescanned.

## v0.2.0 (2026-12-14)

- Driver module now checks every scanned device against Microsoft Update Catalog automatically, marking Needs update, Missing driver, and Up to date with installed vs available versions, plus filters for each state. Nothing installs by itself.

## v0.1.0 (2026-12-13)

First public release of Aether Toolbox, tested on Windows 10 22H2.

- Merged Unbloat v0.3.4 and Aether Driver v0.1.0 into one Rust executable
  with five modules: Unbloat, Driver, OEM Apps, Device Info, About.
- Full Aether skin including a custom title bar with themed minimize,
  maximize/restore, and close buttons.
- Windows Update menu rebuilt as four modes: Normal, Recommended Half,
  Recommended Full, and Fully Off, with active-mode detection from the
  registry.
- Driver search over direct HTTPS to the Microsoft Update Catalog by
  hardware ID, manual install with restore point and log.
- OEM companion apps catalog with official vendor links only, covering
  major brands with support-page fallback.
- Device Info with masked serial number that is never sent anywhere
  automatically.
- English default with a full Indonesian toggle, light and dark themes.

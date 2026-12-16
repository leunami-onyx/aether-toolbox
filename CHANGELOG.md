# Changelog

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

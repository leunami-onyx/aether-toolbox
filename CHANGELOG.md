# Changelog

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

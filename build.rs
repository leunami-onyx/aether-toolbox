// Ikon, info versi (publisher), dan manifest admin ke exe Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let versi = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("CompanyName", "leunami-onyx");
        res.set("ProductName", "Aether Toolbox");
        res.set(
            "FileDescription",
            "Aether Toolbox: Unbloat, Driver, Cleanup, OEM Apps, Device Info. Aether Studio by Imanuel",
        );
        res.set("LegalCopyright", "\u{00a9} 2026 leunami-onyx");
        res.set("OriginalFilename", "aether-toolbox.exe");
        res.set("InternalName", "aether-toolbox");
        res.set("FileVersion", &versi);
        res.set("ProductVersion", &versi);
        let mut bagian = versi.split('.').map(|s| s.parse::<u64>().unwrap_or(0));
        let major = bagian.next().unwrap_or(0);
        let minor = bagian.next().unwrap_or(0);
        let patch = bagian.next().unwrap_or(0);
        let numerik = (major << 48) | (minor << 32) | (patch << 16);
        res.set_version_info(winresource::VersionInfo::FILEVERSION, numerik);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, numerik);
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>"#,
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=gagal menyematkan resource exe: {}", e);
        }
    }
}

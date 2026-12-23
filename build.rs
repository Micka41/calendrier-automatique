//! Icône, version et manifeste de l'exécutable Windows.

/// Contrôles au style actuel de Windows (Common Controls 6), texte en UTF-8 et
/// netteté sur les écrans haute définition.
const MANIFESTE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="fr.mpicaud.CalendrierAuto" version="1.0.0.0"/>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
  </windowsSettings></application>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=assets/icone/calendrier.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icone/calendrier.ico");
    r.set("ProductName", "Calendrier Automatique");
    r.set("FileDescription", "Calendrier Automatique");
    r.set("LegalCopyright", "© 2026 Mickaël Picaud, GNU GPL v3");
    r.set_language(0x040C);
    r.set_manifest(MANIFESTE);
    if let Err(e) = r.compile() {
        println!("cargo:warning=icône Windows non intégrée : {e}");
    }
}

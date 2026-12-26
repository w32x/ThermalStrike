// idioma: Rust 2021, arquivo: gui/build.rs, alvo: Windows 11 x64
//! Manifesto embutido: sem ele o binário não acha `TaskDialogIndirect` no comctl32
//! (o gpui chama a API) e o Windows recusa abrir a janela. Fixa DPI por monitor e
//! o nível de execução em `asInvoker` — a instalação pede elevação só quando precisa.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/thermalstrike.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let saida = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifesto = saida.join("uxtu.manifest");
    let rc = saida.join("uxtu.rc");
    let icone = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("thermalstrike.ico");

    fs::write(&manifesto, manifesto_xml()).expect("manifesto");
    let manifesto_path = manifesto.to_string_lossy().replace('\\', "/");
    let icone_path = icone.to_string_lossy().replace('\\', "/");
    let rc_conteudo = format!("1 24 \"{manifesto_path}\"\n1 ICON \"{icone_path}\"\n");
    fs::write(&rc, rc_conteudo).expect("rc");

    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .expect("não foi possível embutir manifesto e ícone");
}

fn manifesto_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity type="win32" name="ThermalStrike" version="1.0.0.0" processorArchitecture="*"/>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#
    .to_string()
}

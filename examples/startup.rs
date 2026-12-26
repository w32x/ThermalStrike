// idioma: Rust 2021, arquivo: examples/startup.rs, alvo: Windows 11 x64
use thermalstrike::winapi;

fn main() {
    let subkey = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let valor = "UXTU-RS-TESTE";
    println!(
        "escrita={:?}",
        winapi::registry_escrever_string(
            winapi::HKEY_CURRENT_USER,
            subkey,
            valor,
            "\"C:\\Temp\\uxtu-rs.exe\" --minimized",
        )
    );
    println!("leitura={:?}", winapi::registry_string(winapi::HKEY_CURRENT_USER, subkey, valor));
    println!(
        "exclusao={:?}",
        winapi::registry_apagar_valor(winapi::HKEY_CURRENT_USER, subkey, valor)
    );
}

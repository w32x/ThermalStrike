// idioma: Rust 2021, arquivo: examples/apply.rs, alvo: Windows 11 x64
fn main() {
    let comando = thermalstrike::presets::presets_predefinidos()[0].comando();
    match thermalstrike::smu::aplicar_em_thread(comando) {
        Ok(linhas) => {
            for linha in linhas {
                println!("{linha}");
            }
        }
        Err(erro) => println!("ERRO: {erro}"),
    }
}

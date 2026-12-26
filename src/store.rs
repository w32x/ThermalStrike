// idioma: Rust 2021, arquivo: store.rs, alvo: Windows 11 x64
//! Persistência em %APPDATA%\ThermalStrike\config.json.
//! Migra automaticamente o config do nome antigo (UXTU-RS), sem apagar nada.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub verificar_pawnio_ao_iniciar: bool,
    pub instalar_pawnio_automaticamente: bool,
    pub aplicar_ao_iniciar: Option<String>,
    pub ultimo_premade: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            verificar_pawnio_ao_iniciar: true,
            instalar_pawnio_automaticamente: false,
            aplicar_ao_iniciar: None,
            ultimo_premade: "Extreme".into(),
        }
    }
}

fn base_appdata() -> PathBuf {
    let base = std::env::var("APPDATA")
        .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
    PathBuf::from(base)
}

pub fn diretorio() -> PathBuf {
    let caminho = base_appdata().join("ThermalStrike");
    let _ = std::fs::create_dir_all(&caminho);
    caminho
}

pub fn carregar_config() -> Config {
    let atual = diretorio().join("config.json");
    if !atual.is_file() {
        let antigo = base_appdata().join("UXTU-RS").join("config.json");
        if let Ok(texto) = std::fs::read_to_string(&antigo) {
            let _ = std::fs::write(&atual, &texto);
        }
    }
    std::fs::read_to_string(atual)
        .ok()
        // Editores e o PowerShell 5.1 gravam UTF-8 com BOM; o serde não aceita
        // o BOM à frente da chave e cairia no default, perdendo as opções.
        .map(|texto| texto.trim_start_matches('\u{feff}').to_owned())
        .and_then(|texto| serde_json::from_str(&texto).ok())
        .unwrap_or_default()
}

pub fn salvar_config(config: &Config) {
    if let Ok(texto) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(diretorio().join("config.json"), texto);
    }
}

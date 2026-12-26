// idioma: Rust 2021, arquivo: install.rs, alvo: Windows 11 x64
//! Instalação do PawnIO exatamente como o InstallPawnIO.xaml.cs do UXTU:
//! download de PawnIO_setup.exe para %TEMP% e execução `-install -silent` com
//! `runas`. O serviço do driver é instalado pelo próprio instalador.

use crate::pawnio::PawnIo;
use crate::winapi;
use std::path::PathBuf;

const URL: &str = "https://github.com/namazso/PawnIO.Setup/releases/latest/download/PawnIO_setup.exe";

pub fn caminho_installer() -> PathBuf {
    let temp = std::env::var("TEMP")
        .or_else(|_| std::env::var("TMP"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    temp.join("Universal_x86_Tuning_Utility").join("PawnIO_setup.exe")
}

pub fn instalar() -> Result<String, String> {
    let destino = caminho_installer();
    std::fs::create_dir_all(destino.parent().ok_or("sem diretório temporário")?)
        .map_err(|e| format!("criar diretório temporário: {e}"))?;

    let cliente = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| format!("cliente HTTP: {e}"))?;
    let resposta = cliente
        .get(URL)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("download do PawnIO: {e}"))?;
    let bytes = resposta.bytes().map_err(|e| format!("leitura do download: {e}"))?;
    std::fs::write(&destino, &bytes).map_err(|e| format!("gravar installer: {e}"))?;

    let arquivo = destino.to_string_lossy().into_owned();
    let resultado = winapi::executar_como_administrador(&arquivo, "-install -silent")
        .map_err(|e| format!("executar installer: {e}"));

    let _ = std::fs::remove_file(&destino);
    if let Some(pasta) = destino.parent() {
        if std::fs::read_dir(pasta).map(|mut i| i.next().is_none()).unwrap_or(false) {
            let _ = std::fs::remove_dir(pasta);
        }
    }

    match resultado {
        Ok(0) => Ok("PawnIO instalado. Pode ser necessário reiniciar o aplicativo ou o Windows.".into()),
        // 183 = ERROR_ALREADY_EXISTS: o setup encontra o serviço/driver já
        // registrado e aborta. Se a versão está no registry, a instalação já
        // está boa e o código não é falha.
        Ok(183) => {
            let versao = PawnIo::versao_instalada().or_else(|| {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                PawnIo::versao_instalada()
            });
            match versao {
                Some(v) => Ok(format!("PawnIO já estava instalado (v{v}); código 183 = serviço existente.")),
                None => Err("PawnIO installer retornou 183 (já existe), mas nenhuma versão foi encontrada no registry. Reinicie o Windows e tente novamente.".into()),
            }
        }
        Ok(codigo) => Err(format!("PawnIO installer terminou com código {codigo}.")),
        Err(erro) => Err(erro),
    }
}

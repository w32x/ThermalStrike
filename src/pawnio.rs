// idioma: Rust 2021, arquivo: pawnio.rs, alvo: Windows 11 x64
//! Cliente do dispositivo PawnIO: carrega o módulo RyzenSMU.bin e executa
//! funções pelo protocolo de 32 bytes de nome + N argumentos de 64 bits.
//! IOCTLs e layout copiados de AMDPawnIO.cs do UXTU original.

use crate::winapi::{self, INVALID_HANDLE_VALUE};
use std::ffi::c_void;

const DEVICE_TYPE: u32 = 41394 << 16; // 0xA1B2
const IOCTL_LOAD_BINARY: u32 = DEVICE_TYPE | (0x821 << 2); // 0xA1B22084
const IOCTL_EXECUTE_FN: u32 = DEVICE_TYPE | (0x841 << 2); // 0xA1B22104
const DEVICE_NOVO: &str = r"\\?\GLOBALROOT\Device\PawnIO";
const DEVICE_ANTIGO: &str = r"\\.\PawnIO";
const FUNCTION_NAME_BYTES: usize = 32;
const SHARE_READ_WRITE: u32 = 0x3;

pub struct PawnIo {
    handle: *mut c_void,
}

impl PawnIo {
    /// Versão lida do uninstall registry — o mesmo caminho usado pelo UXTU.
    pub fn versao_instalada() -> Option<String> {
        winapi::registry_string(
            winapi::HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO",
            "DisplayVersion",
        )
    }

    fn abrir_dispositivo() -> Result<*mut c_void, String> {
        let mut ultimo_erro = 0u32;
        for caminho in [DEVICE_NOVO, DEVICE_ANTIGO] {
            let nome = winapi::wide(caminho);
            let handle = unsafe {
                winapi::CreateFileW(
                    nome.as_ptr(),
                    winapi::GENERIC_READ | winapi::GENERIC_WRITE,
                    SHARE_READ_WRITE,
                    std::ptr::null_mut(),
                    winapi::OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                return Ok(handle);
            }
            ultimo_erro = unsafe { winapi::GetLastError() };
        }
        if ultimo_erro == 5 {
            Err("acesso negado ao dispositivo PawnIO — o app precisa rodar como administrador".into())
        } else {
            Err(format!("dispositivo PawnIO indisponível (Win32 {ultimo_erro}); instale o driver na aba Configurações"))
        }
    }

    pub fn carregar_modulo(modulo: &[u8]) -> Result<Self, String> {
        let handle = Self::abrir_dispositivo()?;
        let mut bytes = 0u32;
        let ok = unsafe {
            winapi::DeviceIoControl(
                handle,
                IOCTL_LOAD_BINARY,
                modulo.as_ptr() as *const c_void,
                modulo.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let erro = unsafe { winapi::GetLastError() };
            unsafe { winapi::CloseHandle(handle) };
            return Err(format!("falha ao carregar RyzenSMU.bin no PawnIO: erro Win32 {erro}"));
        }
        Ok(Self { handle })
    }

    /// Executa uma função do módulo carregado. Devolve no máximo `out_len` i64.
    pub fn executar(&self, nome: &str, args: &[i64], out_len: usize) -> Result<Vec<i64>, String> {
        let mut requisicao = vec![0u8; FUNCTION_NAME_BYTES + args.len() * 8];
        let nome_bytes = nome.as_bytes();
        let copiar = nome_bytes.len().min(FUNCTION_NAME_BYTES - 1);
        requisicao[..copiar].copy_from_slice(&nome_bytes[..copiar]);
        for (indice, arg) in args.iter().enumerate() {
            let inicio = FUNCTION_NAME_BYTES + indice * 8;
            requisicao[inicio..inicio + 8].copy_from_slice(&arg.to_le_bytes());
        }

        let mut resposta = vec![0u8; out_len * 8];
        let mut bytes = 0u32;
        let ok = unsafe {
            winapi::DeviceIoControl(
                self.handle,
                IOCTL_EXECUTE_FN,
                requisicao.as_ptr() as *const c_void,
                requisicao.len() as u32,
                resposta.as_mut_ptr() as *mut c_void,
                resposta.len() as u32,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(format!(
                "PawnIO executou '{nome}' com erro Win32 {}",
                unsafe { winapi::GetLastError() }
            ));
        }
        let quantos = (bytes as usize / 8).min(out_len).min(resposta.len() / 8);
        Ok(resposta[..quantos * 8]
            .chunks_exact(8)
            .map(|c| i64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect())
    }
}

impl Drop for PawnIo {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            unsafe { winapi::CloseHandle(self.handle) };
        }
    }
}

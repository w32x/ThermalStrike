// idioma: Rust 2021, arquivo: telemetry.rs, alvo: Windows 11 x64 / Rembrandt
//! Telemetria 100% nativa: tabela PM do SMU via PawnIO (tctl, potência e clock)
//! e GetSystemTimes para carga. Nenhum processo externo — sem terminal piscando.
//! Um handle PawnIO por thread de leitura, sem reload a cada segundo, e só uma
//! atualização DMA por amostra para não disputar o mutex PCI com o SMU.

use crate::pawnio::PawnIo;
use crate::winapi::{self, FileTime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

const MODULO: &[u8] = include_bytes!("../assets/pawnio/RyzenSMU.bin");
const INDICE_CLOCK_REMBRANDT: usize = 26; // 0x68: clock efetivo em MHz nesta tabela 0x45xxxx
static ULTIMOS_TEMPOS: Mutex<Option<(u64, u64)>> = Mutex::new(None);
thread_local! {
    static PAWN: RefCell<Option<PawnIo>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Telemetria {
    pub temp: Option<f32>,
    pub potencia: Option<f32>,
    pub clock: u32,
    pub carga: u32,
}

fn com_pawn<T>(operacao: impl Fn(&PawnIo) -> Result<T, String>) -> Result<T, String> {
    let primeira = PAWN.with(|celula| {
        if celula.borrow().is_none() {
            *celula.borrow_mut() = Some(PawnIo::carregar_modulo(MODULO)?);
        }
        let guarda = celula.borrow();
        operacao(guarda.as_ref().expect("módulo carregado"))
    });
    match primeira {
        Ok(valor) => Ok(valor),
        Err(erro) => {
            PAWN.with(|celula| *celula.borrow_mut() = None);
            PAWN.with(|celula| {
                *celula.borrow_mut() = Some(PawnIo::carregar_modulo(MODULO)?);
                let guarda = celula.borrow();
                operacao(guarda.as_ref().expect("módulo recarregado"))
            })
            .map_err(|_| erro)
        }
    }
}

fn indice_tctl(versao: u32) -> usize {
    match versao >> 16 {
        0x1E | 0x64 => 22,
        0x37 | 0x3F | 0x40 | 0x45 | 0x4C | 0x5D | 0x65 => 16,
        0x54 | 0x62 => 10,
        _ => 16,
    }
}

fn ler_tabela() -> Result<(u32, Vec<f32>), String> {
    let nome = winapi::wide("Global\\Access_PCI");
    let mutex = unsafe { winapi::CreateMutexW(std::ptr::null_mut(), 0, nome.as_ptr()) };
    if !mutex.is_null() && unsafe { winapi::WaitForSingleObject(mutex, 100) } != winapi::WAIT_OBJECT_0 {
        unsafe { winapi::CloseHandle(mutex) };
        return Err("mutex Access_PCI ocupado".into());
    }

    let resultado = com_pawn(|pawn| {
        let resolvido = pawn.executar("ioctl_resolve_pm_table", &[], 2)?;
        let versao = resolvido.first().copied().unwrap_or(0) as u32;
        pawn.executar("ioctl_update_pm_table", &[], 0)?;
        std::thread::sleep(Duration::from_millis(60));
        // 64 u64 = 512 bytes, cobre os índices 0..127 (usamos 1, 17 e 26).
        let palavras = pawn.executar("ioctl_read_pm_table", &[], 64)?;
        let mut floats = Vec::with_capacity(palavras.len() * 2);
        for palavra in palavras {
            floats.push(f32::from_le_bytes((palavra as u32).to_le_bytes()));
            floats.push(f32::from_le_bytes(((palavra >> 32) as u32).to_le_bytes()));
        }
        Ok((versao, floats))
    });

    if !mutex.is_null() {
        unsafe { winapi::ReleaseMutex(mutex) };
        unsafe { winapi::CloseHandle(mutex) };
    }
    resultado
}

/// Expõe os floats crus para diagnóstico de offset do modelo de tabela.
pub fn depurar() -> Vec<f32> {
    ler_tabela().map(|(_, floats)| floats).unwrap_or_default()
}

pub fn versao() -> u32 {
    ler_tabela().map(|(versao, _)| versao).unwrap_or(0)
}

fn util(valor: f32) -> Option<f32> {
    if valor.is_finite() && valor > 0.0 && valor < 1000.0 { Some(valor) } else { None }
}

fn ler_pm_table() -> Result<(f32, f32, u32), String> {
    let (versao, floats) = ler_tabela()?;
    // [16]=limite tctl, [17]=valor atual de tctl.
    let temp = floats.get(indice_tctl(versao) + 1).copied().and_then(util);
    let potencia = floats.get(1).copied().and_then(util);
    let clock = floats
        .get(INDICE_CLOCK_REMBRANDT)
        .copied()
        .filter(|v| v.is_finite() && *v > 100.0 && *v < 10_000.0)
        .map(|v| v as u32);
    Ok((temp.unwrap_or(0.0), potencia.unwrap_or(0.0), clock.unwrap_or(0)))
}

/// Carga de CPU por GetSystemTimes: (kernel+user-idle) entre duas amostras.
fn ler_carga() -> u32 {
    let mut ocioso = FileTime::default();
    let mut nucleo = FileTime::default();
    let mut usuario = FileTime::default();
    if unsafe { winapi::GetSystemTimes(&mut ocioso, &mut nucleo, &mut usuario) } == 0 {
        return 0;
    }
    let ocioso = ocioso.valor();
    let total = nucleo.valor().saturating_add(usuario.valor());
    let anterior = ULTIMOS_TEMPOS.lock().ok().and_then(|mut g| g.replace((ocioso, total)));
    match anterior {
        Some((idle_ant, total_ant)) if total > total_ant => {
            let ocupado = total.saturating_sub(total_ant).saturating_sub(ocioso.saturating_sub(idle_ant));
            let percentual = ocupado as f64 / (total - total_ant) as f64 * 100.0;
            percentual.clamp(0.0, 100.0) as u32
        }
        _ => 0,
    }
}

thread_local! {
    static PDH: RefCell<Option<(*mut std::ffi::c_void, *mut std::ffi::c_void)>> = const { RefCell::new(None) };
}

/// Clock efetivo real pelo contador PDH `% Processor Performance`, multiplicado
/// pelo clock base de CPUID 0x16. Não congela em ~300 MHz sob carga alta, ao
/// contrário do campo da PM table e de CallNtPowerInformation no Windows 11 23H2+.
fn ler_clock_pdh() -> Option<u32> {
    #[cfg(target_arch = "x86_64")]
    let base = std::arch::x86_64::__cpuid(0x16).ebx as f64;
    #[cfg(not(target_arch = "x86_64"))]
    let base = 0.0f64;
    if base < 100.0 {
        return None;
    }
    PDH.with(|celula| {
        if celula.borrow().is_none() {
            let mut query: *mut std::ffi::c_void = std::ptr::null_mut();
            let mut counter: *mut std::ffi::c_void = std::ptr::null_mut();
            let caminho = winapi::wide(r"\Processor Information(_Total)\% Processor Performance");
            unsafe {
                if winapi::PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0
                    || winapi::PdhAddEnglishCounterW(query, caminho.as_ptr(), 0, &mut counter) != 0
                {
                    return None;
                }
                // A primeira coleta só arma o contador: sem um intervalo até a
                // leitura seguinte o valor formatado sai 0 e a primeira amostra
                // cairia no clock da PM table, que em ocioso fica perto de
                // 300 MHz e puxava o começo do gráfico para o fundo.
                let _ = winapi::PdhCollectQueryData(query);
            }
            std::thread::sleep(Duration::from_millis(60));
            *celula.borrow_mut() = Some((query, counter));
        }
        let (query, counter) = (*celula.borrow())?;
        unsafe {
            if winapi::PdhCollectQueryData(query) != 0 {
                return None;
            }
            let mut valor = winapi::PdhFormattedCounterValue {
                format: 0,
                status: 0,
                valor: winapi::PdhFormattedCounterUnion { double_value: 0.0 },
            };
            if winapi::PdhGetFormattedCounterValue(counter, winapi::PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut valor) != 0 {
                return None;
            }
            let pct = valor.valor.double_value;
            if pct <= 0.0 || pct > 500.0 {
                return None;
            }
            Some((base * pct / 100.0) as u32)
        }
    })
}

/// Primeira leitura descartada: arma o contador PDH e o GetSystemTimes para
/// que a primeira amostra enviada à interface já tenha clock efetivo e carga
/// calculada, sem um degrau no arranque do gráfico.
pub fn aquecer() {
    let _ = ler();
}

pub fn ler() -> Telemetria {
    let (temp, potencia, clock_pm) = ler_pm_table().unwrap_or((0.0, 0.0, 0));
    let clock = ler_clock_pdh().unwrap_or(clock_pm);
    let carga = ler_carga();
    Telemetria {
        temp: if temp > 0.0 { Some(temp) } else { None },
        potencia: if potencia > 0.0 { Some(potencia) } else { None },
        clock,
        carga,
    }
}

// idioma: Rust 2021, arquivo: smu.rs, alvo: Windows 11 x64 / AMD Rembrandt (FP7)
//! Protocolo MP1/PSMU idêntico ao RyzenSmu.cs do UXTU: mailbox, argumentos de 6
//! dwords, polling da resposta e conversões de valores. Aplica os comandos que
//! isolam o thermal throttling e elevam STAPM/PPT/fast/slow/VRM.

use crate::pawnio::PawnIo;
use crate::winapi;
use std::ffi::c_void;
use std::time::{Duration, Instant};

const MODULO_RYZEN_SMU: &[u8] = include_bytes!("../assets/pawnio/RyzenSMU.bin");
const POLL_LIMIT: u32 = 8192;
const OK: u8 = 0x01;

// Endereços de FT6/FP7/FP8 não-Strix (7735HS/680M está aqui).
const MP1_MSG: u32 = 0x3B1_0528;
const MP1_RSP: u32 = 0x3B1_0578;
const MP1_ARG: u32 = 0x3B1_0998;
const PSMU_MSG: u32 = 0x03B1_0A20;
const PSMU_RSP: u32 = 0x03B1_0A80;
const PSMU_ARG: u32 = 0x03B1_0A88;

struct Mailbox {
    msg: u32,
    rsp: u32,
    arg: u32,
}

pub struct Smu {
    pawn: PawnIo,
    mp1: Mailbox,
    psmu: Mailbox,
    mutex: *mut c_void,
}

impl Smu {
    pub fn novo() -> Result<Self, String> {
        let pawn = PawnIo::carregar_modulo(MODULO_RYZEN_SMU)?;
        let nome = winapi::wide("Global\\Access_PCI");
        let mutex = unsafe { winapi::CreateMutexW(std::ptr::null_mut(), 0, nome.as_ptr()) };
        Ok(Self {
            pawn,
            mp1: Mailbox { msg: MP1_MSG, rsp: MP1_RSP, arg: MP1_ARG },
            psmu: Mailbox { msg: PSMU_MSG, rsp: PSMU_RSP, arg: PSMU_ARG },
            mutex,
        })
    }

    fn ler32(&self, registrador: u32) -> Result<u32, String> {
        let resultado = self.pawn.executar("ioctl_read_smu_register", &[registrador as i64], 1)?;
        Ok(resultado.first().copied().unwrap_or(0) as u32)
    }

    fn escrever32(&self, registrador: u32, valor: u32) -> Result<(), String> {
        self.pawn
            .executar("ioctl_write_smu_register", &[registrador as i64, valor as i64], 0)?;
        Ok(())
    }

    fn esperar_resposta(&self, rsp: u32) -> Result<u32, String> {
        let inicio = Instant::now();
        for indice in 0..POLL_LIMIT {
            let valor = self.ler32(rsp)?;
            if valor != 0 {
                return Ok(valor);
            }
            // Escada de yield/sleep: 8192 IOCTLs seguidos a fio travam o SMU e
            // o sistema sob contenção. Limite de parede de 200 ms, como G-Helper.
            if indice > 256 {
                std::thread::sleep(Duration::from_millis(1));
            } else if indice > 32 {
                std::thread::yield_now();
            }
            if inicio.elapsed() > Duration::from_millis(200) {
                break;
            }
        }
        Err("SMU não respondeu (timeout do mailbox)".into())
    }

    fn enviar(&self, mp1: bool, mensagem: u32, args: &mut [u32; 6]) -> Result<u8, String> {
        let mb = if mp1 { &self.mp1 } else { &self.psmu };

        if !self.mutex.is_null() {
            let espera = unsafe { winapi::WaitForSingleObject(self.mutex, 100) };
            if espera != winapi::WAIT_OBJECT_0 {
                return Err("mutex Global\\Access_PCI ocupado".into());
            }
        }

        let resultado = (|| -> Result<u8, String> {
            self.esperar_resposta(mb.rsp)?;
            self.escrever32(mb.rsp, 0)?;
            for (indice, valor) in args.iter().enumerate() {
                self.escrever32(mb.arg.wrapping_add(indice as u32 * 4), *valor)?;
            }
            self.escrever32(mb.msg, mensagem)?;
            let resposta = self.esperar_resposta(mb.rsp)?;
            if resposta > u8::MAX as u32 {
                return Err("resposta do SMU fora do intervalo de 1 byte".into());
            }
            let status = resposta as u8;
            if status == OK {
                for indice in 0..6 {
                    args[indice] = self.ler32(mb.arg.wrapping_add(indice as u32 * 4))?;
                }
            }
            Ok(status)
        })();

        if !self.mutex.is_null() {
            unsafe { winapi::ReleaseMutex(self.mutex) };
        }
        resultado
    }

    /// Tabela FT6/FP7/FP8. A ordem importa: UXTU tenta MP1 e depois RSMU quando
    /// o primeiro caminho não é aceito.
    fn alvos(comando: &str) -> Option<Vec<(bool, u32)>> {
        Some(match comando {
            "enable-feature" => vec![(true, 0x05)],
            "disable-feature" => vec![(true, 0x07)],
            "stapm-limit" => vec![(true, 0x14), (false, 0x31)],
            "fast-limit" => vec![(true, 0x15), (false, 0x32)],
            "slow-limit" => vec![(true, 0x16), (false, 0x33)],
            "slow-time" => vec![(true, 0x17), (false, 0x35)],
            "stapm-time" => vec![(true, 0x18), (false, 0x36)],
            "tctl-temp" | "tctl-limit" => vec![(true, 0x19)],
            "cHTC-temp" => vec![(true, 0x63), (false, 0x37)],
            "vrm-current" => vec![(true, 0x1a), (false, 0x38)],
            "vrmsoc-current" => vec![(true, 0x1b), (false, 0x39)],
            "vrmmax-current" => vec![(true, 0x1c), (false, 0x3a)],
            "vrmsocmax-current" => vec![(true, 0x1d), (false, 0x3b)],
            "psi0-current" => vec![(true, 0x1e), (false, 0x3c)],
            "psi0soc-current" => vec![(true, 0x1f), (false, 0x3d)],
            "skin-temp-limit" => vec![(true, 0x4a)],
            "max-performance" => vec![(true, 0x11)],
            "power-saving" => vec![(true, 0x12)],
            "gfx-clk" => vec![(false, 0x89)],
            "pbo-scalar" => vec![(false, 0x3e)],
            "get-pbo-scalar" => vec![(false, 0x0f)],
            "get-sustained-power-and-thm-limit" => vec![(true, 0x5f)],
            "apu-slow-limit" => vec![(true, 0x23), (false, 0x34)],
            "set-coper" => vec![(true, 0x4b), (false, 0x53)],
            "set-coall" => vec![(true, 0x4c), (false, 0x5d)],
            // UXTU 26.4.0: Rembrandt/PhoenixPoint ganharam estes opcodes MP1 de OC.
            "enable-oc" => vec![(true, 0x57)],
            "disable-oc" => vec![(true, 0x58)],
            "oc-clk" => vec![(true, 0x59)],
            "per-core-oc-clk" => vec![(true, 0x5a)],
            "apu-skin-temp" => vec![(true, 0x33)],
            "dgpu-skin-temp" => vec![(true, 0x34), (false, 0x92)],
            _ => return None,
        })
    }

    pub fn suporta(nome: &str) -> bool {
        Self::alvos(nome).is_some()
    }

    pub fn aplicar_comando(&self, nome: &str, valor: u32) -> Result<u8, String> {
        let alvos = Self::alvos(nome).ok_or_else(|| format!("comando SMU desconhecido: {nome}"))?;
        let mut ultimo = 0xFEu8;
        for (mp1, id) in alvos {
            let mut args = [0u32; 6];
            args[0] = valor;
            match self.enviar(mp1, id, &mut args) {
                Ok(OK) => return Ok(OK),
                Ok(status) => ultimo = status,
                Err(erro) => return Err(erro),
            }
        }
        Ok(ultimo)
    }

    /// Aplica uma string de comandos no formato RyzenAdj/UXTU. Com `rapido`,
    /// pula `Win-Power`/`Win-CPU`: é o ciclo de manutenção do SMU, que não
    /// precisa recriar o plano de energia e os ajustes de processador a cada
    /// 3 s.
    pub fn aplicar_string(&self, comando: &str, rapido: bool) -> Result<Vec<String>, String> {
        let mut log = Vec::new();
        let mut vistos: Vec<&str> = Vec::new();
        for token in comando.split_whitespace() {
            if vistos.contains(&token) {
                continue;
            }
            vistos.push(token);

            let (parte_nome, parte_valor) = match token.split_once('=') {
                Some((nome, valor)) => (nome, valor),
                None => (token, "0"),
            };
            let nome = parte_nome.trim_start_matches('-');

            if nome.contains("Win-Power") {
                if rapido {
                    continue;
                }
                let plano = parte_valor.parse::<u8>().unwrap_or(1);
                log.push(format!("Win-Power={plano}"));
                aplicar_plano_windows(plano)?;
                continue;
            }
            if nome.contains("Win-CPU") {
                if rapido {
                    continue;
                }
                log.push(format!("Win-CPU={parte_valor}"));
                aplicar_win_cpu(parte_valor);
                continue;
            }
            if !Self::suporta(nome) {
                log.push(format!("{nome} ignorado (sem opcode nesta família)"));
                continue;
            }

            let mut valor = if nome == "tctl-limit" {
                let bruto = parte_valor.parse::<u64>().unwrap_or(0);
                if bruto >= 1000 { (bruto / 1000) as u32 } else { bruto as u32 }
            } else {
                parte_valor.parse::<u32>().map_err(|_| format!("valor inválido em {token}"))?
            };
            if nome == "apu-skin-temp" || nome == "dgpu-skin-temp" {
                valor = valor.wrapping_mul(256);
            }
            let nome_smu = if nome == "tctl-limit" { "tctl-temp" } else { nome };
            let status = self.aplicar_comando(nome_smu, valor)?;
            let descricao = match status {
                OK => "ok",
                0xFE => "comando desconhecido",
                0xFD => "pré-requisito recusado",
                0xFC => "SMU ocupado",
                0xFF => "falhou",
                outro => return Err(format!("{nome_smu}: status inesperado 0x{outro:02X}")),
            };
            log.push(format!("{nome_smu}={valor} → {descricao}"));
        }
        Ok(log)
    }
}

impl Drop for Smu {
    fn drop(&mut self) {
        if !self.mutex.is_null() {
            unsafe { winapi::CloseHandle(self.mutex) };
        }
    }
}

const PLANO_POWERSAVER: &str = "961CC777-2547-4F9D-8174-7D86181b8A7A";
const PLANO_BALANCED: &str = "00000000-0000-0000-0000-000000000000";
const PLANO_HIGH: &str = "DED574B5-45A0-4F42-8737-46345C09C238";

fn aplicar_plano_windows(plano: u8) -> Result<(), String> {
    let guid = match plano {
        0 => PLANO_POWERSAVER,
        1 => PLANO_BALANCED,
        2 => PLANO_HIGH,
        _ => return Ok(()),
    };
    let guid = winapi::guid_de_texto(guid);
    winapi::definir_plano_sobreposto(&guid)
}

fn aplicar_win_cpu(valor: &str) {
    let partes: Vec<&str> = valor.split(',').collect();
    if partes.len() != 4 && partes.len() != 6 && partes.len() != 7 {
        return;
    }
    let numero = |i: usize| partes[i].parse::<i32>().ok();
    let (Some(boost), Some(max_state), Some(max_freq), Some(epp)) =
        (numero(0), numero(1), numero(2), numero(3))
    else {
        return;
    };
    let mut min_state = if partes.len() == 6 { numero(4) } else { None };
    let mut min_cores = if partes.len() == 6 { numero(5) } else { None };
    let max_cores = if partes.len() == 7 { numero(6) } else { None };
    if partes.len() == 7 {
        min_cores = numero(5);
    }
    if let Some(a) = min_state {
        min_state = Some(a.min(max_state));
    }
    if let (Some(a), Some(b)) = (min_cores, max_cores) {
        min_cores = Some(a.min(b));
    }
    aplicar_setting("PERFBOOSTMODE", boost, 0, 6);
    aplicar_setting("PROCTHROTTLEMIN", min_state.unwrap_or(-1), 0, 100);
    aplicar_setting("PROCTHROTTLEMAX", max_state, 1, 100);
    aplicar_setting("PROCFREQMAX", max_freq, 100, 64000);
    aplicar_setting("PERFEPP", epp, 0, 100);
    aplicar_setting("CPMINCORES", min_cores.unwrap_or(-1), 0, 100);
    aplicar_setting("CPMAXCORES", max_cores.unwrap_or(-1), 0, 100);
    powercfg(&["/setactive", "SCHEME_CURRENT"]);
}

fn aplicar_setting(alias: &str, valor: i32, minimo: i32, maximo: i32) {
    if valor < 0 {
        return;
    }
    let valor = valor.clamp(minimo, maximo).to_string();
    powercfg(&["/setacvalueindex", "SCHEME_CURRENT", "SUB_PROCESSOR", alias, &valor]);
    powercfg(&["/setdcvalueindex", "SCHEME_CURRENT", "SUB_PROCESSOR", alias, &valor]);
}

fn powercfg(args: &[&str]) {
    let _ = std::process::Command::new("powercfg.exe")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Aplica uma string de comandos numa thread própria: cada chamada abre e fecha
/// o dispositivo PawnIO, como o UXTU faz por ciclo de apply. Com `rapido`, só
/// os comandos do SMU vão para o firmware (sem `powercfg`).
pub fn aplicar_em_thread(comando: String, rapido: bool) -> Result<Vec<String>, String> {
    let smu = Smu::novo()?;
    smu.aplicar_string(&comando, rapido)
}

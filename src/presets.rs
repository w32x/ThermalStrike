// idioma: Rust 2021, arquivo: presets.rs, alvo: Windows 11 x64
//! Dois perfis: Extreme e Máximo. Valores em mW, °C e segundos, no formato de
//! string do RyzenAdj_To_UXTU.cs. Nenhum perfil reduz clock por temperatura.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub nome: String,
    pub tctl: u32,
    pub chtc: u32,
    pub skin: u32,
    pub stapm: u32,
    pub fast: u32,
    pub slow: u32,
    pub stapm_time: u32,
    pub slow_time: u32,
    pub vrm: u32,
    pub vrmmax: u32,
    pub vrmsoc: u32,
    pub vrmsocmax: u32,
    pub vrmgfx: u32,
    pub win_power: u8,
}

impl Preset {
    pub fn comando(&self) -> String {
        format!(
            "--tctl-temp={} --cHTC-temp={} --apu-skin-temp={} --stapm-limit={} --fast-limit={} \
             --stapm-time={} --slow-limit={} --slow-time={} --vrm-current={} --vrmmax-current={} \
             --vrmsoc-current={} --vrmsocmax-current={} --vrmgfx-current={} --Win-Power={}",
            self.tctl, self.chtc, self.skin, self.stapm, self.fast, self.stapm_time, self.slow,
            self.slow_time, self.vrm, self.vrmmax, self.vrmsoc, self.vrmsocmax, self.vrmgfx,
            self.win_power
        )
    }

    pub fn resumo(&self) -> String {
        format!(
            "{} / {} / {} W · tctl {} °C",
            self.stapm / 1000, self.fast / 1000, self.slow / 1000, self.tctl
        )
    }
}

pub const NOME_EXTREME: &str = "Extreme";

/// Extremo do ramo HS de PremadePresets.cs: 55/70/65 W, tctl 95 °C, skin 95 °C.
/// Máximo: teto de 100 °C e 70/85/70 W para não deixar margem ao SMU.
pub fn presets_predefinidos() -> [Preset; 2] {
    let vrm = 180_000;
    [
        Preset {
            nome: NOME_EXTREME.into(),
            tctl: 95,
            chtc: 95,
            skin: 95,
            stapm: 55_000,
            fast: 70_000,
            slow: 65_000,
            stapm_time: 64,
            slow_time: 128,
            vrm,
            vrmmax: vrm,
            vrmsoc: vrm,
            vrmsocmax: vrm,
            vrmgfx: vrm,
            win_power: 2,
        },
        Preset {
            nome: "Máximo".into(),
            tctl: 100,
            chtc: 100,
            skin: 100,
            stapm: 70_000,
            fast: 85_000,
            slow: 70_000,
            stapm_time: 64,
            slow_time: 128,
            vrm: 300_000,
            vrmmax: 300_000,
            vrmsoc: 300_000,
            vrmsocmax: 300_000,
            vrmgfx: 300_000,
            win_power: 2,
        },
    ]
}

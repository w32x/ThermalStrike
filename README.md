<p align="center">
  <img src="assets/thermalstrike-256.png" width="112" alt="Ícone do ThermalStrike: termômetro laranja em quadrado escuro">
</p>

<h1 align="center">ThermalStrike</h1>

<p align="center">
  Limites de temperatura e energia para APUs Ryzen mobile (Rembrandt) no Windows 11: leitura do SMU pelo PawnIO e reaplicação do perfil a cada 3 segundos.
</p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=white">
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows%2011-x64-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="egui 0.36.2" src="https://img.shields.io/badge/egui-0.36.2-FF6B2B?style=flat-square">
  <img alt="Licença GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-3DA639?style=flat-square">
  <a href="https://github.com/w32x/ThermalStrike"><img alt="GitHub w32x" src="https://img.shields.io/badge/GitHub-w32x-181717?style=flat-square&logo=github&logoColor=white"></a>
  <a href="https://github.com/w32x/ThermalStrike/stargazers"><img alt="Estrelas no GitHub" src="https://img.shields.io/github/stars/w32x/ThermalStrike?style=flat-square&label=estrelas&color=FF6B2B&logo=github&logoColor=white"></a>
</p>

## O que é

ThermalStrike lê os sensores da APU direto do SMU: temperatura (`tctl`), potência e clock efetivo saem da tabela PM pelo PawnIO, e a carga da CPU vem de `GetSystemTimes`. Nenhum processo externo é chamado a cada leitura, então nada de terminal piscando. Com esses dados na tela, o app envia ao SMU os limites do perfil escolhido: STAPM, FAST e SLOW em mW, tetos `tctl`, `cHTC` e skin em °C, limites de VRM em mA, tempos em segundos e `Win-Power`.

O firmware volta aos limites de fábrica quando o PC fica ocioso, então o perfil ativo é reenviado ao SMU a cada 3 segundos, independente do clock lido. Nenhum perfil baixa clock por temperatura: o que está aplicado é sempre o perfil escolhido na tela. O módulo SMU `RyzenSMU.bin` vai embutido no executável pelo `include_bytes!`.

Para ler e escrever no SMU, o app usa o PawnIO: baixa o `PawnIO_setup.exe` oficial e roda `-install -silent` via `runas`. O manifesto do app é `asInvoker`: o UAC só aparece na hora de instalar o driver.

## Funcionalidades

- **BOOST**: botão `OVERCLOCK` que aplica e mantém o perfil, gráfico de amostras ao vivo (temperatura, potência, clock) e leitura da telemetria.
- **SETTINGS**: escolha entre os perfis predefinidos, instalação do PawnIO (`Instalar / reinstalar`), aplicar perfil ao iniciar, verificação automática do driver e seleção do último perfil usado.
- **Perfis predefinidos**:
  - **Extreme**: 55 / 70 / 65 W (STAPM / FAST / SLOW), `tctl` 95 °C, skin 95 °C.
  - **Máximo**: 70 / 85 / 70 W, teto de 100 °C.
- **Bandeja e segundo plano**: fecha para a bandeja, opção de iniciar minimizado e processo em `HIGH_PRIORITY_CLASS` para a interface responder com CPU em 100%.
- **Configuração**: `%APPDATA%\ThermalStrike\config.json`. Na primeira execução, um `config.json` existente em `%APPDATA%\UXTU-RS` é copiado para lá, sem apagar o antigo.

## Como usar

1. Requisitos: Windows 11 x64 em APU Ryzen da família Rembrandt e privilégios de administrador para instalar o driver.
2. **PawnIO**: abra SETTINGS e clique em `Instalar / reinstalar`, ou marque a instalação automática. O app baixa `PawnIO_setup.exe` de `github.com/namazso/PawnIO.Setup` para `%TEMP%\Universal_x86_Tuning_Utility\` e executa `-install -silent` via `runas`.
3. Em **BOOST**, escolha o perfil e acione `OVERCLOCK`. Enquanto estiver ligado, o perfil é reaplicado a cada 3 segundos.
4. Desativando o modo, o app para de reenviar e o firmware volta aos limites de fábrica; os valores podem retornar ao repouso em segundos.
5. Para abrir direto na bandeja:

```powershell
.\ThermalStrike.exe --minimized
```

## Como compilar

Pré-requisitos: Windows 11 x64, Rust com alvo MSVC e Visual Studio Build Tools (workload C++).

```powershell
cargo build --release
```

O executável sai em `target\release\ThermalStrike.exe`. O `build.rs` embute o manifesto (DPI por monitor `PerMonitorV2`, `comctl32` v6, execução `asInvoker`) e o ícone `assets/thermalstrike.ico`. `assets/pawnio/RyzenSMU.bin` entra no binário por `include_bytes!`.

## Estrutura

```text
ThermalStrike/
├─ assets/
│  ├─ icons/                ícones das telas
│  ├─ pawnio/RyzenSMU.bin   tabela PM do SMU embutida no exe
│  ├─ thermalstrike.ico     ícone do exe
│  └─ thermalstrike-256.png     imagem deste README
├─ examples/                exemplos de apoio (sondar SMU e telemetria)
├─ src/
│  ├─ app.rs                telas BOOST e SETTINGS, laço de 120 ms
│  ├─ telemetry.rs          leitura do SMU pelo PawnIO + GetSystemTimes
│  ├─ smu.rs                envelopes e chamadas ao SMU
│  ├─ pawnio.rs             driver e módulo
│  ├─ install.rs            instalação do PawnIO
│  ├─ presets.rs            perfis Extreme e Máximo
│  ├─ store.rs              config em %APPDATA%\ThermalStrike
│  ├─ grafico.rs            histórico de amostras
│  ├─ bandeja.rs            ícone na bandeja
│  ├─ winapi.rs             chamadas Win32
│  ├─ backdrop.rs, componentes.rs, icones.rs, tema.rs   interface (egui)
│  ├─ lib.rs
│  └─ main.rs
├─ build.rs                 manifesto e ícone do executável
└─ Cargo.toml
```

## English

ThermalStrike is a native Windows 11 app in Rust and egui for AMD Ryzen mobile APUs (Rembrandt): it reads temperature, power and clocks from the SMU through PawnIO and reapplies the STAPM/FAST/SLOW profile every 3 seconds, because the firmware goes back to stock when the PC idles. Profiles Extreme (55/70/65 W, 95 °C cap) and Maximum (70/85/70 W, 100 °C cap). No Electron and no web runtime: a single .exe calling Win32 directly. See the Portuguese sections above for the full details.

<p align="center">Feito por <a href="https://github.com/w32x">@w32x</a> · outros apps: <a href="https://github.com/w32x/ThermalStrike">ThermalStrike</a> · <a href="https://github.com/w32x/ByteClean">ByteClean</a> · <a href="https://github.com/w32x/OptiScaler">OptiScaler</a> · <a href="https://github.com/w32x/WinBoot">WinBoot</a> · <a href="https://w32x.github.io/">site</a></p>

<p align="center">Se este app te poupou tempo, deixa uma estrela no repositório: <a href="https://github.com/w32x/ThermalStrike/stargazers">github.com/w32x/ThermalStrike</a>.</p>

// idioma: Rust 2021, arquivo: app.rs, alvo: Rust egui/eframe 0.36.2 / Windows 11 x64
//! A casca do port: duas abas — Boost (botão OVERCLOCK) e Configurações.
//! A lógica é a mesma da versão GPUI: telemetria por thread, canal de eventos
//! drenado a cada 120 ms, aplicação pelo SMU. Nada reduz clock por temperatura:
//! o perfil aplicado é sempre o escolhido em tela.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    Align, Color32, CursorIcon, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};

use crate::backdrop;
use crate::bandeja;
use crate::componentes::{self, botao_pequeno, TipoBotao};
use crate::grafico::{self, Amostra};
use crate::icones::{self, Glifo};
use crate::pawnio::PawnIo;
use crate::presets::{self, Preset};
use crate::smu;
use crate::store::{self, Config};
use crate::telemetry::{self, Telemetria};
use crate::tema::{self, *};
use crate::winapi;

/// O firmware volta aos limites de fábrica quando o PC fica ocioso; o perfil
/// escolhido é reenviado ao SMU a cada 3 s, independente do clock lido.
const CICLO_REAPLICAR: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Secao {
    Boost,
    Configuracoes,
}

impl Secao {
    fn rotulo(self) -> &'static str {
        match self {
            Self::Boost => "BOOST",
            Self::Configuracoes => "SETTINGS",
        }
    }
}

#[derive(Clone, Debug)]
enum Evento {
    Aplicado {
        silencioso: bool,
    },
    FalhaAplicar {
        erro: String,
        silencioso: bool,
    },
    Instalado,
    FalhaInstalar,
    Metricas(Telemetria),
}

#[derive(Clone, Debug, Default)]
enum Feedback {
    #[default]
    Idle,
    Applying,
    Failed(String),
}

pub struct UxtuApp {
    secao: Secao,
    ocupado: bool,
    versao_pawnio: Option<String>,
    premades: [Preset; 2],
    perfil: usize,
    metricas: Telemetria,
    historico: Vec<Amostra>,
    feedback: Feedback,
    monitor_iniciado: bool,
    config: Config,
    pendente_inicio: bool,
    inicio: Instant,
    proximo_ciclo: Option<Instant>,
    auto_instalar: bool,
    tx: Sender<Evento>,
    rx: Arc<Mutex<Receiver<Evento>>>,
    dreno_iniciado: bool,
    saindo: bool,
}

impl UxtuApp {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let versao_pawnio = PawnIo::versao_instalada();
        let config = store::carregar_config();
        let premades = presets::presets_predefinidos();
        let perfil = premades
            .iter()
            .position(|p| p.nome == config.ultimo_premade)
            .unwrap_or(0);
        let auto_instalar = config.verificar_pawnio_ao_iniciar
            && config.instalar_pawnio_automaticamente
            && versao_pawnio.is_none();
        let aplicar_ao_iniciar = config.aplicar_ao_iniciar.clone();
        // Migra a inicialização automática do nome antigo para o novo valor.
        if winapi::registry_string(winapi::HKEY_CURRENT_USER, Self::RUN_SUBKEY, "UXTU-RS").is_some() {
            let exe = std::env::current_exe().unwrap_or_default();
            let comando = format!("\"{}\" --minimized", exe.to_string_lossy());
            let _ = winapi::registry_escrever_string(
                winapi::HKEY_CURRENT_USER,
                Self::RUN_SUBKEY,
                Self::RUN_VALUE,
                &comando,
            );
            let _ = winapi::registry_apagar_valor(
                winapi::HKEY_CURRENT_USER,
                Self::RUN_SUBKEY,
                "UXTU-RS",
            );
        }
        Self {
            secao: Secao::Boost,
            ocupado: false,
            versao_pawnio,
            premades,
            perfil,
            metricas: Telemetria::default(),
            historico: Vec::new(),
            feedback: Feedback::Idle,
            monitor_iniciado: false,
            config,
            pendente_inicio: aplicar_ao_iniciar.is_some(),
            inicio: Instant::now(),
            // Como o `autoReapply` do UXTU, que começa na criação da janela:
            // o último preset salvo é reenviado a cada 3 s desde a abertura,
            // sem precisar de um apply manual antes.
            proximo_ciclo: Some(Instant::now() + CICLO_REAPLICAR),
            auto_instalar,
            tx,
            rx: Arc::new(Mutex::new(rx)),
            dreno_iniciado: false,
            saindo: false,
        }
    }

    /// Índice do perfil escolhido para aplicar ao iniciar, se houver.
    fn indice_inicio(&self) -> Option<usize> {
        let nome = self.config.aplicar_ao_iniciar.as_deref()?;
        self.premades
            .iter()
            .position(|p| p.nome.eq_ignore_ascii_case(nome))
    }

    /// Drena o canal de eventos (thread de telemetria / SMU) sem bloquear.
    fn drenar(&mut self) {
        let mut eventos = Vec::new();
        if let Ok(guard) = self.rx.lock() {
            while let Ok(evento) = guard.try_recv() {
                eventos.push(evento);
            }
        }
        for evento in eventos {
            self.receber(evento);
        }
    }

    fn receber(&mut self, evento: Evento) {
        match evento {
            Evento::Metricas(metricas) => {
                self.metricas = metricas;
                // Só entra no gráfico a amostra com os dois sensores válidos:
                // uma leitura vazia (tctl ou clock em 0) no arranque puxava a
                // curva para o fundo no início do traçado.
                if let Some(temp) = metricas.temp {
                    if metricas.clock > 0 {
                        self.historico.push(Amostra {
                            temp,
                            clock: metricas.clock,
                            carga: metricas.carga as f32,
                            potencia: metricas.potencia.unwrap_or(0.0),
                        });
                        if self.historico.len() > 60 {
                            self.historico.remove(0);
                        }
                    }
                }
            }
            Evento::Aplicado { silencioso } => {
                self.ocupado = false;
                if !silencioso {
                    self.feedback = Feedback::Idle;
                }
            }
            Evento::FalhaAplicar { erro, silencioso } => {
                self.ocupado = false;
                if !silencioso {
                    self.feedback = Feedback::Failed(erro);
                }
            }
            Evento::Instalado => {
                self.ocupado = false;
                self.versao_pawnio = PawnIo::versao_instalada();
            }
            Evento::FalhaInstalar => {
                self.ocupado = false;
                self.feedback = Feedback::Failed("falha ao instalar o PawnIO".into());
            }
        }
    }

    fn iniciar_dreno(&mut self) {
        if self.dreno_iniciado {
            return;
        }
        self.dreno_iniciado = true;
        if !self.monitor_iniciado {
            self.monitor_iniciado = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                // A janela pinta antes de qualquer IOCTL/registry pesado.
                std::thread::sleep(Duration::from_millis(600));
                // Arma PDH e GetSystemTimes uma vez: sem isso a primeira
                // amostra sairia com clock da PM table (ocioso) e carga 0,
                // deixando o começo do gráfico com um degrau.
                telemetry::aquecer();
                // Espera um intervalo real antes da primeira amostra: carga e
                // clock são deltas entre duas coletas.
                std::thread::sleep(Duration::from_millis(400));
                let mut proximo = Instant::now();
                loop {
                    let metricas = telemetry::ler();
                    if tx.send(Evento::Metricas(metricas)).is_err() {
                        break;
                    }
                    // Cadência fixa de 1 s: o tempo de leitura é descontado,
                    // então o ciclo não vira 1 s + latência da WMI/SMU.
                    proximo += Duration::from_secs(1);
                    let agora = Instant::now();
                    if proximo > agora {
                        std::thread::sleep(proximo - agora);
                    } else {
                        proximo = agora + Duration::from_secs(1);
                    }
                }
            });
        }
        if self.auto_instalar {
            self.auto_instalar = false;
            self.instalar_pawnio();
        }
    }

    fn aplicar(&mut self, comando: String, silencioso: bool) {
        if self.ocupado {
            return;
        }
        self.ocupado = true;
        self.proximo_ciclo = Some(Instant::now() + CICLO_REAPLICAR);
        if !silencioso {
            self.feedback = Feedback::Applying;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            // O ciclo de manutenção (silencioso) reenvia só os comandos do
            // SMU; plano de energia e Win-CPU ficam para o apply manual.
            let evento = match smu::aplicar_em_thread(comando, silencioso) {
                Ok(_) => Evento::Aplicado { silencioso },
                Err(erro) => Evento::FalhaAplicar { erro, silencioso },
            };
            let _ = tx.send(evento);
        });
    }

    fn aplicar_premade(&mut self, indice: usize) {
        let indice = indice.min(self.premades.len() - 1);
        self.perfil = indice;
        let preset = self.premades[indice].clone();
        self.config.ultimo_premade = preset.nome.clone();
        self.salvar_config();
        self.aplicar(preset.comando(), false);
    }

    fn instalar_pawnio(&mut self) {
        if self.ocupado {
            return;
        }
        self.ocupado = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let evento = match crate::install::instalar() {
                Ok(_) => Evento::Instalado,
                Err(_) => Evento::FalhaInstalar,
            };
            let _ = tx.send(evento);
        });
    }

    fn salvar_config(&mut self) {
        store::salvar_config(&self.config);
    }

    const RUN_SUBKEY: &'static str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &'static str = "ThermalStrike";

    fn startup_ativo() -> bool {
        winapi::registry_string(winapi::HKEY_CURRENT_USER, Self::RUN_SUBKEY, Self::RUN_VALUE).is_some()
    }

    fn alternar_startup(&mut self) {
        let erro = if Self::startup_ativo() {
            winapi::registry_apagar_valor(winapi::HKEY_CURRENT_USER, Self::RUN_SUBKEY, Self::RUN_VALUE).err()
        } else {
            let exe = std::env::current_exe().unwrap_or_default();
            let comando = format!("\"{}\" --minimized", exe.to_string_lossy());
            winapi::registry_escrever_string(
                winapi::HKEY_CURRENT_USER,
                Self::RUN_SUBKEY,
                Self::RUN_VALUE,
                &comando,
            )
            .err()
        };
        if let Some(erro) = erro {
            self.feedback = Feedback::Failed(format!("inicialização: {erro}"));
        }
    }

    fn definir_inicio(&mut self, indice: Option<usize>) {
        self.config.aplicar_ao_iniciar = indice.map(|i| self.premades[i].nome.clone());
        self.salvar_config();
    }

    fn alternar(&mut self, qual: u8) {
        match qual {
            0 => self.config.verificar_pawnio_ao_iniciar = !self.config.verificar_pawnio_ao_iniciar,
            1 => {
                self.config.instalar_pawnio_automaticamente =
                    !self.config.instalar_pawnio_automaticamente
            }
            2 => {
                self.alternar_startup();
                return;
            }
            _ => return,
        }
        self.salvar_config();
    }

    /// Tudo que roda a cada quadro, mesmo com a janela escondida na bandeja.
    fn tarefas(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(120));
        self.iniciar_dreno();
        self.drenar();

        // Aplicação inicial adiada: a janela pinta primeiro, mesmo com a CPU a 100%.
        if self.pendente_inicio && self.inicio.elapsed() >= Duration::from_millis(1500) {
            self.pendente_inicio = false;
            if let Some(indice) = self.indice_inicio() {
                self.aplicar_premade(indice);
            }
        }

        // Manutenção do perfil: reenvia os limites do perfil escolhido a cada
        // 3 s, sem esperar o clock cair. Pula o ciclo se um apply já está em
        // curso; o próximo tiro fica 3 s depois do fim.
        if !self.ocupado {
            if let Some(alvo) = self.proximo_ciclo {
                if Instant::now() >= alvo {
                    self.proximo_ciclo = Some(Instant::now() + CICLO_REAPLICAR);
                    let comando = self.premades[self.perfil].comando();
                    self.aplicar(comando, true);
                }
            }
        }

        // Bandeja: o ícone pede mostrar, aplicar um perfil ou sair.
        if bandeja::pegar_mostrar() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(indice) = bandeja::pegar_aplicar() {
            self.aplicar_premade(indice);
        }
        if bandeja::pegar_sair() {
            self.saindo = true;
            bandeja::remover();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Minimizar e fechar escondem a janela; a bandeja a traz de volta.
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        if !self.saindo && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn trilho(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let largura = ui.available_width();
        ui.add_space(4.0);

        for (indice, secao) in [Secao::Boost, Secao::Configuracoes].into_iter().enumerate() {
            if indice > 0 {
                ui.add_space(10.0);
            }
            let ativo = self.secao == secao;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(largura, 40.0), Sense::click());
            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let sobre = resp.hovered();
                if ativo {
                    painter.rect_filled(rect, 8, pressionado());
                } else if sobre {
                    painter.rect_filled(rect, 8, componentes::tint(rotulo(), 0.09));
                }
                let barra = Rect::from_min_size(
                    egui::pos2(rect.left() + 12.0, rect.center().y - 9.0),
                    Vec2::new(3.0, 18.0),
                );
                painter.rect_filled(
                    barra,
                    0,
                    if ativo {
                        amarelo()
                    } else if sobre {
                        rotulo_secundario()
                    } else {
                        separador()
                    },
                );
                let x = barra.right() + 12.0;
                let cor_rot = if ativo || sobre {
                    rotulo()
                } else {
                    rotulo_secundario()
                };
                let rot = painter.layout_no_wrap(secao.rotulo().to_owned(), semibold(14.0), cor_rot);
                painter.galley(
                    egui::pos2(x, rect.center().y - componentes::centro_visual(&rot)),
                    rot,
                    cor_rot,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.secao = secao;
            }
        }

        let sobra = ui.available_height() - 15.0;
        if sobra > 0.0 {
            ui.add_space(sobra);
        }
        ui.add(
            egui::Label::new(
                RichText::new("RYZEN 7 7735HS")
                    .font(mono_bold(11.0))
                    .color(rotulo_terciario()),
            )
            .selectable(false),
        );
    }

    fn pagina_boost(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let largura = ui.available_width();
        let t = self.metricas.temp.unwrap_or(0.0);
        let clk = self.metricas.clock;
        let carga = self.metricas.carga;
        let watts = self.metricas.potencia.unwrap_or(0.0);
        let temp_cor = if t >= 80.0 { magenta() } else { amarelo() };

        // --- Cabeçalho: clock hero + leituras rápidas ---
        let altura_topo = 72.0;
        let (rect_topo, _) = ui.allocate_exact_size(Vec2::new(largura, altura_topo), Sense::hover());
        if ui.is_rect_visible(rect_topo) {
            let painter = ui.painter_at(rect_topo);
            let base = rect_topo.bottom();

            let g_leg = painter.layout_no_wrap(
                "CLOCK EFETIVO".into(),
                mono_bold(11.0),
                rotulo_terciario(),
            );
            let g_num = painter.layout_no_wrap(clk.to_string(), display(46.0), rotulo());
            let g_mhz = painter.layout_no_wrap("MHz".into(), mono_bold(11.0), rotulo_terciario());
            let x = rect_topo.left();
            let alt_leg = g_leg.size().y;
            let alt_num = g_num.size().y;
            let alt_mhz = g_mhz.size().y;
            let larg_num = g_num.size().x;
            painter.galley(
                egui::pos2(x, base - alt_num - 2.0 - alt_leg),
                g_leg,
                rotulo_terciario(),
            );
            painter.galley(egui::pos2(x, base - alt_num), g_num, rotulo());
            painter.galley(
                egui::pos2(x + larg_num + 8.0, base - alt_mhz - 6.0),
                g_mhz,
                rotulo_terciario(),
            );

            let compactos: [(&str, String, &str, Color32, f32); 3] = [
                (
                    "TEMP",
                    if t > 0.0 { format!("{t:.0}") } else { "--".into() },
                    "°C tctl",
                    temp_cor,
                    t / 100.0,
                ),
                (
                    "CARGA",
                    carga.to_string(),
                    "% cpu",
                    rotulo_secundario(),
                    carga as f32 / 100.0,
                ),
                (
                    "POTÊNCIA",
                    if watts > 0.0 { format!("{watts:.0}") } else { "--".into() },
                    "W",
                    amarelo_potencia(),
                    watts / 100.0,
                ),
            ];
            let largura_c = 120.0;
            let gap = 18.0;
            let total = largura_c * 3.0 + gap * 2.0;
            let x0 = rect_topo.right() - total;
            for (i, (titulo, valor, unidade, cor, fracao)) in compactos.iter().enumerate() {
                let cx = x0 + i as f32 * (largura_c + gap);
                let g_tit = painter.layout_no_wrap(
                    (*titulo).into(),
                    mono_bold(11.0),
                    rotulo_terciario(),
                );
                let g_val = painter.layout_no_wrap(valor.clone(), display(22.0), *cor);
                let g_uni = painter.layout_no_wrap(
                    (*unidade).into(),
                    mono_bold(11.0),
                    rotulo_terciario(),
                );
                let y_uni = base - 4.0 - 4.0 - g_uni.size().y;
                painter.galley(
                    egui::pos2(cx, y_uni),
                    g_uni,
                    rotulo_terciario(),
                );
                let y_val = y_uni - 4.0 - g_val.size().y;
                painter.galley(egui::pos2(cx, y_val), g_val, *cor);
                let y_tit = y_val - 4.0 - g_tit.size().y;
                painter.galley(
                    egui::pos2(cx, y_tit),
                    g_tit,
                    rotulo_terciario(),
                );
                let barra = Rect::from_min_size(egui::pos2(cx, base - 4.0), Vec2::new(largura_c, 4.0));
                painter.rect_filled(barra, 2, pressionado());
                let f = fracao.clamp(0.0, 1.0);
                if f > 0.0 {
                    let cheia = Rect::from_min_size(barra.min, Vec2::new(largura_c * f, 4.0));
                    painter.rect_filled(cheia, 2, *cor);
                }
            }
        }

        ui.add_space(16.0);

        // --- Gráfico de 60 s ---
        let historico = self.historico.clone();
        componentes::grupo(ui, 14, 8.0, |ui| {
            // Legenda pintada à mão, ancorada à direita e desenhada da direita
            // para a esquerda: na ordem visual fica MHz, °C, % CPU e W, cada
            // marca na mesma cor da leitura correspondente no topo.
            let (cabecalho, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 15.0), Sense::hover());
            if ui.is_rect_visible(cabecalho) {
                let painter = ui.painter_at(cabecalho);
                let meio = cabecalho.center().y;
                let mut x = cabecalho.right();
                for (texto, cor) in [
                    ("W", amarelo_potencia()),
                    ("% CPU", rotulo_secundario()),
                    ("°C", temp_cor),
                    ("MHz", rotulo()),
                ] {
                    let g = painter.layout_no_wrap(texto.into(), mono_bold(11.0), rotulo_terciario());
                    let larg = g.size().x;
                    x -= larg;
                    painter.galley(
                        egui::pos2(x, meio - componentes::centro_visual(&g)),
                        g,
                        rotulo_terciario(),
                    );
                    x -= 6.0 + 7.0;
                    let dot = Rect::from_min_size(egui::pos2(x, meio - 3.5), Vec2::splat(7.0));
                    painter.rect_filled(dot, 2, cor);
                    x -= 14.0;
                }
            }
            grafico::historico(ui, &historico, temp_cor);
        });

        // --- Barra persistente de ação ---
        // Só existe linha de status quando um apply falhou: aplicar em curso
        // aparece só no rótulo do botão, e o estado aplicado não vira texto.
        let status: Option<(String, Color32)> = match &self.feedback {
            Feedback::Failed(erro) => Some((format!("Falha: {erro}"), magenta())),
            Feedback::Applying | Feedback::Idle => None,
        };
        let (cor_botao, rotulo_botao) = match &self.feedback {
            Feedback::Applying => (laranja(), "APLICANDO..."),
            _ => (amarelo(), "OVERCLOCK"),
        };
        let perfil_atual = self.perfil;
        let nomes: Vec<String> = self.premades.iter().map(|p| p.nome.clone()).collect();

        let sobra = ui.available_height() - 108.0;
        if sobra > 0.0 {
            ui.add_space(sobra);
        }
        let mut acionar = false;
        let mut escolhido: Option<usize> = None;
        componentes::grupo(ui, 14, 10.0, |ui| {
            if let Some((status_texto, status_cor)) = &status {
                ui.add(
                    egui::Label::new(
                        RichText::new(status_texto.clone())
                            .font(mono(12.0))
                            .color(status_cor_para_texto(*status_cor)),
                    )
                    .wrap()
                    .selectable(false),
                );
                ui.add_space(6.0);
            }
            let largura = ui.available_width();
            // Linha de altura fixa (48 px = botão OVERCLOCK). Os chips de
            // 32 px são posicionados numa faixa própria centrada nessa linha
            // (topo = centro - 16): o layout automático do egui não cruzava o
            // eixo deles com o do botão, deixando-os colados no topo.
            let (linha, _) = ui.allocate_exact_size(Vec2::new(largura, 48.0), Sense::hover());
            let faixa_chips = Rect::from_min_size(
                egui::pos2(linha.left(), linha.center().y - 16.0),
                Vec2::new((largura - 200.0).max(0.0), 32.0),
            );
            let mut escolhido_local: Option<usize> = None;
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(faixa_chips)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (i, nome) in nomes.iter().enumerate() {
                        let ativo = i == perfil_atual;
                        let tipo = if ativo {
                            TipoBotao::Primario
                        } else {
                            TipoBotao::Secundario
                        };
                        if botao_pequeno(ui, nome, tipo, true).clicked() {
                            escolhido_local = Some(i);
                        }
                    }
                },
            );
            if escolhido_local.is_some() {
                escolhido = escolhido_local;
            }
            let faixa_botao = Rect::from_min_size(linha.min, Vec2::new(largura, 48.0));
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(faixa_botao)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    if componentes::botao_acao(ui, rotulo_botao, cor_botao, true).clicked() {
                        acionar = true;
                    }
                },
            );
        });
        if let Some(indice) = escolhido {
            if indice != self.perfil {
                self.perfil = indice;
                self.config.ultimo_premade = self.premades[indice].nome.clone();
                self.salvar_config();
            }
        }
        if acionar && !self.ocupado {
            self.aplicar_premade(self.perfil);
        }
    }

    fn pagina_configuracoes(&mut self, ui: &mut Ui) {
        let mut instalar = false;
        let mut alternar: Option<u8> = None;
        let mut inicio: Option<Option<usize>> = None;

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 14.0);
                ui.set_width(ui.available_width());

                // Driver PawnIO
                let versao = self.versao_pawnio.clone().unwrap_or_else(|| "não instalado".into());
                let ocupado = self.ocupado;
                let instalado = self.versao_pawnio.is_some();
                componentes::grupo(ui, 16, 12.0, |ui| {
                    cabecalho(ui, "Driver PawnIO");
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Versão instalada: {versao}"))
                                .font(mono(12.0))
                                .color(rotulo_secundario()),
                        )
                        .wrap()
                        .selectable(false),
                    );
                    if componentes::botao(ui, "Instalar / reinstalar", TipoBotao::Primario, !ocupado)
                        .clicked()
                    {
                        instalar = true;
                    }
                    let w = ui.available_width();
                    let progresso = if instalado { 1.0 } else { 0.0 };
                    componentes::barra_progresso(ui, progresso, azul(), w);
                });

                // Comportamento
                let inicio_atual = self.indice_inicio();
                let nomes_inicio: Vec<String> =
                    self.premades.iter().map(|p| p.nome.clone()).collect();
                let startup = Self::startup_ativo();
                let cfg = self.config.clone();
                componentes::grupo(ui, 16, 10.0, |ui| {
                    cabecalho(ui, "Comportamento");
                    if linha_opcao(ui, cfg.verificar_pawnio_ao_iniciar, "Verificar PawnIO ao iniciar")
                        .clicked()
                    {
                        alternar = Some(0);
                    }
                    if linha_opcao(
                        ui,
                        cfg.instalar_pawnio_automaticamente,
                        "Instalar PawnIO automaticamente se estiver ausente",
                    )
                    .clicked()
                    {
                        alternar = Some(1);
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new("Perfil ao iniciar:")
                                .font(regular(13.0))
                                .color(rotulo_secundario()),
                        )
                        .selectable(false),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let tipo_nenhum = if inicio_atual.is_none() {
                            TipoBotao::Primario
                        } else {
                            TipoBotao::Secundario
                        };
                        if botao_pequeno(ui, "Nenhum", tipo_nenhum, true).clicked() {
                            inicio = Some(None);
                        }
                        for (i, nome) in nomes_inicio.iter().enumerate() {
                            let ativo = inicio_atual == Some(i);
                            let tipo = if ativo {
                                TipoBotao::Primario
                            } else {
                                TipoBotao::Secundario
                            };
                            if botao_pequeno(ui, nome, tipo, true).clicked() {
                                inicio = Some(Some(i));
                            }
                        }
                    });
                    if linha_opcao(ui, startup, "Iniciar minimizado com o Windows").clicked() {
                        alternar = Some(2);
                    }
                });

            });

        if instalar {
            self.instalar_pawnio();
        }
        if let Some(qual) = alternar {
            self.alternar(qual);
        }
        if let Some(indice) = inicio {
            self.definir_inicio(indice);
        }
    }
}

/// Texto do status: cores fortes na cor cheia; o estado neutro fica na cor
/// secundária, como no original.
fn status_cor_para_texto(cor: Color32) -> Color32 {
    if cor == rotulo_secundario() {
        rotulo_secundario()
    } else {
        cor
    }
}

/// Linha de opção com caixa de marcação de 18 px e o texto ao lado.
fn linha_opcao(ui: &mut Ui, ligado: bool, texto: &str) -> egui::Response {
    let largura = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(largura, 20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6, componentes::tint(rotulo(), 0.09));
        }
        let caixa = Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - 9.0),
            Vec2::splat(18.0),
        );
        ui.painter().rect_filled(
            caixa,
            4,
            if ligado { amarelo() } else { pressionado() },
        );
        ui.painter().rect_stroke(
            caixa,
            4,
            Stroke::new(
                1.0,
                if ligado { amarelo() } else { borda() },
            ),
            StrokeKind::Inside,
        );
        if ligado {
            icones::glifo(ui, caixa, Glifo::Check, 13.0, sobre_acento());
        }
        let g = ui
            .painter()
            .layout_no_wrap(texto.to_owned(), regular(15.0), rotulo());
        ui.painter().galley(
            egui::pos2(
                caixa.right() + 12.0,
                rect.center().y - componentes::centro_visual(&g),
            ),
            g,
            rotulo(),
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

impl eframe::App for UxtuApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if backdrop::active() {
            [0.0; 4]
        } else {
            tema::opaco().to_normalized_gamma_f32()
        }
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        backdrop::apply_frame(frame, true);
        self.tarefas(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let area = ui.max_rect();
        let trilho = Rect::from_min_size(area.min, Vec2::new(184.0, area.height()));
        let conteudo = Rect::from_min_max(
            egui::pos2(area.left() + 184.0 + 24.0, area.top() + 14.0),
            egui::pos2(area.right() - 24.0, area.bottom() - 22.0),
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(trilho.shrink2(Vec2::new(16.0, 14.0))),
            |ui| self.trilho(ui),
        );
        ui.scope_builder(UiBuilder::new().max_rect(conteudo), |ui| match self.secao {
            Secao::Boost => self.pagina_boost(ui),
            Secao::Configuracoes => self.pagina_configuracoes(ui),
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        bandeja::remover();
    }
}

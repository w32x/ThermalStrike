// idioma: Rust 2021, arquivo: componentes.rs, alvo: Windows 11 x64 / egui 0.36
//! Primitivos no estilo VODKA: superfícies preenchidas, raio uniforme de 8 px,
//! controles sem contorno e acento âmbar para a ação principal.

use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Response, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};

use crate::tema;

/// Aplica alfa a uma cor do sistema sem sair da paleta.
pub fn tint(cor: Color32, alfa: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        cor.r(),
        cor.g(),
        cor.b(),
        (alfa.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Interpolação linear entre duas cores (preserva o alfa da primeira).
fn misturar(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        a.a(),
    )
}

fn branco() -> Color32 {
    Color32::WHITE
}

/// Centro vertical do desenho real dos glifos dentro da galley. O layout do
/// egui reserva descendente e entrelinha abaixo do texto, então `size().y / 2`
/// deixa o texto alguns pixels acima do centro do controle; a caixa justa do
/// mesh (`mesh_bounds`) é a altura que o olho enxerga.
pub fn centro_visual(galley: &egui::Galley) -> f32 {
    if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds.center().y
    } else {
        galley.size().y / 2.0
    }
}

/// Posição para centralizar o texto no rect, usando o centro visual.
pub fn pos_texto_centrado(rect: egui::Rect, galley: &egui::Galley) -> egui::Pos2 {
    egui::pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - centro_visual(galley),
    )
}

fn preto() -> Color32 {
    Color32::BLACK
}

/// Preenchimento do controle conforme o estado do ponteiro.
fn fill_estado(tipo: TipoBotao, fill: Color32, hover: bool, pressionado: bool) -> Color32 {
    if pressionado {
        match tipo {
            TipoBotao::Secundario => misturar(fill, tema::rotulo(), 0.22),
            _ => misturar(fill, preto(), 0.16),
        }
    } else if hover {
        match tipo {
            TipoBotao::Secundario => misturar(fill, tema::rotulo(), 0.12),
            _ => misturar(fill, branco(), 0.18),
        }
    } else {
        fill
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TipoBotao {
    Primario,
    Secundario,
    Destrutivo,
}

/// Cartão de superfície elevada, com borda de 1 px e raio 8.
pub fn grupo<R>(ui: &mut Ui, pad: i32, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(tema::elevado())
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0, tema::separador()))
        .inner_margin(Margin::same(pad as i8))
        .show(ui, |ui| {
            let largura = ui.available_width();
            ui.set_min_width(largura);
            ui.spacing_mut().item_spacing.y = gap;
            add(ui)
        })
        .inner
}

fn estilo_pill(tipo: TipoBotao, habilitado: bool) -> (Color32, Color32, Color32) {
    match tipo {
        TipoBotao::Primario => {
            let fill = if habilitado {
                tema::amarelo()
            } else {
                tint(tema::amarelo(), 0.35)
            };
            let text = if habilitado {
                tema::sobre_acento()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
        TipoBotao::Secundario => {
            let fill = if habilitado {
                tema::pressionado()
            } else {
                tema::elevado()
            };
            let text = if habilitado {
                tema::rotulo()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
        TipoBotao::Destrutivo => {
            let fill = if habilitado {
                tema::magenta()
            } else {
                tint(tema::magenta(), 0.35)
            };
            let text = if habilitado {
                tema::sobre_acento()
            } else {
                tema::rotulo_terciario()
            };
            (fill, fill, text)
        }
    }
}

fn botao_base(
    ui: &mut Ui,
    texto: &str,
    tipo: TipoBotao,
    habilitado: bool,
    altura: f32,
    pad_h: f32,
    fonte: FontId,
    raio: u8,
) -> Response {
    let (fill, border, text) = estilo_pill(tipo, habilitado);
    let galley = ui.painter().layout_no_wrap(texto.to_owned(), fonte, text);
    let size = Vec2::new((galley.size().x + pad_h * 2.0).ceil(), altura);
    let sense = if habilitado {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let ativo = fill_estado(
            tipo,
            fill,
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        let cor = if habilitado { ativo } else { fill };
        ui.painter().rect_filled(rect, raio, cor);
        ui.painter().rect_stroke(
            rect,
            raio,
            Stroke::new(1.0, if habilitado { cor } else { border }),
            StrokeKind::Inside,
        );
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, text);
    }
    if habilitado {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Pílula de ação de 38 pontos: primário preenchido, secundário na superfície.
pub fn botao(ui: &mut Ui, texto: &str, tipo: TipoBotao, habilitado: bool) -> Response {
    botao_base(ui, texto, tipo, habilitado, 38.0, 18.0, tema::semibold(13.0), 8)
}

/// Botão compacto de 32 pontos para ações secundárias.
pub fn botao_pequeno(ui: &mut Ui, texto: &str, tipo: TipoBotao, habilitado: bool) -> Response {
    botao_base(ui, texto, tipo, habilitado, 32.0, 13.0, tema::semibold(13.0), 8)
}

/// Botão principal do rodapé de ação (OVERCLOCK): 48 pontos, display 16.
pub fn botao_acao(ui: &mut Ui, texto: &str, fill: Color32, habilitado: bool) -> Response {
    let text = tema::sobre_acento();
    let galley = ui
        .painter()
        .layout_no_wrap(texto.to_owned(), tema::display(16.0), text);
    let size = Vec2::new((galley.size().x + 72.0).ceil(), 48.0);
    let sense = if habilitado {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let cor = if habilitado {
            fill_estado(
                TipoBotao::Primario,
                fill,
                response.hovered(),
                response.is_pointer_button_down_on(),
            )
        } else {
            tint(fill, 0.35)
        };
        ui.painter().rect_filled(rect, 8, cor);
        ui.painter().rect_stroke(
            rect,
            8,
            Stroke::new(1.0, cor),
            StrokeKind::Inside,
        );
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, text);
    }
    if habilitado {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Caixa de marcação de 18 px com o glifo de check quando ligada.
pub fn caixa_marcacao(ui: &mut Ui, ligada: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(
            rect,
            4,
            if ligada {
                tema::amarelo()
            } else {
                tema::pressionado()
            },
        );
        ui.painter().rect_stroke(
            rect,
            4,
            Stroke::new(
                1.0,
                if ligada {
                    tema::amarelo()
                } else {
                    tema::borda()
                },
            ),
            StrokeKind::Inside,
        );
        if ligada {
            crate::icones::glifo(ui, rect, crate::icones::Glifo::Check, 13.0, tema::sobre_acento());
        }
    }
    resp
}

/// Barra de progresso de 4 px com a fração preenchida na cor pedida.
pub fn barra_progresso(ui: &mut Ui, fracao: f32, cor: Color32, largura: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(largura.max(1.0), 4.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 2, tema::pressionado());
    let fracao = fracao.clamp(0.0, 1.0);
    if fracao > 0.0 {
        let preenchido = egui::Rect::from_min_size(
            rect.min,
            Vec2::new(rect.width() * fracao, rect.height()),
        );
        painter.rect_filled(preenchido, 2, cor);
    }
}

/// Quadradinho colorido de 7 px (marcas de legenda e indicadores de status).
pub fn ponto(ui: &mut Ui, cor: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 2, cor);
    }
}

/// Pílula de selo com a cor do sistema em 16% de alfa.
pub fn selo(ui: &mut Ui, texto: &str, cor: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(texto.to_owned(), tema::semibold(12.0), cor);
    let size = Vec2::new((galley.size().x + 16.0).ceil(), 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 10, tint(cor, 0.16));
        let pos = pos_texto_centrado(rect, &galley);
        ui.painter().galley(pos, galley, cor);
    }
    resp
}

/// Separador horizontal fino com recuo à esquerda.
pub fn separador(ui: &mut Ui, recuo: f32) {
    let largura = (ui.available_width() - recuo).max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(largura, 0.5), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 0, tema::separador());
    }
}

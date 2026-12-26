// idioma: Rust 2021, arquivo: grafico.rs, alvo: Windows 11 x64 / egui 0.36
//! Traçado ao vivo do histórico: clock, tctl, carga e potência sobre o mesmo
//! eixo horizontal de 60 s, cada grandeza na escala e na cor do cabeçalho.

use egui::{Color32, Sense, Shape, Stroke, Ui, Vec2};

use crate::tema;

#[derive(Clone, Copy, Debug)]
pub struct Amostra {
    pub temp: f32,
    pub clock: u32,
    pub carga: f32,
    pub potencia: f32,
}

pub fn tint(cor: egui::Color32, alfa: f32) -> egui::Color32 {
    crate::componentes::tint(cor, alfa)
}

/// Desenha o gráfico em 150 px de altura ocupando a largura disponível.
/// `cor_temp` é a cor atual de temperatura (a mesma das leituras de cima).
pub fn historico(ui: &mut Ui, amostras: &[Amostra], cor_temp: Color32) {
    let largura = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(largura, 150.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    let (w, h) = (rect.width(), rect.height());
    let origem = rect.min;
    let grade = tint(tema::rotulo(), 0.06);

    for i in 1..4 {
        let y = origem.y + h * i as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(origem.x, y), egui::pos2(origem.x + w, y)],
            Stroke::new(1.0, grade),
        );
    }

    if amostras.is_empty() {
        return;
    }

    let altura_potencia = |a: &Amostra| -> f32 {
        h - (a.potencia.clamp(0.0, 100.0) / 100.0) * h
    };
    let passo = if amostras.len() > 1 {
        w / (amostras.len() - 1) as f32
    } else {
        w
    };

    // Área de potência (0..100 W) em trapézios entre pontos consecutivos: cada
    // trapézio é convexo e fica exatamente sob o segmento da curva, então a
    // área acompanha as inclinações sem degrau nem defasagem de um passo.
    let cor_area = tint(tema::amarelo_potencia(), 0.09);
    let base = origem.y + h;
    for i in 1..amostras.len() {
        let x0 = origem.x + (i - 1) as f32 * passo;
        let x1 = origem.x + i as f32 * passo;
        let y0 = origem.y + altura_potencia(&amostras[i - 1]);
        let y1 = origem.y + altura_potencia(&amostras[i]);
        let trapezio = vec![
            egui::pos2(x0, y0),
            egui::pos2(x1, y1),
            egui::pos2(x1, base),
            egui::pos2(x0, base),
        ];
        painter.add(Shape::convex_polygon(trapezio, cor_area, Stroke::NONE));
    }

    let curva = |valor: &dyn Fn(&Amostra) -> f32, escala: f32| -> Vec<egui::Pos2> {
        amostras
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let y = h - (valor(a).clamp(0.0, escala) / escala) * h;
                egui::pos2(origem.x + i as f32 * passo, origem.y + y)
            })
            .collect()
    };

    // Carga de CPU (0..100 %) em cinza; potência (0..100 W) em âmbar por cima
    // da área; clock efetivo (0..4800 MHz) em claro; tctl (0..110 °C) com a
    // mesma cor da leitura de temperatura.
    painter.add(Shape::line(
        curva(&|a| a.carga, 100.0),
        Stroke::new(1.5, tema::rotulo_secundario()),
    ));
    painter.add(Shape::line(
        curva(&|a| a.potencia, 100.0),
        Stroke::new(1.5, tema::amarelo_potencia()),
    ));
    painter.add(Shape::line(
        curva(&|a| a.clock as f32, 4800.0),
        Stroke::new(1.5, tema::rotulo()),
    ));
    painter.add(Shape::line(
        curva(&|a| a.temp, 110.0),
        Stroke::new(2.0, cor_temp),
    ));
}

// idioma: Rust 2021, arquivo: icones.rs, alvo: Windows 11 x64 / egui 0.36
//! Glifos vetoriais traçados direto no painter: nenhuma fonte de símbolos,
//! nenhum glifo tofu. Caixa de desenho de 24 pontos, traço de 2.

use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui};

/// Caixa de desenho dos glifos. Todas as coordenadas abaixo vivem nela.
const CAIXA: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glifo {
    Documento,
    Baixar,
    Atualizar,
    Pasta,
    Pessoa,
    Check,
    Relogio,
    Minimizar,
    Maximizar,
    Restaurar,
    Fechar,
}

fn arco(centro: Pos2, raio: f32, inicio: f32, fim: f32, pontos: usize) -> Vec<Pos2> {
    (0..=pontos)
        .map(|i| {
            let a = inicio + (fim - inicio) * i as f32 / pontos as f32;
            Pos2::new(centro.x + raio * a.cos(), centro.y + raio * a.sin())
        })
        .collect()
}

/// Desenha o glifo centrado em `alvo`, com o lado dado por `tamanho`.
pub fn glifo(ui: &Ui, alvo: Rect, tipo: Glifo, tamanho: f32, cor: Color32) {
    let escala = tamanho / CAIXA;
    let origem = Pos2::new(
        alvo.center().x - tamanho / 2.0,
        alvo.center().y - tamanho / 2.0,
    );
    let m = |x: f32, y: f32| Pos2::new(origem.x + x * escala, origem.y + y * escala);
    let traco = Stroke::new((2.0 * escala).max(1.0), cor);
    let painter = ui.painter();
    let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_max(m(x, y), m(x + w, y + h));
    let raio = |r: f32| ((r * escala).round() as u8).max(1);

    match tipo {
        Glifo::Check => {
            painter.add(Shape::line(vec![m(5.0, 12.6), m(9.8, 17.4), m(19.0, 6.8)], traco));
        }
        Glifo::Documento => {
            painter.rect_stroke(rect(5.2, 3.2, 13.6, 17.6), raio(2.6), traco, egui::StrokeKind::Inside);
            for y in [9.4, 12.8, 16.2] {
                painter.add(Shape::line(vec![m(8.4, y), m(if y > 15.0 { 12.8 } else { 15.6 }, y)], traco));
            }
        }
        Glifo::Baixar => {
            painter.add(Shape::line(vec![m(12.0, 3.6), m(12.0, 14.0)], traco));
            painter.add(Shape::line(vec![m(7.6, 9.8), m(12.0, 14.2), m(16.4, 9.8)], traco));
            painter.add(Shape::line(
                vec![m(4.6, 16.4), m(4.6, 18.4), m(6.7, 20.5), m(17.3, 20.5), m(19.4, 18.4), m(19.4, 16.4)],
                traco,
            ));
        }
        Glifo::Atualizar => {
            let deg = std::f32::consts::PI / 180.0;
            let centro = m(12.0, 12.0);
            painter.add(Shape::line(
                arco(centro, 7.0 * escala, 300.0 * deg, 640.0 * deg, 14),
                traco,
            ));
            painter.add(Shape::line(vec![m(14.4, 2.4), m(19.4, 5.0), m(14.4, 7.6)], traco));
        }
        Glifo::Pasta => {
            painter.rect_stroke(rect(3.2, 6.4, 9.4, 3.4), raio(1.4), traco, egui::StrokeKind::Inside);
            painter.rect_stroke(rect(3.2, 7.8, 17.6, 12.4), raio(2.6), traco, egui::StrokeKind::Inside);
            painter.add(Shape::line(vec![m(3.2, 12.0), m(20.8, 12.0)], traco));
        }
        Glifo::Pessoa => {
            painter.circle_stroke(m(12.0, 8.0), 3.7 * escala, traco);
            painter.add(Shape::line(
                vec![m(4.9, 20.4), m(8.1, 15.0), m(12.0, 14.0), m(15.9, 15.0), m(19.1, 20.4)],
                traco,
            ));
        }
        Glifo::Relogio => {
            painter.circle_stroke(m(12.0, 12.0), 8.0 * escala, traco);
            painter.add(Shape::line(vec![m(12.0, 7.2), m(12.0, 12.4), m(15.6, 14.6)], traco));
        }
        Glifo::Minimizar => {
            painter.add(Shape::line(vec![m(5.0, 12.0), m(19.0, 12.0)], traco));
        }
        Glifo::Maximizar => {
            for canto in [
                [m(4.0, 9.0), m(4.0, 4.0), m(9.0, 4.0)],
                [m(15.0, 4.0), m(20.0, 4.0), m(20.0, 9.0)],
                [m(20.0, 15.0), m(20.0, 20.0), m(15.0, 20.0)],
                [m(9.0, 20.0), m(4.0, 20.0), m(4.0, 15.0)],
            ] {
                painter.add(Shape::line(canto.to_vec(), traco));
            }
        }
        Glifo::Restaurar => {
            painter.rect_stroke(rect(8.5, 8.5, 11.5, 11.5), raio(2.0), traco, egui::StrokeKind::Inside);
            painter.add(Shape::line(vec![m(4.5, 15.5), m(4.5, 4.5), m(15.5, 4.5)], traco));
        }
        Glifo::Fechar => {
            painter.add(Shape::line(vec![m(6.0, 6.0), m(18.0, 18.0)], traco));
            painter.add(Shape::line(vec![m(18.0, 6.0), m(6.0, 18.0)], traco));
        }
    }
}

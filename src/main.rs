// idioma: Rust 2021, arquivo: main.rs, alvo: Rust egui/eframe 0.36.2 / Windows 11 x64
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use thermalstrike::app::UxtuApp;
use thermalstrike::{backdrop, bandeja, tema, winapi};

/// Ícone da janela (caption, Alt+Tab e barra de tarefas) a partir do mesmo
/// assets/thermalstrike.ico embutido no exe pelo build.rs: pega a maior
/// entrada BMP 32 bpp (128×128; a de 256 é um PNG que o GDI não lê direto) e
/// entrega em RGBA. Sem isto o eframe instala o ícone padrão do egui na janela
/// (WM_SETICON), por cima do recurso do executável.
fn icone_janela() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!("../assets/thermalstrike.ico");
    if bytes.len() < 6 {
        return None;
    }
    let le16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    let le32 = |o: usize| {
        u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])
    };
    let total = le16(4) as usize;
    let mut melhor: Option<(u32, u32, &[u8], usize)> = None;
    for i in 0..total {
        let e = 6 + i * 16;
        if e + 16 > bytes.len() {
            break;
        }
        let w = if bytes[e] == 0 { 256u32 } else { bytes[e] as u32 };
        let h = if bytes[e + 1] == 0 { 256u32 } else { bytes[e + 1] as u32 };
        let bpp = le16(e + 6);
        let size = le32(e + 8) as usize;
        let off = le32(e + 12) as usize;
        if bpp != 32 || off + size > bytes.len() || size < 40 {
            continue;
        }
        let data = &bytes[off..off + size];
        if data.starts_with(&[0x89, b'P', b'N', b'G']) {
            continue;
        }
        let header = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let bw = i32::from_le_bytes([data[4], data[5], data[6], data[7]]) as u32;
        let bh = (i32::from_le_bytes([data[8], data[9], data[10], data[11]]) / 2) as u32;
        if header < 40 || bw != w || bh != h || header + (w * h * 4) as usize > data.len() {
            continue;
        }
        if melhor.is_none_or(|(mw, _, _, _)| w > mw) {
            melhor = Some((w, h, data, header));
        }
    }
    let (w, h, data, header) = melhor?;
    let largura = w as usize;
    let altura = h as usize;
    let origem = &data[header..header + largura * altura * 4];
    let mut rgba = vec![0u8; largura * altura * 4];
    for y in 0..altura {
        // O bitmap dentro do ICO é bottom-up.
        let linha = &origem[(altura - 1 - y) * largura * 4..][..largura * 4];
        for x in 0..largura {
            let p = x * 4;
            let d = (y * largura + x) * 4;
            rgba[d] = linha[p + 2];
            rgba[d + 1] = linha[p + 1];
            rgba[d + 2] = linha[p];
            rgba[d + 3] = linha[p + 3];
        }
    }
    Some(egui::IconData {
        rgba,
        width: w,
        height: h,
    })
}

fn main() -> eframe::Result<()> {
    // Mantém a thread de interface responsiva mesmo com a CPU a 100%.
    unsafe {
        winapi::SetPriorityClass(winapi::GetCurrentProcess(), winapi::HIGH_PRIORITY_CLASS);
    }
    let inicio_minimizado = std::env::args().any(|arg| arg == "--minimized");
    bandeja::instalar();

    let transparente = backdrop::transparent_window();
    let viewport = egui::ViewportBuilder::default()
        .with_title("ThermalStrike")
        .with_inner_size([1040.0, 700.0])
        .with_min_inner_size([820.0, 560.0])
        .with_transparent(transparente)
        // Caption nativa do Windows, com o acrílico estendido por ela pelo DWM.
        .with_decorations(true)
        .with_icon(icone_janela().unwrap_or_default())
        .with_visible(!inicio_minimizado);
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "ThermalStrike",
        options,
        Box::new(|cc| {
            tema::instalar(&cc.egui_ctx);
            Ok(Box::new(UxtuApp::new()))
        }),
    )
}

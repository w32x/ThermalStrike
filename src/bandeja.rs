// idioma: Rust 2021, arquivo: bandeja.rs, alvo: Windows 11 x64
//! Ícone na bandeja do sistema numa janela oculta (HWND_MESSAGE) com loop de
//! mensagens próprio. Clique abre a janela; o menu de contexto tem "Abrir" e
//! "Sair". O app consulta as flags `pegar_mostrar`/`pegar_sair` a cada quadro.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};

use crate::winapi;

const WM_APP_TRAY: u32 = winapi::WM_USER + 1;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_NULL: u32 = 0x0000;
const WM_QUIT: u32 = 0x0012;
const HWND_MESSAGE: isize = -3;

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: winapi::WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: winapi::Point,
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *mut c_void,
    ) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn GetCursorPos(p: *mut winapi::Point) -> i32;
    fn PostMessageW(hwnd: isize, msg: u32, w: usize, l: isize) -> i32;
}

static OCULTA: AtomicIsize = AtomicIsize::new(0);
static INICIADA: AtomicBool = AtomicBool::new(false);
static MOSTRAR: AtomicBool = AtomicBool::new(false);
static SAIR: AtomicBool = AtomicBool::new(false);
static REMOVIDA: AtomicBool = AtomicBool::new(false);
/// Perfil pedido pelo menu: 0 nenhum, 1 = primeiro preset, 2 = segundo.
static APLICAR: AtomicUsize = AtomicUsize::new(0);

fn mostrar_agora() {
    // Só levanta a flag: quem mostra é o egui (`Visible(true)` + `Focus`), pelo
    // mesmo caminho do winit que escondeu a janela. Um ShowWindow direto aqui
    // mostraria a janela fora do estado do winit e o DWM desenharia a caption
    // nativa por um quadro antes de o próximo frame limpar o estilo.
    MOSTRAR.store(true, Ordering::SeqCst);
}

/// Consome o pedido de mostrar a janela (clique no ícone ou "Abrir").
pub fn pegar_mostrar() -> bool {
    MOSTRAR.swap(false, Ordering::SeqCst)
}

/// Consome o pedido de encerrar o app ("Sair" no menu da bandeja).
pub fn pegar_sair() -> bool {
    SAIR.swap(false, Ordering::SeqCst)
}

/// Consome o pedido de aplicar um perfil pelo menu da bandeja.
pub fn pegar_aplicar() -> Option<usize> {
    match APLICAR.swap(0, Ordering::SeqCst) {
        0 => None,
        n => Some(n - 1),
    }
}

unsafe extern "system" fn wnd_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_APP_TRAY {
        match lparam as u32 {
            winapi::WM_LBUTTONDBLCLK | WM_LBUTTONUP => mostrar_agora(),
            winapi::WM_RBUTTONUP => menu(hwnd),
            _ => {}
        }
        return 0;
    }
    winapi::DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn menu(hwnd: isize) {
    let mut ponto = winapi::Point { x: 0, y: 0 };
    GetCursorPos(&mut ponto);
    let m = winapi::CreatePopupMenu();
    if m == 0 {
        return;
    }
    let abrir = winapi::wide("Abrir");
    let sair = winapi::wide("Sair");
    let perfis: Vec<Vec<u16>> = crate::presets::presets_predefinidos()
        .iter()
        .map(|p| winapi::wide(&format!("Aplicar {}", p.nome)))
        .collect();
    winapi::AppendMenuW(m, 0, 1, abrir.as_ptr());
    for (i, nome) in perfis.iter().enumerate() {
        winapi::AppendMenuW(m, 0, 3 + i, nome.as_ptr());
    }
    winapi::AppendMenuW(m, 0, 2, sair.as_ptr());
    SetForegroundWindow(hwnd);
    let escolha = winapi::TrackPopupMenu(
        m,
        winapi::TPM_RIGHTBUTTON | winapi::TPM_RETURNCMD,
        ponto.x,
        ponto.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    winapi::DestroyMenu(m);
    if escolha == 1 {
        mostrar_agora();
    } else if escolha >= 3 && escolha < 3 + perfis.len() as i32 {
        APLICAR.store((escolha - 2) as usize, Ordering::SeqCst);
    } else if escolha == 2 {
        SAIR.store(true, Ordering::SeqCst);
    }
}

unsafe fn instalar_icone(hwnd: isize) {
    let mut icone: winapi::NotifyIconDataW = winapi::NotifyIconDataW::default();
    icone.cb_size = std::mem::size_of::<winapi::NotifyIconDataW>() as u32;
    icone.hwnd = hwnd;
    icone.u_id = 1;
    icone.u_flags = winapi::NIF_MESSAGE | winapi::NIF_ICON | winapi::NIF_TIP;
    icone.u_callback_message = WM_APP_TRAY;
    // Ícone original do UXTU, embutido como recurso ICON 1 pelo build.rs.
    let modulo = winapi::GetModuleHandleW(std::ptr::null());
    let carregado = winapi::LoadIconW(modulo, 1usize as *const u16);
    icone.h_icon = if carregado != 0 {
        carregado
    } else {
        winapi::LoadIconW(0, 32512usize as *const u16)
    };
    let dica = winapi::wide("ThermalStrike — clique para abrir");
    let copiar = dica.len().saturating_sub(1).min(icone.sz_tip.len());
    icone.sz_tip[..copiar].copy_from_slice(&dica[..copiar]);
    winapi::Shell_NotifyIconW(winapi::NIM_ADD, &mut icone);
}

/// Cria a janela oculta e instala o ícone numa thread própria. Idempotente.
pub fn instalar() {
    if INICIADA.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let modulo = winapi::GetModuleHandleW(std::ptr::null());
        let classe = winapi::wide("ThermalStrikeTray");
        let wc = WndClassW {
            style: 0,
            wnd_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: modulo,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: std::ptr::null(),
            class_name: classe.as_ptr(),
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            classe.as_ptr(),
            classe.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            0,
            modulo,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return;
        }
        OCULTA.store(hwnd, Ordering::SeqCst);
        instalar_icone(hwnd);
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

/// Remove o ícone e encerra o loop da janela oculta.
pub fn remover() {
    if REMOVIDA.swap(true, Ordering::SeqCst) {
        return;
    }
    let hwnd = OCULTA.load(Ordering::SeqCst);
    if hwnd == 0 {
        return;
    }
    unsafe {
        let mut icone = winapi::NotifyIconDataW::default();
        icone.cb_size = std::mem::size_of::<winapi::NotifyIconDataW>() as u32;
        icone.hwnd = hwnd;
        icone.u_id = 1;
        winapi::Shell_NotifyIconW(winapi::NIM_DELETE, &mut icone);
        PostMessageW(hwnd, WM_QUIT, 0, 0);
    }
}

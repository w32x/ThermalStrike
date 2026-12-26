// idioma: Rust 2021, arquivo: winapi.rs, alvo: Windows 11 x64
//! Declarações Win32 mínimas. Nenhuma dependência de crates de bindings: só o que o
//! port precisa — dispositivo PawnIO, mutex PCI, registry, ShellExecute e powrprof.

#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;

pub const INVALID_HANDLE_VALUE: *mut c_void = usize::MAX as *mut c_void;
pub const HKEY_LOCAL_MACHINE: isize = 0x8000_0002usize as isize;
pub const HKEY_CURRENT_USER: isize = 0x8000_0001usize as isize;
pub const REG_SZ: u32 = 1;
pub const KEY_READ: u32 = 0x0002_0019;
pub const KEY_SET_VALUE: u32 = 0x0002;
pub const KEY_CREATE_SUB_KEY: u32 = 0x0004;
pub const KEY_WOW64_64KEY: u32 = 0x0100;
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
pub const FILE_SHARE_READ_WRITE: u32 = 0x0000_0003;
pub const OPEN_EXISTING: u32 = 3;
pub const WAIT_OBJECT_0: u32 = 0x0000_0000;
pub const WAIT_TIMEOUT: u32 = 0x0000_0102;
pub const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;
pub const GWL_WNDPROC: i32 = -4;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_USER: u32 = 0x0400;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const SIZE_MINIMIZED: usize = 1;
pub const NIM_ADD: u32 = 0;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 0x0001;
pub const NIF_ICON: u32 = 0x0002;
pub const NIF_TIP: u32 = 0x0004;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_RETURNCMD: u32 = 0x0100;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct ShellExecuteInfoW {
    pub cb_size: u32,
    pub f_mask: u32,
    pub hwnd: *mut c_void,
    pub lp_verb: *const u16,
    pub lp_file: *const u16,
    pub lp_parameters: *const u16,
    pub lp_directory: *const u16,
    pub n_show: i32,
    pub h_inst_app: *mut c_void,
    pub lp_id_list: *mut c_void,
    pub lp_class: *const u16,
    pub hkey_class: isize,
    pub dw_hot_key: u32,
    pub _pad: u32,
    pub h_icon: *mut c_void,
    pub h_process: *mut c_void,
}

#[repr(C)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MonitorInfo {
    pub cb_size: u32,
    pub rc_monitor: Rect,
    pub rc_work: Rect,
    pub dw_flags: u32,
}

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SW_RESTORE: i32 = 9;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;

/// Retângulo da janela em coordenadas de tela.
pub fn rect_janela(hwnd: isize) -> Option<Rect> {
    let mut r = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetWindowRect(hwnd, &mut r) } != 0 {
        Some(r)
    } else {
        None
    }
}

/// Área útil do monitor onde a janela está (sem a barra de tarefas).
pub fn area_trabalho(hwnd: isize) -> Option<Rect> {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor == 0 {
            return None;
        }
        let mut info = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rc_work: Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dw_flags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            Some(info.rc_work)
        } else {
            None
        }
    }
}

/// Move e redimensiona a janela sem tocá-la no z-order nem no foco.
pub fn mover_janela(hwnd: isize, r: Rect) {
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn janela_maximizada_nativa(hwnd: isize) -> bool {
    unsafe { IsZoomed(hwnd) != 0 }
}

pub fn restaurar_nativo(hwnd: isize) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
    }
}

/// Tamanho de 976 bytes no x64 — conferido pelo layout do Windows SDK.
#[repr(C)]
pub struct NotifyIconDataW {
    pub cb_size: u32,
    pub hwnd: isize,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: isize,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_timeout: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
    pub guid_item: Guid,
    pub h_balloon_icon: isize,
}

impl Default for NotifyIconDataW {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

pub type WndProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

/// Hora local atual no formato HH:MM:SS.
pub fn hora_local() -> String {
    unsafe extern "system" {
        fn GetLocalTime(st: *mut SystemTime);
    }
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FileTime {
    pub low: u32,
    pub high: u32,
}

impl FileTime {
    pub fn valor(self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileW(
        lp_file_name: *const u16,
        dw_desired_access: u32,
        dw_share_mode: u32,
        lp_security_attributes: *mut c_void,
        dw_creation_disposition: u32,
        dw_flags_and_attributes: u32,
        h_template_file: *mut c_void,
    ) -> *mut c_void;
    pub fn DeviceIoControl(
        h_device: *mut c_void,
        dw_io_control_code: u32,
        lp_in_buffer: *const c_void,
        n_in_buffer_size: u32,
        lp_out_buffer: *mut c_void,
        n_out_buffer_size: u32,
        lp_bytes_returned: *mut u32,
        lp_overlapped: *mut c_void,
    ) -> i32;
    pub fn CloseHandle(h_object: *mut c_void) -> i32;
    pub fn GetLastError() -> u32;
    pub fn CreateMutexW(
        lp_mutex_attributes: *mut c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> *mut c_void;
    pub fn WaitForSingleObject(h_handle: *mut c_void, dw_milliseconds: u32) -> u32;
    pub fn ReleaseMutex(h_mutex: *mut c_void) -> i32;
    pub fn GetExitCodeProcess(h_process: *mut c_void, lp_exit_code: *mut u32) -> i32;
    pub fn LoadLibraryA(lp_file_name: *const i8) -> *mut c_void;
    pub fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const i8) -> *mut c_void;
    pub fn GetSystemTimes(
        lp_idle_time: *mut FileTime,
        lp_kernel_time: *mut FileTime,
        lp_user_time: *mut FileTime,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    pub fn RegQueryValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    pub fn RegCloseKey(h_key: isize) -> i32;
    pub fn RegSetValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    pub fn RegDeleteValueW(h_key: isize, lp_value_name: *const u16) -> i32;
    pub fn RegCreateKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        reserved: u32,
        lp_class: *const u16,
        dw_options: u32,
        sam_desired: u32,
        lp_security_attributes: *const c_void,
        phk_result: *mut isize,
        lpdw_disposition: *mut u32,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    pub fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
    pub fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
    pub fn CallWindowProcW(
        lp_prev_wnd_proc: isize,
        hwnd: isize,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize;
    pub fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
    pub fn SetForegroundWindow(hwnd: isize) -> i32;
    pub fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
    pub fn CreatePopupMenu() -> isize;
    pub fn AppendMenuW(h_menu: isize, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    pub fn TrackPopupMenu(
        h_menu: isize,
        u_flags: u32,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: isize,
        prc_rect: *const Rect,
    ) -> i32;
    pub fn DestroyMenu(h_menu: isize) -> i32;
    pub fn GetCursorPos(lp_point: *mut Point) -> i32;
    pub fn LoadIconW(h_instance: isize, lp_icon_name: *const u16) -> isize;
    pub fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
    pub fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
    pub fn SetPriorityClass(h_process: *mut c_void, dw_priority_class: u32) -> i32;
    pub fn GetCurrentProcess() -> *mut c_void;
    pub fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut u16,
        f_win_ini: u32,
    ) -> i32;
    pub fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
    pub fn SetWindowPos(
        hwnd: isize,
        insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    pub fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
    pub fn GetMonitorInfoW(h_monitor: isize, lpmi: *mut MonitorInfo) -> i32;
    pub fn IsZoomed(hwnd: isize) -> i32;
}

#[link(name = "pdh")]
extern "system" {
    pub fn PdhOpenQueryW(
        data_source: *const u16,
        user_data: usize,
        query: *mut *mut c_void,
    ) -> i32;
    pub fn PdhAddEnglishCounterW(
        query: *mut c_void,
        counter_path: *const u16,
        user_data: usize,
        counter: *mut *mut c_void,
    ) -> i32;
    pub fn PdhCollectQueryData(query: *mut c_void) -> i32;
    pub fn PdhGetFormattedCounterValue(
        counter: *mut c_void,
        format: u32,
        reserved: *mut u32,
        value: *mut PdhFormattedCounterValue,
    ) -> i32;
    pub fn PdhCloseQuery(query: *mut c_void) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union PdhFormattedCounterUnion {
    pub int_value: i64,
    pub double_value: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PdhFormattedCounterValue {
    pub format: u32,
    pub status: u32,
    pub valor: PdhFormattedCounterUnion,
}

pub const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
pub const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteExW(lp_exec_info: *mut ShellExecuteInfoW) -> i32;
    pub fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NotifyIconDataW) -> i32;
}

pub fn wide(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn registry_string(root: isize, subkey: &str, value: &str) -> Option<String> {
    unsafe {
        let chave_sub = wide(subkey);
        let valor = wide(value);
        let mut chave: isize = 0;
        if RegOpenKeyExW(root, chave_sub.as_ptr(), 0, KEY_READ, &mut chave) != 0 {
            return None;
        }
        let mut tipo = 0u32;
        let mut tamanho = 0u32;
        if RegQueryValueExW(
            chave,
            valor.as_ptr(),
            std::ptr::null_mut(),
            &mut tipo,
            std::ptr::null_mut(),
            &mut tamanho,
        ) != 0
            || tamanho == 0
        {
            RegCloseKey(chave);
            return None;
        }
        let mut bytes = vec![0u8; tamanho as usize + 2];
        let resultado = RegQueryValueExW(
            chave,
            valor.as_ptr(),
            std::ptr::null_mut(),
            &mut tipo,
            bytes.as_mut_ptr(),
            &mut tamanho,
        );
        RegCloseKey(chave);
        if resultado != 0 {
            return None;
        }
        let unidades: Vec<u16> = bytes
            .chunks_exact(2)
            .take(tamanho as usize / 2)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        Some(String::from_utf16_lossy(&unidades).trim_end_matches('\0').to_string())
    }
}

pub fn registry_escrever_string(root: isize, subkey: &str, value: &str, dado: &str) -> Result<(), String> {
    unsafe {
        let chave_sub = wide(subkey);
        let valor = wide(value);
        let bytes = wide(dado);
        let mut chave: isize = 0;
        let erro = RegCreateKeyExW_ou_abertura(root, chave_sub.as_ptr(), &mut chave);
        if erro != 0 {
            return Err(format!("RegOpenKeyEx/RegCreateKeyEx falhou: {erro}"));
        }
        let resultado = RegSetValueExW(
            chave,
            valor.as_ptr(),
            0,
            REG_SZ,
            bytes.as_ptr() as *const u8,
            (bytes.len() * 2) as u32,
        );
        RegCloseKey(chave);
        if resultado == 0 { Ok(()) } else { Err(format!("RegSetValueExW falhou: {resultado}")) }
    }
}

unsafe fn RegCreateKeyExW_ou_abertura(root: isize, subkey: *const u16, chave: *mut isize) -> i32 {
    let acesso = KEY_SET_VALUE | KEY_WOW64_64KEY;
    let aberto = RegOpenKeyExW(root, subkey, 0, acesso, chave);
    if aberto == 0 {
        return 0;
    }
    RegCreateKeyExW(
        root,
        subkey,
        0,
        std::ptr::null(),
        0,
        acesso | KEY_CREATE_SUB_KEY,
        std::ptr::null(),
        chave,
        std::ptr::null_mut(),
    )
}

pub fn registry_apagar_valor(root: isize, subkey: &str, value: &str) -> Result<(), String> {
    unsafe {
        let chave_sub = wide(subkey);
        let valor = wide(value);
        let mut chave: isize = 0;
        if RegOpenKeyExW(root, chave_sub.as_ptr(), 0, KEY_SET_VALUE | KEY_WOW64_64KEY, &mut chave) != 0 {
            return Ok(());
        }
        let resultado = RegDeleteValueW(chave, valor.as_ptr());
        RegCloseKey(chave);
        if resultado == 0 || resultado == 2 { Ok(()) } else { Err(format!("RegDeleteValueW falhou: {resultado}")) }
    }
}

/// Executa um arquivo com elevação (`runas`), espera o processo e devolve o exit code.
pub fn executar_como_administrador(caminho: &str, argumentos: &str) -> Result<i32, String> {
    unsafe {
        let verbo = wide("runas");
        let arquivo = wide(caminho);
        let args = wide(argumentos);
        let mut info: ShellExecuteInfoW = std::mem::zeroed();
        info.cb_size = std::mem::size_of::<ShellExecuteInfoW>() as u32;
        info.f_mask = SEE_MASK_NOCLOSEPROCESS;
        info.lp_verb = verbo.as_ptr();
        info.lp_file = arquivo.as_ptr();
        info.lp_parameters = args.as_ptr();
        info.n_show = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(format!("ShellExecuteExW falhou: {}", GetLastError()));
        }
        if info.h_process.is_null() {
            return Ok(0);
        }
        WaitForSingleObject(info.h_process, 300_000);
        let mut codigo = 0u32;
        if GetExitCodeProcess(info.h_process, &mut codigo) == 0 {
            CloseHandle(info.h_process);
            return Err(format!("GetExitCodeProcess falhou: {}", GetLastError()));
        }
        CloseHandle(info.h_process);
        Ok(codigo as i32)
    }
}

/// Resolve `PowerSetActiveOverlayScheme` em runtime: o símbolo não está na
/// import library do MSVC, mas a exportação existe em powrprof.dll.
pub fn definir_plano_sobreposto(guid: &Guid) -> Result<(), String> {
    unsafe {
        let modulo = LoadLibraryA(b"powrprof.dll\0".as_ptr() as *const i8);
        if modulo.is_null() {
            return Err(format!("powrprof.dll não carregou: {}", GetLastError()));
        }
        let endereco = GetProcAddress(modulo, b"PowerSetActiveOverlayScheme\0".as_ptr() as *const i8);
        if endereco.is_null() {
            return Err("PowerSetActiveOverlayScheme não exportado por powrprof.dll".into());
        }
        let funcao: unsafe extern "system" fn(*const Guid) -> u32 = std::mem::transmute(endereco);
        let codigo = funcao(guid);
        if codigo == 0 {
            Ok(())
        } else {
            Err(format!("PowerSetActiveOverlayScheme retornou {codigo}"))
        }
    }
}

pub fn guid_de_texto(texto: &str) -> Guid {
    let hex: String = texto.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut bytes = [0u8; 16];
    for (indice, byte) in bytes.iter_mut().enumerate() {
        let par = &hex[indice * 2..indice * 2 + 2];
        *byte = u8::from_str_radix(par, 16).unwrap_or(0);
    }
    // O texto da GUID está em ordem big-endian; o struct GUID do Windows
    // guarda os inteiros em little-endian nativo.
    Guid {
        data1: u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        data2: u16::from_be_bytes([bytes[4], bytes[5]]),
        data3: u16::from_be_bytes([bytes[6], bytes[7]]),
        data4: [bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]],
    }
}

#[repr(C)]
pub struct AccentPolicy {
    pub accent_state: u32,
    pub accent_flags: u32,
    pub gradient_color: u32,
    pub animation_id: u32,
}

#[repr(C)]
pub struct WindowCompositionAttribData {
    pub attrib: u32,
    pub pv_data: *mut std::ffi::c_void,
    pub cb_data: usize,
}

/// Fallback de acrílico pela política de acento (mesma técnica do VoidZap),
/// usado quando `DWMWA_SYSTEMBACKDROP_TYPE` não está disponível ou falha.
pub fn acrilico_por_accent(hwnd: isize, gradiente_abgr: u32, ativar: bool) -> bool {
    type SetWindowCompositionAttribute =
        unsafe extern "system" fn(isize, *mut WindowCompositionAttribData) -> i32;
    unsafe {
        let user32 = LoadLibraryA(b"user32.dll\0".as_ptr() as *const i8);
        if user32.is_null() {
            return false;
        }
        let endereco = GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr() as *const i8);
        if endereco.is_null() {
            return false;
        }
        let funcao: SetWindowCompositionAttribute = std::mem::transmute(endereco);
        let mut politica = AccentPolicy {
            accent_state: if ativar { 4 } else { 0 }, // ACCENT_ENABLE_ACRYLICBLURBEHIND / DISABLED
            accent_flags: 0,
            gradient_color: gradiente_abgr,
            animation_id: 0,
        };
        let mut dados = WindowCompositionAttribData {
            attrib: 0x13, // WCA_ACCENT_POLICY
            pv_data: (&mut politica as *mut AccentPolicy) as *mut std::ffi::c_void,
            cb_data: std::mem::size_of::<AccentPolicy>(),
        };
        funcao(hwnd, &mut dados) != 0
    }
}

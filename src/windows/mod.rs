//! Tudo que conversa diretamente com o Windows fica nesta pasta.

pub mod gravador;
pub mod reprodutor;

use crate::robo::Tela;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

/// Tecla que encerra a gravação e interrompe a reprodução.
pub const TECLA_PARAR: u16 = 0x79; // F10
/// Tecla que pausa e retoma a gravação (use ao digitar senhas).
pub const TECLA_PAUSAR: u16 = 0x78; // F9

/// Pede ao Windows coordenadas em pixels reais, mesmo com zoom de 125%, 150% etc.
pub fn ativar_pixels_reais() {
    // SAFETY: chamada simples, sem ponteiros nossos. Se falhar, o programa segue funcionando.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Área que cobre todos os monitores.
pub fn tela_atual() -> Tela {
    // SAFETY: GetSystemMetrics só lê um valor do sistema.
    unsafe {
        Tela {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            largura: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            altura: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

//! Modo de captura: usa "hooks" do Windows para ouvir o mouse e o teclado.

// Alerta falso do Clippy no alvo windows-gnu: o valor abaixo já é `const`.
#![allow(clippy::missing_const_for_thread_local)]

use super::{TECLA_PARAR, TECLA_PAUSAR};
use crate::gravacao::Gravacao;
use crate::robo::{Acao, Botao, Passo};
use std::cell::RefCell;
use std::ptr::null_mut;
use std::time::Instant;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    // Os hooks chamam nossas funções na mesma thread que os instalou,
    // por isso o estado pode ficar guardado nessa thread.
    static ESTADO: RefCell<Option<Gravacao>> = const { RefCell::new(None) };
}

/// Grava até o usuário apertar F10.
pub fn gravar() -> Result<Vec<Passo>, String> {
    ESTADO.with(|e| *e.borrow_mut() = Some(Gravacao::nova(Instant::now())));

    // SAFETY: as funções de hook têm a assinatura exigida pelo Windows e são
    // removidas antes de sairmos desta função.
    unsafe {
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_mouse), null_mut(), 0);
        if mouse.is_null() {
            return Err("o Windows não permitiu capturar o mouse".into());
        }
        let teclado = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_teclado), null_mut(), 0);
        if teclado.is_null() {
            UnhookWindowsHookEx(mouse);
            return Err("o Windows não permitiu capturar o teclado".into());
        }

        // Loop de mensagens: sem ele, os hooks nunca são chamados.
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(mouse);
        UnhookWindowsHookEx(teclado);
    }

    ESTADO
        .with(|e| e.borrow_mut().take())
        .map(Gravacao::finalizar)
        .ok_or_else(|| "a gravação foi perdida".into())
}

fn registrar(acao: Acao) {
    ESTADO.with(|e| {
        if let Some(g) = e.borrow_mut().as_mut() {
            g.registrar(acao, Instant::now());
        }
    });
}

// Os hooks precisam ser rápidos: o Windows ignora um hook que demora demais.
unsafe extern "system" fn hook_mouse(codigo: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if codigo == HC_ACTION as i32 {
        // SAFETY: para WH_MOUSE_LL o Windows garante que lparam aponta para MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        // Ignora eventos criados por programas (inclusive pelo próprio robô).
        if info.flags & LLMHF_INJECTED == 0 {
            let (x, y) = (info.pt.x, info.pt.y);
            // A metade alta de mouseData traz a rolagem ou o número do botão lateral.
            let alto = (info.mouseData >> 16) as u16;
            let botao = |botao, pressionado| Acao::Botao {
                botao,
                pressionado,
                x,
                y,
            };
            let lateral = if alto == XBUTTON1 {
                Botao::Voltar
            } else {
                Botao::Avancar
            };
            let acao = match wparam as u32 {
                WM_MOUSEMOVE => Some(Acao::Mover { x, y }),
                WM_LBUTTONDOWN => Some(botao(Botao::Esquerdo, true)),
                WM_LBUTTONUP => Some(botao(Botao::Esquerdo, false)),
                WM_RBUTTONDOWN => Some(botao(Botao::Direito, true)),
                WM_RBUTTONUP => Some(botao(Botao::Direito, false)),
                WM_MBUTTONDOWN => Some(botao(Botao::Meio, true)),
                WM_MBUTTONUP => Some(botao(Botao::Meio, false)),
                WM_XBUTTONDOWN => Some(botao(lateral, true)),
                WM_XBUTTONUP => Some(botao(lateral, false)),
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Some(Acao::Rolar {
                    delta: i32::from(alto as i16),
                    horizontal: wparam as u32 == WM_MOUSEHWHEEL,
                    x,
                    y,
                }),
                _ => None,
            };
            if let Some(acao) = acao {
                registrar(acao);
            }
        }
    }
    // SAFETY: repassa o evento para o resto do sistema.
    unsafe { CallNextHookEx(null_mut(), codigo, wparam, lparam) }
}

unsafe extern "system" fn hook_teclado(codigo: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if codigo == HC_ACTION as i32 {
        // SAFETY: para WH_KEYBOARD_LL o Windows garante que lparam aponta para KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if info.flags & LLKHF_INJECTED == 0 {
            let tecla = info.vkCode as u16;
            let pressionada = info.flags & LLKHF_UP == 0;

            if tecla == TECLA_PARAR {
                if pressionada {
                    // SAFETY: encerra o loop de mensagens desta thread.
                    unsafe { PostQuitMessage(0) };
                }
                return 1; // o F10 não chega aos outros programas
            }
            if tecla == TECLA_PAUSAR {
                if pressionada {
                    ESTADO.with(|e| {
                        if let Some(g) = e.borrow_mut().as_mut() {
                            if let Some(pausado) = g.apertar_pausa(Instant::now()) {
                                println!(
                                    "{}",
                                    if pausado {
                                        "PAUSADO: nada está sendo gravado. F9 para continuar."
                                    } else {
                                        "Gravando novamente."
                                    }
                                );
                            }
                        }
                    });
                } else {
                    ESTADO.with(|e| {
                        if let Some(g) = e.borrow_mut().as_mut() {
                            g.soltar_pausa();
                        }
                    });
                }
                return 1;
            }

            registrar(Acao::Tecla {
                codigo: tecla,
                scan: info.scanCode as u16,
                estendida: info.flags & LLKHF_EXTENDED != 0,
                pressionada,
            });
        }
    }
    // SAFETY: repassa o evento para o resto do sistema.
    unsafe { CallNextHookEx(null_mut(), codigo, wparam, lparam) }
}

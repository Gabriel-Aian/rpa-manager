//! Reprodução: envia ao Windows os mesmos eventos que foram gravados.

use super::{tela_atual, TECLA_PARAR};
use crate::calculo::{espera_ajustada, posicao_absoluta};
use crate::robo::{Acao, Botao, Robo};
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static PARAR: AtomicBool = AtomicBool::new(false);

#[derive(Debug, PartialEq, Eq)]
pub enum Fim {
    Concluido,
    Interrompido,
}

pub fn reproduzir(robo: &Robo, velocidade: f64, repeticoes: u32) -> Result<Fim, String> {
    PARAR.store(false, Ordering::SeqCst);
    vigiar_tecla_de_parada()?;

    let mut segurados: Vec<Acao> = Vec::new();
    let resultado = executar(robo, velocidade, repeticoes, &mut segurados);

    // Aconteça o que acontecer, nenhuma tecla ou botão fica preso.
    for acao in segurados.iter().rev() {
        let _ = enviar(&soltar(acao));
    }
    resultado
}

fn executar(
    robo: &Robo,
    velocidade: f64,
    repeticoes: u32,
    segurados: &mut Vec<Acao>,
) -> Result<Fim, String> {
    for volta in 1..=repeticoes {
        if repeticoes > 1 {
            println!("Repetição {volta} de {repeticoes}");
        }
        for passo in &robo.passos {
            if !esperar(espera_ajustada(passo.espera_ms, velocidade)) {
                return Ok(Fim::Interrompido);
            }
            enviar(&passo.acao)?;
            acompanhar(segurados, &passo.acao);
        }
        if volta < repeticoes && !esperar(Duration::from_secs(1)) {
            return Ok(Fim::Interrompido);
        }
    }
    Ok(Fim::Concluido)
}

/// Espera em pedaços pequenos para o F10 responder na hora. Devolve false se foi pedido parar.
fn esperar(total: Duration) -> bool {
    let inicio = Instant::now();
    loop {
        if PARAR.load(Ordering::SeqCst) {
            return false;
        }
        let passou = inicio.elapsed();
        if passou >= total {
            return true;
        }
        thread::sleep((total - passou).min(Duration::from_millis(10)));
    }
}

/// Guarda o que está pressionado no momento.
fn acompanhar(segurados: &mut Vec<Acao>, acao: &Acao) {
    match *acao {
        Acao::Botao {
            botao, pressionado, ..
        } => {
            segurados.retain(|a| !matches!(a, Acao::Botao { botao: b, .. } if *b == botao));
            if pressionado {
                segurados.push(acao.clone());
            }
        }
        Acao::Tecla {
            codigo,
            estendida,
            pressionada,
            ..
        } => {
            segurados.retain(|a| {
                !matches!(a, Acao::Tecla { codigo: c, estendida: e, .. }
                    if *c == codigo && *e == estendida)
            });
            if pressionada {
                segurados.push(acao.clone());
            }
        }
        _ => {}
    }
}

/// A ação que desfaz um "pressionar". O botão é solto onde o cursor estiver.
fn soltar(acao: &Acao) -> Acao {
    let mut solta = acao.clone();
    match &mut solta {
        Acao::Botao {
            pressionado, x, y, ..
        } => {
            *pressionado = false;
            let mut ponto = windows_sys::Win32::Foundation::POINT { x: *x, y: *y };
            // SAFETY: ponteiro válido para uma variável local.
            unsafe { GetCursorPos(&mut ponto) };
            (*x, *y) = (ponto.x, ponto.y);
        }
        Acao::Tecla { pressionada, .. } => *pressionada = false,
        _ => {}
    }
    solta
}

fn mouse(x: i32, y: i32, extra: MOUSE_EVENT_FLAGS, dados: u32) -> INPUT {
    let tela = tela_atual();
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: posicao_absoluta(x, tela.x, tela.largura),
                dy: posicao_absoluta(y, tela.y, tela.altura),
                mouseData: dados,
                dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | extra,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn enviar(acao: &Acao) -> Result<(), String> {
    let entrada = match *acao {
        Acao::Mover { x, y } => mouse(x, y, 0, 0),
        Acao::Botao {
            botao,
            pressionado,
            x,
            y,
        } => {
            let (descer, subir, dados) = match botao {
                Botao::Esquerdo => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
                Botao::Direito => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
                Botao::Meio => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
                Botao::Voltar => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, u32::from(XBUTTON1)),
                Botao::Avancar => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, u32::from(XBUTTON2)),
            };
            mouse(x, y, if pressionado { descer } else { subir }, dados)
        }
        Acao::Rolar {
            delta,
            horizontal,
            x,
            y,
        } => {
            let tipo = if horizontal {
                MOUSEEVENTF_HWHEEL
            } else {
                MOUSEEVENTF_WHEEL
            };
            mouse(x, y, tipo, delta as u32)
        }
        Acao::Tecla {
            codigo,
            scan,
            estendida,
            pressionada,
        } => {
            let mut sinais: KEYBD_EVENT_FLAGS = 0;
            if estendida {
                sinais |= KEYEVENTF_EXTENDEDKEY;
            }
            if !pressionada {
                sinais |= KEYEVENTF_KEYUP;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: codigo,
                        wScan: scan,
                        dwFlags: sinais,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }
        }
    };

    // SAFETY: enviamos exatamente uma estrutura INPUT válida.
    let enviados = unsafe { SendInput(1, &entrada, size_of::<INPUT>() as i32) };
    if enviados == 1 {
        Ok(())
    } else {
        Err(
            "o Windows bloqueou o robô. A tela pode estar bloqueada ou a janela \
             pode ser de um programa aberto como administrador."
                .into(),
        )
    }
}

/// Fica ouvindo o F10 em paralelo enquanto o robô trabalha.
fn vigiar_tecla_de_parada() -> Result<(), String> {
    let (avisar, aguardar) = mpsc::channel();
    // A thread termina sozinha quando o programa é encerrado.
    thread::spawn(move || {
        // SAFETY: o hook tem a assinatura exigida e vive enquanto o loop de mensagens roda.
        unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_parada), null_mut(), 0);
            let _ = avisar.send(!hook.is_null());
            if hook.is_null() {
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(hook);
        }
    });
    match aguardar.recv() {
        Ok(true) => Ok(()),
        _ => Err("não consegui ativar a tecla de parada; o robô não foi iniciado".into()),
    }
}

unsafe extern "system" fn hook_parada(codigo: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if codigo == HC_ACTION as i32 {
        // SAFETY: para WH_KEYBOARD_LL o Windows garante que lparam aponta para KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if info.flags & LLKHF_INJECTED == 0 && info.vkCode as u16 == TECLA_PARAR {
            PARAR.store(true, Ordering::SeqCst);
            return 1;
        }
    }
    // SAFETY: repassa o evento para o resto do sistema.
    unsafe { CallNextHookEx(null_mut(), codigo, wparam, lparam) }
}

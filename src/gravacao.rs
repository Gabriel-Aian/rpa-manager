//! Regras da gravação (tempos, pausa e teclas presas). Não depende do Windows,
//! por isso pode ser testada automaticamente.

use crate::robo::{Acao, Botao, Passo};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Intervalo mínimo entre dois movimentos gravados, para o arquivo não ficar enorme.
const INTERVALO_MOVIMENTO: Duration = Duration::from_millis(10);
/// Espera colocada antes da primeira ação feita depois de uma pausa.
const ESPERA_APOS_PAUSA: Duration = Duration::from_millis(500);

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
enum Segurado {
    Botao(Botao),
    Tecla(u16, bool),
}

pub struct Gravacao {
    passos: Vec<Passo>,
    ultimo: Instant,
    pausado: bool,
    tecla_pausa_abaixada: bool,
    /// Teclas e botões cujo "pressionar" foi gravado e ainda não foram soltos.
    segurados: HashSet<Segurado>,
}

impl Gravacao {
    pub fn nova(agora: Instant) -> Self {
        Self {
            passos: Vec::new(),
            ultimo: agora,
            pausado: false,
            tecla_pausa_abaixada: false,
            segurados: HashSet::new(),
        }
    }

    pub fn registrar(&mut self, acao: Acao, agora: Instant) {
        let (item, pressionando) = match acao {
            Acao::Botao {
                botao, pressionado, ..
            } => (Some(Segurado::Botao(botao)), pressionado),
            Acao::Tecla {
                codigo,
                estendida,
                pressionada,
                ..
            } => (Some(Segurado::Tecla(codigo, estendida)), pressionada),
            _ => (None, false),
        };

        match item {
            // "Soltar" só é gravado se o "pressionar" foi gravado, mesmo durante a pausa.
            Some(item) if !pressionando => {
                if !self.segurados.remove(&item) {
                    return;
                }
            }
            _ if self.pausado => return,
            Some(item) => {
                self.segurados.insert(item);
            }
            None => {}
        }

        let espera = agora.saturating_duration_since(self.ultimo);
        let movimento = matches!(acao, Acao::Mover { .. });
        if movimento && espera < INTERVALO_MOVIMENTO && !self.passos.is_empty() {
            return;
        }

        self.passos.push(Passo {
            espera_ms: espera.as_millis() as u64,
            acao,
        });
        self.ultimo = agora;
    }

    /// Alterna a pausa. Devolve o novo estado, ou None se for só a repetição
    /// automática da tecla segurada.
    pub fn apertar_pausa(&mut self, agora: Instant) -> Option<bool> {
        if self.tecla_pausa_abaixada {
            return None;
        }
        self.tecla_pausa_abaixada = true;
        self.pausado = !self.pausado;
        if !self.pausado {
            // O tempo parado não entra no robô.
            self.ultimo = agora.checked_sub(ESPERA_APOS_PAUSA).unwrap_or(agora);
        }
        Some(self.pausado)
    }

    pub fn soltar_pausa(&mut self) {
        self.tecla_pausa_abaixada = false;
    }

    pub fn finalizar(self) -> Vec<Passo> {
        self.passos
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tecla(codigo: u16, pressionada: bool) -> Acao {
        Acao::Tecla {
            codigo,
            scan: 0,
            estendida: false,
            pressionada,
        }
    }

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    fn calcula_esperas() {
        let t = Instant::now();
        let mut g = Gravacao::nova(t);
        g.registrar(tecla(65, true), ms(t, 100));
        g.registrar(tecla(65, false), ms(t, 180));
        let esperas: Vec<u64> = g.finalizar().iter().map(|p| p.espera_ms).collect();
        assert_eq!(esperas, vec![100, 80]);
    }

    #[test]
    fn ignora_soltar_sem_pressionar() {
        let t = Instant::now();
        let mut g = Gravacao::nova(t);
        // Ex.: o Enter usado para digitar o comando é solto depois que a gravação começa.
        g.registrar(tecla(13, false), ms(t, 5));
        assert!(g.finalizar().is_empty());
    }

    #[test]
    fn pausa_esconde_a_senha_e_o_tempo_parado() {
        let t = Instant::now();
        let mut g = Gravacao::nova(t);
        g.registrar(tecla(16, true), ms(t, 100)); // Shift segurado antes da pausa
        assert_eq!(g.apertar_pausa(ms(t, 200)), Some(true));
        assert_eq!(g.apertar_pausa(ms(t, 230)), None); // repetição automática
        g.soltar_pausa();
        g.registrar(tecla(16, false), ms(t, 300)); // precisa ser gravado
        g.registrar(tecla(65, true), ms(t, 400)); // senha: não pode ser gravada
        g.registrar(tecla(65, false), ms(t, 450));
        assert_eq!(g.apertar_pausa(ms(t, 60_000)), Some(false));
        g.registrar(tecla(13, true), ms(t, 60_100));
        let passos = g.finalizar();
        assert_eq!(passos.len(), 3);
        assert!(passos
            .iter()
            .all(|p| !matches!(p.acao, Acao::Tecla { codigo: 65, .. })));
        assert_eq!(passos[2].espera_ms, 600);
    }

    #[test]
    fn reduz_movimentos_mas_mantem_cliques() {
        let t = Instant::now();
        let mut g = Gravacao::nova(t);
        for i in 1..=100 {
            g.registrar(Acao::Mover { x: i, y: i }, ms(t, i as u64));
        }
        g.registrar(
            Acao::Botao {
                botao: Botao::Esquerdo,
                pressionado: true,
                x: 100,
                y: 100,
            },
            ms(t, 101),
        );
        let passos = g.finalizar();
        assert!(passos.len() <= 12, "foram {}", passos.len());
        assert!(matches!(passos.last().unwrap().acao, Acao::Botao { .. }));
    }
}

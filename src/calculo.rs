//! Contas usadas na reprodução.

use std::time::Duration;

/// Converte um pixel para a escala de 0 a 65535 que o Windows usa em posições absolutas.
/// O arredondamento é para cima porque o Windows arredonda para baixo na volta.
pub fn posicao_absoluta(pixel: i32, origem: i32, tamanho: i32) -> i32 {
    let tamanho = i64::from(tamanho.max(1));
    let relativo = (i64::from(pixel) - i64::from(origem)).clamp(0, tamanho - 1);
    ((relativo * 65536 + tamanho - 1) / tamanho) as i32
}

/// Velocidade 2.0 = o dobro da velocidade (metade da espera).
pub fn espera_ajustada(espera_ms: u64, velocidade: f64) -> Duration {
    Duration::from_millis((espera_ms as f64 / velocidade).round() as u64)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta_cai_no_mesmo_pixel() {
        // Inclui monitor à esquerda do principal (origem negativa) e telas grandes.
        for (origem, tamanho) in [(0, 1366), (0, 1920), (-1920, 3840), (0, 7680)] {
            for pixel in origem..origem + tamanho {
                let absoluto = i64::from(posicao_absoluta(pixel, origem, tamanho));
                let volta = absoluto * i64::from(tamanho) / 65536 + i64::from(origem);
                assert_eq!(
                    volta,
                    i64::from(pixel),
                    "origem {origem}, tamanho {tamanho}"
                );
                assert!((0..65536).contains(&absoluto));
            }
        }
    }

    #[test]
    fn velocidade_muda_a_espera() {
        assert_eq!(espera_ajustada(1000, 2.0), Duration::from_millis(500));
        assert_eq!(espera_ajustada(1000, 0.5), Duration::from_millis(2000));
    }
}

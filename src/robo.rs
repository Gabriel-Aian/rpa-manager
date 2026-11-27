//! O que é um robô e como ele é salvo em disco.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Pasta onde os robôs ficam salvos (um arquivo .json por robô).
pub const PASTA: &str = "robos";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Botao {
    Esquerdo,
    Direito,
    Meio,
    Voltar,
    Avancar,
}

/// Uma ação gravada. Arrastar é: Botao (pressionado) + vários Mover + Botao (solto).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Acao {
    Mover {
        x: i32,
        y: i32,
    },
    Botao {
        botao: Botao,
        pressionado: bool,
        x: i32,
        y: i32,
    },
    Rolar {
        delta: i32,
        horizontal: bool,
        x: i32,
        y: i32,
    },
    Tecla {
        codigo: u16,
        scan: u16,
        estendida: bool,
        pressionada: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Passo {
    /// Tempo de espera, em milissegundos, antes de executar a ação.
    pub espera_ms: u64,
    #[serde(flatten)]
    pub acao: Acao,
}

/// Área total dos monitores no momento da gravação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tela {
    pub x: i32,
    pub y: i32,
    pub largura: i32,
    pub altura: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Robo {
    pub nome: String,
    pub tela: Tela,
    pub passos: Vec<Passo>,
}

/// Aceita só letras, números, "-" e "_", para o nome nunca sair da pasta de robôs.
pub fn validar_nome(nome: &str) -> Result<(), String> {
    let ok = !nome.is_empty()
        && nome.len() <= 60
        && nome
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "nome inválido: '{nome}'. Use até 60 letras, números, '-' ou '_' (sem espaços)."
        ))
    }
}

pub fn caminho(pasta: &Path, nome: &str) -> Result<PathBuf, String> {
    validar_nome(nome)?;
    Ok(pasta.join(format!("{nome}.json")))
}

/// Salva um robô novo. Não sobrescreve um que já existe.
pub fn salvar(pasta: &Path, robo: &Robo) -> Result<PathBuf, String> {
    let destino = caminho(pasta, &robo.nome)?;
    fs::create_dir_all(pasta).map_err(|e| format!("não consegui criar a pasta: {e}"))?;
    let json = serde_json::to_string_pretty(robo).map_err(|e| e.to_string())?;
    let mut arquivo = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destino)
        .map_err(|e| format!("não consegui criar {}: {e}", destino.display()))?;
    arquivo
        .write_all(json.as_bytes())
        .map_err(|e| format!("não consegui salvar: {e}"))?;
    Ok(destino)
}

pub fn carregar(pasta: &Path, nome: &str) -> Result<Robo, String> {
    let origem = caminho(pasta, nome)?;
    let texto =
        fs::read_to_string(&origem).map_err(|e| format!("não encontrei o robô '{nome}': {e}"))?;
    serde_json::from_str(&texto).map_err(|e| format!("arquivo do robô com erro: {e}"))
}

pub fn listar(pasta: &Path) -> Vec<String> {
    let Ok(entradas) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = entradas
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    nomes.sort();
    nomes
}

pub fn excluir(pasta: &Path, nome: &str) -> Result<(), String> {
    fs::remove_file(caminho(pasta, nome)?)
        .map_err(|e| format!("não consegui excluir '{nome}': {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo(nome: &str) -> Robo {
        Robo {
            nome: nome.into(),
            tela: Tela {
                x: 0,
                y: 0,
                largura: 1920,
                altura: 1080,
            },
            passos: vec![
                Passo {
                    espera_ms: 10,
                    acao: Acao::Botao {
                        botao: Botao::Esquerdo,
                        pressionado: true,
                        x: 5,
                        y: 6,
                    },
                },
                Passo {
                    espera_ms: 20,
                    acao: Acao::Rolar {
                        delta: -120,
                        horizontal: false,
                        x: 5,
                        y: 6,
                    },
                },
                Passo {
                    espera_ms: 30,
                    acao: Acao::Tecla {
                        codigo: 65,
                        scan: 30,
                        estendida: false,
                        pressionada: true,
                    },
                },
            ],
        }
    }

    fn pasta_temporaria(rotulo: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rpa-teste-{rotulo}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn salva_carrega_lista_e_exclui() {
        let pasta = pasta_temporaria("ciclo");
        let robo = exemplo("relatorio_diario");
        salvar(&pasta, &robo).unwrap();
        assert_eq!(carregar(&pasta, "relatorio_diario").unwrap(), robo);
        assert_eq!(listar(&pasta), vec!["relatorio_diario".to_string()]);
        excluir(&pasta, "relatorio_diario").unwrap();
        assert!(listar(&pasta).is_empty());
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn nao_sobrescreve() {
        let pasta = pasta_temporaria("duplicado");
        salvar(&pasta, &exemplo("a")).unwrap();
        assert!(salvar(&pasta, &exemplo("a")).is_err());
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn recusa_nomes_perigosos() {
        for nome in ["", "../x", "a b", "c:\\x", "a/b", "x.json"] {
            assert!(validar_nome(nome).is_err(), "deveria recusar {nome:?}");
        }
        assert!(validar_nome("relatório-2_final").is_ok());
    }
}

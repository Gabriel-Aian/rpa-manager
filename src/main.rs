//! Ponto de entrada: lê o comando digitado e chama a parte certa.

// Fora do Windows só as partes testáveis são compiladas.
#![cfg_attr(not(windows), allow(dead_code))]

mod calculo;
mod gravacao;
mod robo;
#[cfg(windows)]
mod windows;

use std::path::Path;
use std::process::ExitCode;

const AJUDA: &str = "\
RPA Manager - versão inicial

Comandos:
  rpa gravar <nome>                  grava um robô novo
  rpa rodar <nome> [opções]          executa um robô
      --velocidade <n>               0.1 a 10 (padrão: 1)
      --repetir <n>                  1 a 1000 (padrão: 1)
  rpa listar                         mostra os robôs salvos
  rpa excluir <nome>                 apaga um robô

Durante a gravação:  F9 pausa/continua (use ao digitar senhas), F10 encerra.
Durante a execução:  F10 interrompe.";

#[derive(Debug, PartialEq)]
enum Comando {
    Gravar(String),
    Rodar {
        nome: String,
        velocidade: f64,
        repeticoes: u32,
    },
    Listar,
    Excluir(String),
    Ajuda,
}

fn interpretar(args: &[String]) -> Result<Comando, String> {
    let partes: Vec<&str> = args.iter().map(String::as_str).collect();
    match partes.as_slice() {
        [] | ["ajuda" | "--help" | "-h"] => Ok(Comando::Ajuda),
        ["listar"] => Ok(Comando::Listar),
        ["gravar", nome] => Ok(Comando::Gravar((*nome).into())),
        ["excluir", nome] => Ok(Comando::Excluir((*nome).into())),
        ["rodar", nome, opcoes @ ..] => {
            let mut velocidade = 1.0_f64;
            let mut repeticoes = 1_u32;
            for par in opcoes.chunks(2) {
                match par {
                    ["--velocidade", v] => {
                        velocidade = v
                            .replace(',', ".")
                            .parse()
                            .ok()
                            .filter(|v| (0.1..=10.0).contains(v))
                            .ok_or("a velocidade deve ser um número de 0.1 a 10")?;
                    }
                    ["--repetir", v] => {
                        repeticoes = v
                            .parse()
                            .ok()
                            .filter(|v| (1..=1000).contains(v))
                            .ok_or("as repetições devem ser um número de 1 a 1000")?;
                    }
                    _ => return Err(format!("opção desconhecida ou sem valor: {}", par[0])),
                }
            }
            Ok(Comando::Rodar {
                nome: (*nome).into(),
                velocidade,
                repeticoes,
            })
        }
        _ => Err("comando não reconhecido. Digite 'rpa ajuda'.".into()),
    }
}

fn executar(comando: Comando) -> Result<(), String> {
    let pasta = Path::new(robo::PASTA);
    match comando {
        Comando::Ajuda => println!("{AJUDA}"),
        Comando::Listar => {
            let nomes = robo::listar(pasta);
            if nomes.is_empty() {
                println!("Nenhum robô salvo ainda.");
            }
            for nome in nomes {
                println!("- {nome}");
            }
        }
        Comando::Excluir(nome) => {
            robo::excluir(pasta, &nome)?;
            println!("Robô '{nome}' excluído.");
        }
        Comando::Gravar(nome) => gravar(pasta, nome)?,
        Comando::Rodar {
            nome,
            velocidade,
            repeticoes,
        } => rodar(pasta, &nome, velocidade, repeticoes)?,
    }
    Ok(())
}

#[cfg(windows)]
fn contagem_regressiva() {
    for n in (1..=3).rev() {
        println!("{n}...");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(windows)]
fn gravar(pasta: &Path, nome: String) -> Result<(), String> {
    // Confere o nome antes, para não perder uma gravação no final.
    if robo::caminho(pasta, &nome)?.exists() {
        return Err(format!(
            "já existe um robô chamado '{nome}'. Escolha outro nome ou exclua o antigo."
        ));
    }
    println!("A gravação começa em:");
    contagem_regressiva();
    println!("GRAVANDO. F9 pausa (senhas), F10 encerra.");
    let tela = windows::tela_atual();
    let passos = windows::gravador::gravar()?;
    if passos.is_empty() {
        println!("Nada foi gravado.");
        return Ok(());
    }
    let total = passos.len();
    let destino = robo::salvar(pasta, &robo::Robo { nome, tela, passos })?;
    println!("Salvo: {} ({total} passos)", destino.display());
    Ok(())
}

#[cfg(windows)]
fn rodar(pasta: &Path, nome: &str, velocidade: f64, repeticoes: u32) -> Result<(), String> {
    use windows::reprodutor::{reproduzir, Fim};

    let robo = robo::carregar(pasta, nome)?;
    if robo.tela != windows::tela_atual() {
        return Err(
            "a resolução ou a disposição dos monitores mudou desde a gravação. \
             Os cliques cairiam no lugar errado; grave o robô novamente."
                .into(),
        );
    }
    println!("O robô '{nome}' começa em (F10 interrompe):");
    contagem_regressiva();
    match reproduzir(&robo, velocidade, repeticoes)? {
        Fim::Concluido => println!("Concluído."),
        Fim::Interrompido => println!("Interrompido pelo usuário."),
    }
    Ok(())
}

#[cfg(not(windows))]
fn gravar(_: &Path, _: String) -> Result<(), String> {
    Err("a gravação só funciona no Windows".into())
}

#[cfg(not(windows))]
fn rodar(_: &Path, _: &str, _: f64, _: u32) -> Result<(), String> {
    Err("a execução só funciona no Windows".into())
}

fn main() -> ExitCode {
    #[cfg(windows)]
    windows::ativar_pixels_reais();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match interpretar(&args).and_then(executar) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("Erro: {erro}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ler(linha: &str) -> Result<Comando, String> {
        let args: Vec<String> = linha.split_whitespace().map(String::from).collect();
        interpretar(&args)
    }

    #[test]
    fn le_opcoes_de_execucao() {
        assert_eq!(
            ler("rodar teste --velocidade 1,5 --repetir 3"),
            Ok(Comando::Rodar {
                nome: "teste".into(),
                velocidade: 1.5,
                repeticoes: 3
            })
        );
    }

    #[test]
    fn recusa_valores_invalidos() {
        for linha in [
            "rodar t --velocidade 0",
            "rodar t --velocidade NaN",
            "rodar t --repetir 0",
            "rodar t --repetir",
            "rodar t --outra 1",
            "gravar",
        ] {
            assert!(ler(linha).is_err(), "deveria recusar: {linha}");
        }
    }
}

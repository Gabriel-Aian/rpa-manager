# RPA Manager (versão inicial)

Grava mouse e teclado no Windows e repete depois.

## Baixar

Pegue o `rpa-windows.zip` na página de [Releases](../../releases/latest). Não precisa instalar nada.

O executável não tem assinatura digital e captura o teclado, por isso o Windows ou o antivírus
podem alertar ou bloquear. Em computador de empresa, peça autorização ao TI antes de executar.

## Como usar

Abra o PowerShell na pasta extraída:

```powershell
.\rpa.exe gravar teste
.\rpa.exe rodar teste
.\rpa.exe rodar teste --velocidade 0.5 --repetir 3
.\rpa.exe listar
.\rpa.exe excluir teste
```

| Tecla | Na gravação | Na execução |
|---|---|---|
| F9 | pausa e continua | (nenhuma função) |
| F10 | encerra e salva | interrompe |

Em alguns notebooks é preciso segurar `Fn` junto.

## Primeiro teste

1. Abra o Bloco de Notas e deixe a janela em um lugar fixo.
2. Rode `gravar teste`. Durante a contagem, não mexa em nada.
3. Clique no Bloco de Notas, digite algo, role, arraste para selecionar o texto e aperte F10.
4. Volte a janela ao estado inicial e rode `rodar teste`.

## Cuidados

- **Senhas:** o que você digita é salvo em texto puro na pasta `robos`. Aperte F9 antes de digitar uma senha.
- **Posições:** os cliques usam a posição na tela. Mantenha as janelas no mesmo lugar e tamanho.
- **Programas como administrador:** o robô não consegue controlá-los, e o F10 pode não ser ouvido
  enquanto a janela deles estiver em foco.
- **Acesso remoto:** eventos gerados por outros programas são ignorados, então gravar por
  área de trabalho remota pode não registrar nada.
- **Antivírus:** programas que capturam teclado podem ser bloqueados. Em PC de empresa, fale com o TI.

## Compilar no seu computador (opcional)

Só é necessário para alterar o código:

1. Microsoft C++ Build Tools, com a opção "Desktop development with C++".
2. Rust: `winget install --id Rustlang.Rustup`.
3. `cargo test` e depois `cargo build --release` (o executável fica em `target\release`).

## Publicar uma versão

A cada envio para `main`, o GitHub Actions testa e compila. Um release novo é criado quando a
`version` do `Cargo.toml` muda (ao mudar, atualize também o `Cargo.lock` com `cargo check`).

## Onde está cada coisa

| Arquivo | O que faz |
|---|---|
| `src/main.rs` | lê os comandos |
| `src/robo.rs` | formato do robô e arquivos |
| `src/gravacao.rs` | tempos, pausa e teclas presas |
| `src/calculo.rs` | conversão de posição e velocidade |
| `src/windows/gravador.rs` | captura (hooks do Windows) |
| `src/windows/reprodutor.rs` | reprodução (`SendInput`) e parada de emergência |

## Licença

Distribuído sob a [licença MIT](LICENSE).

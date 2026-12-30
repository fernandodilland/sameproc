# sameproc

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

Salva qual processo era, e não só o número dele, para saber depois se esse mesmo processo continua rodando.

Muitos programas deixam o seu número em um arquivo, e outro pergunta com `kill(pid, 0)` se eles continuam rodando.
Mas o sistema dá a outro o número de um processo que terminou. Aí um serviço não inicia “porque já está rodando”, ou
o programa encerrado é outro. Em um contêiner isso acontece a toda hora, porque o número quase sempre é 1.

**Se você só quer que um programa não rode duas vezes, use
[`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) da biblioteca padrão.** O
sistema libera a trava quando o programa termina, seja como for, e não há nenhum número para verificar.

## Uso

```sh
cargo add sameproc
```

```rust
use sameproc::{Process, Status};

let me = Process::current()?;
fs::write("server.pid", me.to_string())?; // One line of text, which starts with the number.

// Another day, or in another program.
let saved: Process = fs::read_to_string("server.pid")?.parse()?;
match saved.status()? {
    Status::Running => {} // It is the same one.
    Status::Gone => {}    // It ended, also if another one has its number now.
    _ => {}               // It is not known. See below.
}
saved.terminate()?;
```

(“Uma linha de texto, que começa com o número”, “outro dia, ou em outro programa”, “é o mesmo”, “terminou, mesmo que
outro tenha agora o número dele”, e “não se sabe: veja abaixo”)

- `Process::of(id)` é para um processo filho. Chame-o antes de esperar pelo filho, enquanto o número ainda é dele.
- `terminate` envia `SIGTERM` e `kill` envia `SIGKILL`, só se for o mesmo processo. No Windows, os dois o encerram na
  hora.
- Um arquivo que só tem um número, como os de outros programas, dá o erro `ParseError::OnlyNumber`.

Isto é o que o [service.rs](../examples/service.rs) imprime:

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## Quando não se sabe

| `status` | | O que fazer |
|---|---|---|
| `Running` | É esse processo | |
| `Gone` | Terminou. Se ninguém esperou por ele ainda, também está aqui | |
| `OtherBoot` | Foi salvo antes de o computador reiniciar, ou em outro computador | Se nenhum outro computador usa o arquivo, terminou |
| `OtherContainer` | Foi salvo em outro contêiner, ou fora deste | Se nenhum outro contêiner usa o arquivo, terminou |
| `Hidden` | O número está em uso, e este usuário não pode ver por qual processo | Perguntar a uma pessoa, ou tentar com outro usuário |

Ele nunca diz `Running` nem `Gone` sem ter certeza. `OtherBoot` e `OtherContainer` só são conhecidos no Linux.

## Como ele sabe

| | O que é salvo | Como ele o encerra |
|---|---|---|
| Linux | A inicialização do computador, o contêiner, quando o processo começou e o inode do seu `pidfd` | Pelo `pidfd`: não pode ser outro |
| Windows | Quando começou, em unidades de 100 ns | Por um handle aberto: não pode ser outro |
| macOS | Quando começou, com precisão de um segundo | Pelo número, logo depois de verificar |

O inode de um `pidfd` não é reutilizado até o computador reiniciar, e existe [desde o Linux
6.9](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html). Antes, ou em 32 bits, só se usa a hora de
início, que vai em passos de 10 ms. Sem um `pidfd`, antes do Linux 5.3 ou em um contêiner que não o permite, o
processo é encerrado pelo número, como no macOS.

No macOS, ele executa `/bin/ps`, porque a função que dá essa informação precisa de `unsafe`.

## O que ele não faz

- Ele não é uma trava: dois programas que iniciam ao mesmo tempo podem ver `Gone` os dois.
- Ele não espera o processo terminar, nem olha os filhos dele.
- Ele não serve para segurança. Quem pode escrever no arquivo pode colocar nele qualquer processo.
- Em outros sistemas, cada função dá o erro `Unsupported`.

## Como foi verificado

No Linux 6.12:

- Com um número reutilizado de verdade, 300 vezes seguidas, em um contêiner próprio: ele nunca disse que o segundo
  processo era o primeiro, e nunca o encerrou. Em 278 delas, até a hora de início dos dois era a mesma, então só o
  inode os diferenciava.
- As marcas de 366 processos, de todos os usuários de um computador, contra o `psutil` 7.2 e o `pidfd` do Python:
  todas iguais.
- Perguntar o estado leva 18 µs.

**No Windows e no macOS**, os testes dele rodam na CI do repositório, e a versão 1.0.0 foi publicada depois que eles
passaram nos dois. O que está acima só foi feito no Linux. O `ps` do macOS 27.2.1 também foi consultado sobre um
processo em execução, um que terminou, um que terminou e pelo qual ninguém esperou, e um número grande demais: ele
responde o que o código espera.

## Versão mínima de Rust suportada

Rust 1.88. No Linux e no macOS, ele usa o [rustix](https://crates.io/crates/rustix), e no Windows, o
[winsafe](https://crates.io/crates/winsafe).

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/sameproc/discussions) para perguntas.

## Licença

O [sameproc](https://github.com/fernandodilland/sameproc) é distribuído sob a [licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

# sameproc

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

Guarda cuál proceso era, y no solo su número, para saber después si ese mismo proceso sigue corriendo.

Muchos programas dejan su número en un archivo, y otro pregunta con `kill(pid, 0)` si sigue vivo. Pero el sistema le da el
número de un proceso que terminó a otro. Entonces un servicio no arranca «porque ya está corriendo», o se termina a un
programa ajeno. En un contenedor pasa a cada rato, porque el número casi siempre es 1.

**Si solo quieres que un programa no corra dos veces, usa
[`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) de la biblioteca estándar.** El sistema
lo suelta cuando el programa termina, de la forma que sea, y no hay ningún número que revisar.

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

(«Una línea de texto, que empieza con el número», «otro día, o en otro programa», «es el mismo», «terminó, aunque otro tenga
ahora su número», y «no se sabe: ver abajo»)

- `Process::of(id)` es para un hijo. Llámalo antes de esperarlo, mientras el número sigue siendo de ese hijo.
- `terminate` manda `SIGTERM` y `kill` manda `SIGKILL`, solo si es el mismo proceso. En Windows los dos lo terminan de
  inmediato.
- Un archivo que solo trae un número, como los de otros programas, da el error `ParseError::OnlyNumber`.

Esto imprime [service.rs](../examples/service.rs):

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## Cuando no se sabe

| `status` | | Qué hacer |
|---|---|---|
| `Running` | Es ese proceso | |
| `Gone` | Terminó. Si nadie lo ha esperado, también está aquí | |
| `OtherBoot` | Se guardó antes de que la computadora se reiniciara, o en otra computadora | Si ninguna otra computadora usa el archivo, terminó |
| `OtherContainer` | Se guardó en otro contenedor, o fuera de este | Si ningún otro contenedor usa el archivo, terminó |
| `Hidden` | El número está en uso, y este usuario no puede ver de quién es | Preguntarle a una persona, o probar con otro usuario |

Nunca dice `Running` ni `Gone` si no está seguro. `OtherBoot` y `OtherContainer` solo se saben en Linux.

## Cómo lo sabe

| | Qué guarda | Cómo lo termina |
|---|---|---|
| Linux | El arranque de la computadora, el contenedor, cuándo empezó el proceso, y el inodo de su `pidfd` | Por el `pidfd`: no puede ser otro |
| Windows | Cuándo empezó, en unidades de 100 ns | Por un «handle» abierto: no puede ser otro |
| macOS | Cuándo empezó, al segundo | Por el número, justo después de revisar |

El inodo de un `pidfd` no se repite hasta que la computadora se reinicia, y existe
[desde Linux 6.9](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html). Antes, o en 32 bits, solo se usa el
inicio, que va en pasos de 10 ms. Sin `pidfd`, antes de Linux 5.3 o en un contenedor que no lo permite, el proceso se
termina por su número, como en macOS.

En macOS corre `/bin/ps`, porque la función que dice esto necesita `unsafe`.

## Qué no hace

- No es un candado: dos programas que arrancan a la vez pueden ver `Gone` los dos.
- No espera a que el proceso termine, ni revisa a sus hijos.
- No sirve para seguridad. Quien pueda escribir el archivo puede poner el proceso que quiera.
- En otros sistemas, cada función da el error `Unsupported`.

## Cómo se comprobó

En Linux 6.12:

- Con un número que se vuelve a usar de verdad, 300 veces seguidas, en un contenedor propio: nunca dijo que el segundo
  proceso era el primero, y nunca lo terminó. En 278, hasta la hora de inicio de los dos era la misma, así que
  solo los distinguió el inodo.
- Las señas de 366 procesos, de todos los usuarios de una computadora, contra `psutil` 7.2 y el `pidfd` de Python:
  iguales en cada caso.
- Preguntar el estado tarda 18 µs.

**En Windows y macOS**, sus pruebas corren en la CI del repositorio, y la versión 1.0.0 se publicó después de que pasaron en
los dos. Lo de arriba solo se hizo en Linux. Además, al `ps` de macOS 27.2.1 se le preguntó por un proceso vivo, por uno que
terminó, por uno que terminó y nadie esperó, y por un número demasiado grande: contesta lo que espera el código.

## Versión mínima de Rust

Rust 1.88. En Linux y macOS usa [rustix](https://crates.io/crates/rustix), y en Windows
[winsafe](https://crates.io/crates/winsafe).

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero lee
[CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/sameproc/discussions) para las preguntas.

## Licencia

[sameproc](https://github.com/fernandodilland/sameproc) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

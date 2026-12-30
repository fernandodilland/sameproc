# sameproc

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

Speichert, welcher Prozess es war, und nicht nur seine Nummer, um später zu wissen, ob genau dieser Prozess noch
läuft.

Viele Programme hinterlassen ihre Nummer in einer Datei, und ein anderes fragt mit `kill(pid, 0)`, ob der Prozess
noch läuft. Aber das System gibt die Nummer eines beendeten Prozesses an einen anderen weiter. Dann startet ein
Dienst nicht, „weil er schon läuft“, oder es wird ein fremdes Programm beendet. In einem Container passiert das
ständig, weil die Nummer fast immer 1 ist.

**Willst du nur, dass ein Programm nicht zweimal läuft, nimm
[`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) aus der
Standardbibliothek.** Das System gibt die Sperre frei, wenn das Programm endet, egal wie, und es gibt keine Nummer
zu prüfen.

## Verwendung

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

(„Eine Textzeile, die mit der Nummer beginnt“, „an einem anderen Tag oder in einem anderen Programm“, „es ist
derselbe“, „er ist beendet, auch wenn jetzt ein anderer seine Nummer hat“ und „es ist nicht bekannt: siehe unten“)

- `Process::of(id)` ist für einen Kindprozess. Rufe es auf, bevor du auf ihn wartest, solange die Nummer noch
  diesem Kindprozess gehört.
- `terminate` sendet `SIGTERM` und `kill` sendet `SIGKILL`, nur wenn es derselbe Prozess ist. Unter Windows
  beenden ihn beide sofort.
- Eine Datei, die nur eine Nummer enthält, wie die anderer Programme, ergibt den Fehler `ParseError::OnlyNumber`.

Das gibt [service.rs](../examples/service.rs) aus:

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## Wenn es nicht bekannt ist

| `status` | | Was zu tun ist |
|---|---|---|
| `Running` | Es ist dieser Prozess | |
| `Gone` | Er ist beendet. Das gilt auch, wenn noch niemand auf ihn gewartet hat | |
| `OtherBoot` | Er wurde gespeichert, bevor der Computer neu startete, oder auf einem anderen Computer | Benutzt kein anderer Computer die Datei, ist er beendet |
| `OtherContainer` | Er wurde in einem anderen Container gespeichert oder außerhalb von diesem | Benutzt kein anderer Container die Datei, ist er beendet |
| `Hidden` | Die Nummer ist vergeben, und dieser Benutzer kann nicht sehen, an welchen Prozess | Jemanden fragen oder es mit einem anderen Benutzer versuchen |

Es sagt nie `Running` oder `Gone`, wenn es nicht sicher ist. `OtherBoot` und `OtherContainer` lassen sich nur
unter Linux feststellen.

## Woher es das weiß

| | Was gespeichert wird | Wie es ihn beendet |
|---|---|---|
| Linux | Der Start des Computers, der Container, wann der Prozess gestartet ist, und der Inode seines `pidfd` | Über den `pidfd`: Es kann kein anderer sein |
| Windows | Wann er gestartet ist, in Einheiten von 100 ns | Über ein offenes Handle: Es kann kein anderer sein |
| macOS | Wann er gestartet ist, auf die Sekunde genau | Über die Nummer, direkt nach der Prüfung |

Der Inode eines `pidfd` wird erst nach einem Neustart des Computers wiederverwendet, und es gibt ihn
[seit Linux 6.9](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html). Davor oder auf 32 Bit wird
nur der Start benutzt, der in Schritten von 10 ms angegeben ist. Ohne `pidfd`, also vor Linux 5.3 oder in einem
Container, der ihn nicht zulässt, wird der Prozess wie unter macOS über die Nummer beendet.

Unter macOS führt es `/bin/ps` aus, weil die Funktion, die das sagt, `unsafe` braucht.

## Was es nicht macht

- Es ist keine Sperre: Zwei Programme, die gleichzeitig starten, können beide `Gone` sehen.
- Es wartet nicht auf den Prozess und schaut auch nicht nach seinen Kindprozessen.
- Es ist nicht für die Sicherheit gedacht. Wer die Datei schreiben kann, kann jeden beliebigen Prozess eintragen.
- Auf anderen Systemen ergibt alles den Fehler `Unsupported`.

## Wie es geprüft wurde

Unter Linux 6.12:

- Mit einer Nummer, die wirklich wiederverwendet wird, 300-mal hintereinander, in einem eigenen Container: Es
  sagte nie, der zweite Prozess sei der erste, und beendete ihn nie. In 278 davon war sogar die Startzeit der
  beiden gleich, sodass nur der Inode sie unterschied.
- Die Kennzeichen von 366 Prozessen, von allen Benutzern eines Computers, gegen `psutil` 7.2 und den `pidfd` von
  Python: alle gleich.
- Den Status abzufragen dauert 18 µs.

**Unter Windows und macOS** laufen die Tests in der CI des Repositorys, und Version 1.0.0 wurde veröffentlicht,
nachdem sie auf beiden bestanden hatten. Was oben steht, wurde nur unter Linux gemacht. Das `ps` von macOS 27.2.1
wurde außerdem nach einem laufenden Prozess gefragt, nach einem beendeten, nach einem beendeten, auf den niemand
gewartet hat, und nach einer zu großen Nummer: Es antwortet, was der Code erwartet.

## Minimal unterstützte Rust-Version

Rust 1.88. Unter Linux und macOS benutzt es [rustix](https://crates.io/crates/rustix) und unter Windows
[winsafe](https://crates.io/crates/winsafe).

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst [CONTRIBUTING.md](../CONTRIBUTING.md) und
nutze die [Discussions](https://github.com/fernandodilland/sameproc/discussions) für Fragen.

## Lizenz

[sameproc](https://github.com/fernandodilland/sameproc) wird unter der [MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

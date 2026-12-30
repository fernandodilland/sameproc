# sameproc

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

Enregistre de quel processus il s'agissait, et pas seulement son numéro, pour savoir plus tard si ce même processus
tourne toujours.

Beaucoup de programmes laissent leur numéro dans un fichier, et un autre demande avec `kill(pid, 0)` s'ils tournent
toujours. Mais le système donne à un autre le numéro d'un processus terminé. Alors un service ne démarre pas « parce
qu'il tourne déjà », ou c'est un autre programme qui est arrêté. Dans un conteneur, cela arrive sans cesse, car le
numéro est presque toujours 1.

**Si vous voulez seulement qu'un programme ne tourne pas deux fois, utilisez
[`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) de la bibliothèque standard.**
Le système libère le verrou quand le programme se termine, de quelque façon que ce soit, et il n'y a aucun numéro à
vérifier.

## Utilisation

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

(« Une ligne de texte, qui commence par le numéro », « un autre jour, ou dans un autre programme », « c'est le
même », « il est terminé, même si un autre a maintenant son numéro », et « on ne sait pas : voir plus bas »)

- `Process::of(id)` sert pour un processus enfant. Appelez-le avant d'attendre l'enfant, tant que le numéro est
  encore le sien.
- `terminate` envoie `SIGTERM` et `kill` envoie `SIGKILL`, seulement si c'est le même processus. Sous Windows, les
  deux l'arrêtent immédiatement.
- Un fichier qui ne contient qu'un numéro, comme ceux d'autres programmes, donne l'erreur `ParseError::OnlyNumber`.

Voici ce qu'affiche [service.rs](../examples/service.rs) :

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## Quand on ne sait pas

| `status` | | Que faire |
|---|---|---|
| `Running` | C'est bien ce processus | |
| `Gone` | Il est terminé. Si personne ne l'a encore attendu, il est aussi ici | |
| `OtherBoot` | Il a été enregistré avant le redémarrage de l'ordinateur, ou sur un autre ordinateur | Si aucun autre ordinateur n'utilise le fichier, il est terminé |
| `OtherContainer` | Il a été enregistré dans un autre conteneur, ou en dehors de celui-ci | Si aucun autre conteneur n'utilise le fichier, il est terminé |
| `Hidden` | Le numéro est utilisé, et cet utilisateur ne peut pas voir par quel processus | Demander à une personne, ou essayer avec un autre utilisateur |

Il ne dit jamais `Running` ni `Gone` sans en être sûr. `OtherBoot` et `OtherContainer` ne sont connus que sous Linux.

## Comment il le sait

| | Ce qui est enregistré | Comment il l'arrête |
|---|---|---|
| Linux | Le démarrage de l'ordinateur, le conteneur, l'heure de démarrage du processus et l'inode de son `pidfd` | Par le `pidfd` : ce ne peut pas être un autre |
| Windows | Son heure de démarrage, en unités de 100 ns | Par un handle ouvert : ce ne peut pas être un autre |
| macOS | Son heure de démarrage, à la seconde près | Par le numéro, juste après la vérification |

L'inode d'un `pidfd` n'est pas réutilisé avant le redémarrage de l'ordinateur, et il existe [depuis Linux
6.9](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html). Avant, ou en 32 bits, seule l'heure de
démarrage est utilisée, par pas de 10 ms. Sans `pidfd`, avant Linux 5.3 ou dans un conteneur qui ne le permet pas, le
processus est arrêté par son numéro, comme sous macOS.

Sous macOS, il exécute `/bin/ps`, car la fonction qui donne cette information a besoin de `unsafe`.

## Ce qu'il ne fait pas

- Ce n'est pas un verrou : deux programmes qui démarrent en même temps peuvent tous les deux voir `Gone`.
- Il n'attend pas la fin du processus, et ne regarde pas ses enfants.
- Il n'est pas fait pour la sécurité. Quiconque peut écrire dans le fichier peut y mettre n'importe quel processus.
- Sur les autres systèmes, tout donne l'erreur `Unsupported`.

## Comment il a été vérifié

Sous Linux 6.12 :

- Avec un numéro réellement réutilisé, 300 fois de suite, dans un conteneur à part : il n'a jamais dit que le second
  processus était le premier, et ne l'a jamais arrêté. Dans 278 cas, même l'heure de démarrage des deux était
  identique : seul l'inode les distinguait.
- Les marques de 366 processus, de tous les utilisateurs d'un ordinateur, par rapport à `psutil` 7.2 et au `pidfd` de
  Python : toutes identiques.
- Demander l'état prend 18 µs.

**Sous Windows et macOS**, ses tests tournent dans la CI du dépôt, et la version 1.0.0 a été publiée une fois qu'ils
ont réussi sur les deux. Ce qui précède n'a été fait que sous Linux. Le `ps` de macOS 27.2.1 a aussi été interrogé
sur un processus en cours, sur un processus terminé, sur un autre terminé que personne n'avait attendu, et sur un
numéro trop grand : il répond ce que le code attend.

## Version minimale de Rust prise en charge

Rust 1.88. Sous Linux et macOS, il utilise [rustix](https://crates.io/crates/rustix), et sous Windows
[winsafe](https://crates.io/crates/winsafe).

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus. Lisez d'abord
[CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/sameproc/discussions) pour vos questions.

## Licence

[sameproc](https://github.com/fernandodilland/sameproc) est distribué sous la [licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

# sameproc

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

Saves which process it was, and not only its number, to know later if that same process is still running.

Many programs leave their number in a file, and another one asks with `kill(pid, 0)` if it is still running. But the system
gives the number of a process that ended to another one. Then a service does not start "because it is already running", or
the program that is ended is another one. In a container it happens all the time, because the number is almost always 1.

**If you only want that a program does not run twice, use
[`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) of the standard library.** The system
releases it when the program ends, in any way, and there is no number to look at.

## Usage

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

- `Process::of(id)` is for a child. Call it before waiting for it, while the number is still of that child.
- `terminate` sends `SIGTERM` and `kill` sends `SIGKILL`, only if it is the same process. On Windows both end it at once.
- A file that only has a number, as the ones of other programs, gives the error `ParseError::OnlyNumber`.

This is what [service.rs](examples/service.rs) prints:

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## When it is not known

| `status` | | What to do |
|---|---|---|
| `Running` | It is that process | |
| `Gone` | It ended. If nobody waited for it yet, it also is here | |
| `OtherBoot` | It was saved before the computer restarted, or in another computer | If no other computer uses the file, it ended |
| `OtherContainer` | It was saved in another container, or outside of this one | If no other container uses the file, it ended |
| `Hidden` | The number is in use, and this user cannot see by which process | Ask a person, or try as another user |

It never says `Running` or `Gone` if it is not sure. `OtherBoot` and `OtherContainer` are only known on Linux.

## How it knows

| | What is saved | How it ends it |
|---|---|---|
| Linux | The start of the computer, the container, when the process started, and the inode of its `pidfd` | By the `pidfd`: it cannot be another one |
| Windows | When it started, in units of 100 ns | By an open handle: it cannot be another one |
| macOS | When it started, to the second | By the number, just after looking |

The inode of a `pidfd` is not used again until the computer restarts, and it is there
[since Linux 6.9](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html). Before, or on 32 bits, only the start
is used, which is in steps of 10 ms. Without a `pidfd`, before Linux 5.3 or in a container that does not permit it, the
process is ended by the number, as on macOS.

On macOS it runs `/bin/ps`, because the function that says this needs `unsafe`.

## What it does not do

- It is not a lock: two programs that start at the same time can both see `Gone`.
- It does not wait for the process, nor does it look at its children.
- It is not for security. Who can write the file can write any process in it.
- On other systems, everything gives the error `Unsupported`.

## How it was checked

On Linux 6.12:

- With a number that is used again for real, 300 times in a row, in a container of its own: it never said that the
  second process was the first one, and it never ended it. In 278 of them, even the time when the two started was the same, so
  only the inode told them apart.
- The marks of 366 processes, of all the users of one computer, against `psutil` 7.2 and the `pidfd` of Python: all the
  same.
- Asking for the status takes 18 µs.

**On Windows and macOS**, its tests run in the CI of the repository, and version 1.0.0 was published after they passed on
both. What is above was only done on Linux. The `ps` of macOS 27.2.1 was also asked for a process that is running, one that
ended, one that ended and that nobody waited for, and a number that is too large: it answers what the code expects.

## Minimum supported Rust version

Rust 1.88. On Linux and macOS it uses [rustix](https://crates.io/crates/rustix), and on Windows
[winsafe](https://crates.io/crates/winsafe).

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/sameproc/discussions) for questions.

## License

[sameproc](https://github.com/fernandodilland/sameproc) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

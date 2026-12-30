# sameproc

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

保存的是当时究竟是哪个进程，而不只是它的编号，这样以后就能知道那个进程是否还在运行。

许多程序会把自己的编号留在文件里，另一个程序再用 `kill(pid, 0)` 去问它是否还在运行。但是，进程结束后，系统会把它的编号分给别的进程。于是，某个服务“因为已经在运行”而不启动，或者被结束的是另一个程序。在容器中，这种情况时时发生，因为编号几乎总是 1。

**如果你只是不想让一个程序同时运行两次，请使用标准库中的 [`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock)。** 无论程序以什么方式结束，系统都会释放这个锁，而且不需要检查任何编号。

## 用法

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

（“一行文本，以编号开头”，“改天，或者在另一个程序中”，“是同一个进程”，“它已经结束，即使现在有别的进程用了它的编号”，以及“无法确定：见下文”）

- `Process::of(id)` 用于子进程。请在等待它结束之前调用，这时编号还属于那个子进程。
- `terminate` 发送 `SIGTERM`，`kill` 发送 `SIGKILL`，但只有确实是同一个进程时才会发送。在 Windows 上，两者都会立即结束进程。
- 如果文件中只有一个编号，例如其他程序写的文件，就会得到错误 `ParseError::OnlyNumber`。

下面是 [service.rs](../examples/service.rs) 输出的内容：

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## 无法确定的时候

| `status` | | 该怎么做 |
|---|---|---|
| `Running` | 就是那个进程 | |
| `Gone` | 它已经结束。即使还没有谁等待过它，也属于这种情况 | |
| `OtherBoot` | 是在电脑重启之前保存的，或者是在另一台电脑上保存的 | 如果没有别的电脑使用这个文件，它就已经结束了 |
| `OtherContainer` | 是在另一个容器中保存的，或者是在当前容器之外保存的 | 如果没有别的容器使用这个文件，它就已经结束了 |
| `Hidden` | 这个编号正在使用，但当前用户看不到是哪个进程在用 | 去问人，或者换一个用户再试 |

如果不能确定，它绝不会说 `Running` 或 `Gone`。只有在 Linux 上才能得知 `OtherBoot` 和 `OtherContainer`。

## 它是怎么知道的

| | 保存什么 | 怎样结束进程 |
|---|---|---|
| Linux | 电脑的启动、容器、进程启动的时间，以及它的 `pidfd` 的 inode | 通过 `pidfd`：不可能是别的进程 |
| Windows | 进程启动的时间，以 100 ns 为单位 | 通过已打开的句柄：不可能是别的进程 |
| macOS | 进程启动的时间，精确到秒 | 通过编号，在刚刚检查之后 |

在电脑重启之前，`pidfd` 的 inode 不会被重新使用，它[从 Linux 6.9 开始](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html)才有。在更早的版本或 32 位系统上，只使用启动时间，它以 10 ms 为一步。如果没有 `pidfd`，也就是在 Linux 5.3 之前，或者在不允许使用它的容器中，就和 macOS 上一样通过编号结束进程。

在 macOS 上，它会运行 `/bin/ps`，因为提供这项信息的函数需要 `unsafe`。

## 它不做什么

- 它不是锁：两个同时启动的程序可能都会看到 `Gone`。
- 它不会等待进程结束，也不会查看它的子进程。
- 它不能用于安全目的。能写入这个文件的人，就能在里面填上任何进程。
- 在其他系统上，所有功能都会返回错误 `Unsupported`。

## 它是如何检验的

在 Linux 6.12 上：

- 在单独的容器中，让一个编号真正被重新使用，连续 300 次：它从未把第二个进程说成第一个，也从未结束第二个。其中 278 次，两个进程连启动时间都相同，所以只有 inode 能区分它们。
- 把一台电脑上所有用户的 366 个进程的标记，与 `psutil` 7.2 和 Python 的 `pidfd` 做了比较：全部相同。
- 查询一次状态需要 18 µs。

**在 Windows 和 macOS 上**，它的测试在仓库的 CI 中运行，1.0.0 版是在两个系统上都通过之后才发布的。上面所说的检验只在 Linux 上做过。另外，还向 macOS 27.2.1 的 `ps` 查询了一个正在运行的进程、一个已经结束的进程、一个已经结束但没有谁等待过的进程，以及一个过大的编号：它的回答与代码预期的一致。

## 最低支持的 Rust 版本

Rust 1.88。在 Linux 和 macOS 上，它使用 [rustix](https://crates.io/crates/rustix)；在 Windows 上，它使用 [winsafe](https://crates.io/crates/winsafe)。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/sameproc/discussions) 提问。

## 许可证

[sameproc](https://github.com/fernandodilland/sameproc) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。

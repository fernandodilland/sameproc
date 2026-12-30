# sameproc

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![crates.io downloads](https://img.shields.io/crates/d/sameproc?style=social&logo=rust)](https://crates.io/crates/sameproc)
[![docs.rs](https://img.shields.io/docsrs/sameproc?style=social&logo=docsdotrs)](https://docs.rs/sameproc)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/sameproc/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/sameproc/actions/workflows/ci.yml)

番号だけでなく、どのプロセスだったかを保存し、その同じプロセスがまだ動いているかを後で調べられるようにします。

多くのプログラムは自分の番号をファイルに残し、別のプログラムが `kill(pid, 0)` で、まだ動いているかを確かめます。しかしシステムは、終了したプロセスの番号を別のプロセスに割り当てます。すると、サービスが「すでに動いているから」と起動しなかったり、無関係なプログラムが終了させられたりします。コンテナの中では、番号がほとんどいつも 1 なので、これが絶えず起こります。

**プログラムが二重に動かないようにしたいだけなら、標準ライブラリの [`File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock) を使ってください。** プログラムがどのように終了しても、システムがロックを解放します。調べる番号もありません。

## 使い方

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

（「一行のテキスト。先頭は番号」、「別の日、または別のプログラムで」、「同じプロセス」、「終了した。今その番号を別のプロセスが持っていても同じ」、「分からない。下を参照」という意味です）

- `Process::of(id)` は、子プロセスのためのものです。番号がまだその子プロセスのものであるうちに、つまり終了を待つ前に呼んでください。
- `terminate` は `SIGTERM` を、`kill` は `SIGKILL` を送ります。どちらも、同じプロセスの場合だけです。Windows では、どちらもすぐに終了させます。
- ほかのプログラムのファイルのように、番号しかないファイルでは、エラー `ParseError::OnlyNumber` になります。

[service.rs](../examples/service.rs) の出力は次のとおりです。

```text
the file is not there:            start
the server started:               do not start: it is running
the server ended:                 start: that one ended
its number is of another program: start: that one ended
a file that only has the number:  ask: it only has the number 1054126, and not which process it was
```

## 分からないとき

| `status` | | どうするか |
|---|---|---|
| `Running` | そのプロセスが動いている | |
| `Gone` | 終了した。終了後、まだ誰も待っていないものも含む | |
| `OtherBoot` | コンピューターが再起動する前、または別のコンピューターで保存された | ほかのコンピューターがこのファイルを使っていなければ、終了している |
| `OtherContainer` | 別のコンテナの中、またはこのコンテナの外で保存された | ほかのコンテナがこのファイルを使っていなければ、終了している |
| `Hidden` | 番号は使われているが、どのプロセスが使っているのか、このユーザーには見えない | 人に尋ねるか、別のユーザーで試す |

確信がなければ、`Running` や `Gone` とは決して答えません。`OtherBoot` と `OtherContainer` が分かるのは、Linux だけです。

## 見分け方

| | 保存するもの | 終了させる方法 |
|---|---|---|
| Linux | コンピューターの起動、コンテナ、プロセスの開始時刻、`pidfd` の inode | `pidfd` を使う。別のプロセスになることはない |
| Windows | 100 ns 単位の開始時刻 | 開いたハンドルを使う。別のプロセスになることはない |
| macOS | 秒単位の開始時刻 | 確認した直後に、番号を使う |

`pidfd` の inode は、コンピューターが再起動するまで再び使われることはなく、[Linux 6.9 以降](https://man7.org/linux/man-pages/man3/sd_pidfd_get_inode_id.3.html)で利用できます。それより前や 32 ビットでは、10 ms 刻みの開始時刻だけを使います。`pidfd` がない場合、つまり Linux 5.3 より前や、それを許可しないコンテナの中では、macOS と同じように、番号でプロセスを終了させます。

macOS では `/bin/ps` を実行します。これを調べる関数には `unsafe` が必要だからです。

## このクレートがしないこと

- ロックではありません。同時に起動した二つのプログラムが、どちらも `Gone` を受け取ることがあります。
- プロセスの終了を待たず、その子プロセスも調べません。
- セキュリティのためのものではありません。ファイルに書き込める人なら、どんなプロセスでも書けます。
- ほかのシステムでは、どの関数もエラー `Unsupported` を返します。

## テスト方法

Linux 6.12 では、次のことを確認しました。

- 専用のコンテナの中で、番号を実際に、続けて 300 回使い回しました。二つ目のプロセスを一つ目だと答えたことも、終了させたことも、一度もありませんでした。そのうち 278 回は、二つの開始時刻まで同じだったので、見分けられたのは inode だけでした。
- 一台のコンピューターの全ユーザーの 366 個のプロセスについて、見分けるための情報を、`psutil` 7.2 と Python の `pidfd` で得たものと比べました。すべて同じでした。
- 状態を調べるのにかかる時間は 18 µs です。

**Windows と macOS** のテストは、リポジトリの CI で実行されます。バージョン 1.0.0 は、両方で合格した後に公開されました。上に書いたことは、Linux だけで行いました。このほか、macOS 27.2.1 の `ps` に、動いているプロセス、終了したプロセス、終了したのに誰も待っていないプロセス、大きすぎる番号について尋ねました。コードが期待するとおりの答えが返ります。

## サポートする最小の Rust バージョン

Rust 1.88 です。Linux と macOS では [rustix](https://crates.io/crates/rustix) を、Windows では [winsafe](https://crates.io/crates/winsafe) を使います。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/sameproc/discussions) をご利用ください。

## ライセンス

[sameproc](https://github.com/fernandodilland/sameproc) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).

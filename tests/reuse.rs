//! The system gives the same number to another process, for real. Only on Linux, in a container of its own.

#![cfg(target_os = "linux")]

use sameproc::{Process, Status};
use std::{
    fs,
    process::{Child, Command},
};

const NEXT: &str = "/proc/sys/kernel/ns_last_pid";
const TIMES: usize = 300;

fn child() -> Child {
    Command::new("sleep").arg("60").spawn().unwrap()
}

/// This program runs again inside of the container, where it can choose the next number.
#[test]
fn never_the_second() {
    let program = std::env::current_exe().unwrap();
    let output = Command::new("unshare")
        .args([
            "--user",
            "--map-root-user",
            "--pid",
            "--fork",
            "--mount-proc",
        ])
        .arg(program)
        .args(["--exact", "inside", "--ignored", "--nocapture"])
        .env("OUTSIDE", Process::current().unwrap().to_string())
        .output();
    let output = match output {
        Ok(output) if !String::from_utf8_lossy(&output.stderr).contains("unshare:") => output,
        // A system that does not permit it cannot run this test, and says so.
        other => {
            assert!(std::env::var_os("REUSE").is_none(), "{other:?}");
            println!("skipped: {other:?}");
            return;
        }
    };
    let text = String::from_utf8_lossy(&output.stdout);
    println!("{text}");
    assert!(
        output.status.success() && text.contains("reused 300"),
        "{output:?}"
    );
}

#[test]
#[ignore = "it is for the other test"]
fn inside() {
    let outside: Process = std::env::var("OUTSIDE").unwrap().parse().unwrap();
    assert_eq!(outside.status().unwrap(), Status::OtherContainer);
    assert_eq!(outside.kill().unwrap(), Status::OtherContainer);

    let mut same_start = 0;
    for _ in 0..TIMES {
        let mut first = child();
        let saved = Process::of(first.id()).unwrap();
        first.kill().unwrap();
        first.wait().unwrap();
        assert_eq!(saved.status().unwrap(), Status::Gone);

        fs::write(NEXT, (first.id() - 1).to_string()).unwrap();
        let mut second = child();
        assert_eq!(second.id(), saved.id());
        let now = Process::of(second.id()).unwrap();
        assert_ne!(now, saved);
        assert_eq!(saved.status().unwrap(), Status::Gone);
        assert_eq!(saved.terminate().unwrap(), Status::Gone);
        assert_eq!(saved.kill().unwrap(), Status::Gone);
        assert_eq!(now.status().unwrap(), Status::Running);
        assert!(second.try_wait().unwrap().is_none());

        let start = |process: &Process| process.to_string().split('/').nth(3).unwrap().to_owned();
        same_start += usize::from(start(&now) == start(&saved));
        second.kill().unwrap();
        second.wait().unwrap();
    }
    println!("reused {TIMES}, {same_start} of them with the same start");
}

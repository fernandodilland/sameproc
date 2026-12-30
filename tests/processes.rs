//! With real processes, on Linux, macOS and Windows.

use sameproc::{ParseError, Process, Status};
use std::{
    io::ErrorKind,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

/// A child that lasts a minute.
fn child() -> Child {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("ping");
        command.args(["-n", "60", "127.0.0.1"]);
        command
    } else {
        let mut command = Command::new("sleep");
        command.arg("60");
        command
    };
    command.stdout(Stdio::null()).spawn().unwrap()
}

fn wait_for(process: &Process, status: Status) {
    let start = Instant::now();
    while process.status().unwrap() != status {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "it is not {status:?}"
        );
        sleep(Duration::from_millis(10));
    }
}

#[test]
fn this_program() {
    let me = Process::current().unwrap();
    assert_eq!(me.id(), std::process::id());
    assert_eq!(me, Process::of(std::process::id()).unwrap());
    assert_eq!(me.status().unwrap(), Status::Running);
    let text = me.to_string();
    assert_eq!(text.lines().count(), 1);
    assert!(text.starts_with(&format!("{} ", me.id())));
    assert_eq!(format!("\n {text} \r\n").parse::<Process>().unwrap(), me);
}

#[test]
fn a_child_from_start_to_end() {
    let mut child = child();
    let saved = Process::of(child.id()).unwrap().to_string();
    let process: Process = saved.parse().unwrap();
    assert_eq!(process.status().unwrap(), Status::Running);
    assert_ne!(process, Process::current().unwrap());

    assert_eq!(process.terminate().unwrap(), Status::Running);
    // Nobody waited for it yet, and even so it is not running.
    wait_for(&process, Status::Gone);
    assert_eq!(process.terminate().unwrap(), Status::Gone);
    let how = child.wait().unwrap();
    assert!(!how.success());
    #[cfg(unix)]
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&how),
        Some(15)
    );
    assert_eq!(process.status().unwrap(), Status::Gone);
    assert_eq!(process.kill().unwrap(), Status::Gone);
}

#[test]
fn kill() {
    let mut child = child();
    let process = Process::of(child.id()).unwrap();
    assert_eq!(process.kill().unwrap(), Status::Running);
    let how = child.wait().unwrap();
    assert!(!how.success());
    #[cfg(unix)]
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&how), Some(9));
    assert_eq!(process.status().unwrap(), Status::Gone);
}

#[test]
fn nobody_has_the_number() {
    for id in [0, u32::MAX, 0x7FFF_FFFC] {
        assert_eq!(
            Process::of(id).unwrap_err().kind(),
            ErrorKind::NotFound,
            "{id}"
        );
    }
    let mut child = child();
    let id = child.id();
    child.kill().unwrap();
    child.wait().unwrap();
    drop(child);
    match Process::of(id) {
        // While another program has it open, Windows does not forget it.
        Ok(process) if cfg!(windows) => assert_eq!(process.status().unwrap(), Status::Gone),
        result => assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound),
    }
}

/// The number of a thread is not of a process.
#[cfg(target_os = "linux")]
#[test]
fn a_thread() {
    let (send, receive) = std::sync::mpsc::channel::<()>();
    let thread = std::thread::spawn(move || receive.recv());
    let me = std::process::id();
    for task in std::fs::read_dir("/proc/self/task").unwrap() {
        let id = task.unwrap().file_name().to_str().unwrap().parse().unwrap();
        if id != me {
            assert_eq!(Process::of(id).unwrap_err().kind(), ErrorKind::NotFound);
        }
    }
    drop(send);
    thread.join().unwrap().unwrap_err();
}

/// Any change in what was saved is another process, and nothing is sent to the one that has the number.
#[test]
fn another_with_the_same_number() {
    let mut child = child();
    let text = Process::of(child.id()).unwrap().to_string();
    let mut changed = 0;
    for (at, old) in text.char_indices().skip(text.find('/').unwrap() + 1) {
        let new = match old {
            '9' => '8',
            '0'..='8' => char::from(old as u8 + 1),
            'a'..='f' => '0',
            _ => continue,
        };
        let mut other = text.clone();
        other.replace_range(at..=at, &new.to_string());
        let Ok(other) = other.parse::<Process>() else {
            continue;
        };
        let status = other.kill().unwrap();
        // On Linux the process has two marks, and if the system gives the inode, the start is not looked at.
        let unused = if text.ends_with("/0") { 4 } else { 3 };
        let is_unused = cfg!(target_os = "linux") && text[..at].matches('/').count() == unused;
        if is_unused && status == Status::Running {
            child.wait().unwrap();
            child = self::child();
            continue;
        }
        assert!(
            matches!(
                status,
                Status::Gone | Status::OtherBoot | Status::OtherContainer
            ),
            "{other}"
        );
        changed += 1;
    }
    assert!(changed > 5);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn not_a_process() {
    for text in ["4312", " 4312\n", "1"] {
        let number = text.trim().parse().unwrap();
        assert_eq!(text.parse::<Process>(), Err(ParseError::OnlyNumber(number)));
    }
    for text in [
        "",
        " ",
        "a",
        "-1",
        "+1",
        "0",
        "4294967296",
        "1 a",
        "1 linux",
        "1 linux/",
        "1 windows/",
        "1 windows/x",
        "1 windows/+5",
        "1 windows/5 6",
        "1 windows/5/6",
        "1 linux/a-1/2/3",
        "1 linux//2/3/4",
        "1 linux/a g/2/3/4",
        "1 linux/z/2/3/4",
        "1 linux/a/2/3/4/5",
        "1 linux/a/2/3/18446744073709551616",
        "1 macos/",
        "1 macos/\u{e9}",
        "0 windows/5",
        "1 other/5",
    ] {
        assert_eq!(text.parse::<Process>(), Err(ParseError::Invalid), "{text}");
    }
    for text in [
        "1 windows/5",
        "1 linux/a-1/2/3/4",
        "1 macos/Wed_Dec_30_09:05:07_2026",
    ] {
        assert_eq!(text.parse::<Process>().unwrap().to_string(), text);
    }
}

/// What another system saved is not of a process of this one.
#[test]
fn from_another_system() {
    let id = std::process::id();
    for mark in [
        "linux/a-1/2/3/4",
        "macos/Wed_Dec_30_09:05:07_2026",
        "windows/5",
    ] {
        let process: Process = format!("{id} {mark}").parse().unwrap();
        let status = process.kill().unwrap();
        assert!(
            matches!(status, Status::OtherBoot | Status::Gone),
            "{status:?}"
        );
    }
}

proptest::proptest! {
    #[test]
    fn any_text(text in "\\PC{0,40}", id in 1_u32.., fields in proptest::collection::vec("[0-9a-f-]{0,22}", 0..6)) {
        let _ = text.parse::<Process>();
        for system in ["linux", "macos", "windows"] {
            let text = format!("{id} {system}/{}", fields.join("/"));
            if let Ok(process) = text.parse::<Process>() {
                proptest::prop_assert_eq!(process.to_string().parse::<Process>().unwrap(), process);
            }
        }
    }
}

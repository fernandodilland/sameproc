//! macOS, with its `ps`, because the function of the system that says this needs `unsafe`.
//!
//! It says when a process started to the second, so another one that gets the same number in that second is not seen.

use crate::{End, Status, mark::Mark};
use rustix::{
    io::Errno,
    process::{Pid, Signal, kill_process},
};
use std::{
    io,
    process::{Command, Stdio},
};

/// For a larger one, `ps` gives an error. The tests of this module are also for Linux, where they are larger.
const LARGEST: u32 = if cfg!(target_os = "macos") {
    99_999
} else {
    1 << 30
};

pub fn mark(id: u32) -> io::Result<Mark> {
    let found = ask(id)?.ok_or(io::ErrorKind::NotFound)?;
    Ok(Mark::MacOs { start: found.start })
}

pub fn status(id: u32, mark: &Mark, end: Option<End>) -> io::Result<Status> {
    let Mark::MacOs { start } = mark else {
        return Ok(Status::OtherBoot);
    };
    let is_same = ask(id)?.is_some_and(|found| !found.has_ended && found.start == *start);
    let pid = i32::try_from(id).ok().and_then(Pid::from_raw);
    let (true, Some(pid)) = (is_same, pid) else {
        return Ok(Status::Gone);
    };
    let signal = match end {
        None => return Ok(Status::Running),
        Some(End::Ask) => Signal::TERM,
        Some(End::Now) => Signal::KILL,
    };
    match kill_process(pid, signal) {
        Ok(()) => Ok(Status::Running),
        Err(Errno::SRCH) => Ok(Status::Gone),
        Err(error) => Err(error.into()),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Found {
    has_ended: bool,
    start: String,
}

fn ask(id: u32) -> io::Result<Option<Found>> {
    if id == 0 || id > LARGEST {
        return Ok(None);
    }
    let output = Command::new("/bin/ps")
        .args(["-o", "stat=", "-o", "lstart=", "-p", &id.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC0")
        .stdin(Stdio::null())
        .output()?;
    let found = read(&String::from_utf8_lossy(&output.stdout));
    if found.is_none() && !output.stderr.is_empty() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!("ps: {}", error.trim())));
    }
    Ok(found)
}

/// Such as `Ss   Wed Dec 30 09:05:07 2026`.
fn read(text: &str) -> Option<Found> {
    let mut words = text.split_whitespace();
    let state = words.next()?;
    let start = words.collect::<Vec<_>>().join("_");
    (!start.is_empty()).then(|| Found {
        has_ended: state.starts_with('Z'),
        start,
    })
}

/// The `ps` of Linux has the same options.
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn with_ps() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let id = child.id();
        let saved = mark(id).unwrap();
        assert!(matches!(&saved, Mark::MacOs { start } if start.split('_').count() == 5));
        assert_eq!(Mark::read(&saved.to_string()).unwrap(), saved);
        let other = Mark::MacOs {
            start: String::from("Wed_Dec_30_09:05:07_2020"),
        };
        assert_eq!(status(id, &saved, None).unwrap(), Status::Running);
        assert_eq!(status(id, &other, Some(End::Now)).unwrap(), Status::Gone);
        assert_eq!(
            status(id, &Mark::Windows { start: 1 }, None).unwrap(),
            Status::OtherBoot
        );
        assert!(child.try_wait().unwrap().is_none());
        assert_eq!(status(id, &saved, Some(End::Now)).unwrap(), Status::Running);
        while !ask(id).unwrap().unwrap().has_ended {
            std::thread::yield_now();
        }
        assert_eq!(status(id, &saved, None).unwrap(), Status::Gone);
        assert_eq!(child.wait().unwrap().signal(), Some(9));
        assert_eq!(status(id, &saved, None).unwrap(), Status::Gone);
        assert_eq!(mark(id).unwrap_err().kind(), io::ErrorKind::NotFound);

        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let saved = mark(child.id()).unwrap();
        let asked = status(child.id(), &saved, Some(End::Ask)).unwrap();
        assert_eq!(asked, Status::Running);
        assert_eq!(child.wait().unwrap().signal(), Some(15));
        assert_eq!(read("\n"), None);
        assert_eq!(read("S"), None);
    }
}

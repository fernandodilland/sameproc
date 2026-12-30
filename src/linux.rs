//! Linux.
//!
//! A `pidfd` is of one process, and not of a number, so all is asked to it: which process it is, if it ended, and to send
//! the signal. That way the number cannot change of owner in the middle.

use crate::{End, Status, mark, mark::Mark};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fd::OwnedFd,
    fs::{fstat, fstatfs},
    io::{Errno, retry_on_intr},
    process::{
        Pid, PidfdFlags, Signal, kill_process, pidfd_open, pidfd_send_signal, test_kill_process,
    },
};
use std::{fs, io};

/// `PID_FS_MAGIC`, which `statfs` gives for a `pidfd` since Linux 6.9. Before, all of them have the same inode.
const PID_FS: i128 = 0x5049_4446;

/// The number is of nobody, or it is of a thread, and then it is not of a process.
macro_rules! nobody {
    () => {
        Errno::SRCH | Errno::INVAL | Errno::NOENT
    };
}

pub fn mark(id: u32) -> io::Result<Mark> {
    let pid = pid(id).ok_or(io::ErrorKind::NotFound)?;
    let inode = match pidfd_open(pid, PidfdFlags::empty()) {
        Ok(process) => inode(&process).unwrap_or(0),
        Err(nobody!()) => return Err(io::ErrorKind::NotFound.into()),
        Err(_) => 0,
    };
    let start = stat(id)?.map_or(0, |stat| stat.start);
    if inode == 0 && start == 0 {
        return Err(match test_kill_process(pid) {
            Err(Errno::SRCH) => io::ErrorKind::NotFound,
            _ => io::ErrorKind::PermissionDenied,
        }
        .into());
    }
    Ok(Mark::Linux {
        boot: boot()?,
        space: space()?,
        start,
        inode,
    })
}

pub fn status(id: u32, mark: &Mark, end: Option<End>) -> io::Result<Status> {
    let Mark::Linux {
        boot: saved_boot,
        space: saved_space,
        start,
        inode: saved_inode,
    } = mark
    else {
        return Ok(Status::OtherBoot);
    };
    if *saved_boot != boot()? {
        return Ok(Status::OtherBoot);
    }
    if *saved_space != space()? {
        return Ok(Status::OtherContainer);
    }
    let Some(pid) = pid(id) else {
        return Ok(Status::Gone);
    };
    let process = match pidfd_open(pid, PidfdFlags::empty()) {
        Ok(process) => process,
        Err(nobody!()) => return Ok(Status::Gone),
        // An old kernel, or a container that does not permit it.
        Err(_) => return without_pidfd(pid, *start, end),
    };
    let is_same = match inode(&process) {
        Some(inode) if *saved_inode != 0 => inode == *saved_inode,
        _ => match stat(id)? {
            Some(stat) if *start != 0 => stat.start == *start,
            _ if has_ended(&process)? => false,
            _ => return Ok(Status::Hidden),
        },
    };
    // This is after reading `/proc`: if it has not ended, the number was of this process all the time.
    if !is_same || has_ended(&process)? {
        return Ok(Status::Gone);
    }
    sent(end.map(|end| pidfd_send_signal(&process, signal(end))))
}

/// By the number. Between looking and sending the signal, there is an instant when the process could change.
fn without_pidfd(pid: Pid, start: u64, end: Option<End>) -> io::Result<Status> {
    match stat(pid.as_raw_nonzero().get().unsigned_abs())? {
        Some(found) if start != 0 => {
            if found.has_ended || found.start != start {
                return Ok(Status::Gone);
            }
            sent(end.map(|end| kill_process(pid, signal(end))))
        }
        _ => Ok(match test_kill_process(pid) {
            Err(Errno::SRCH) => Status::Gone,
            _ => Status::Hidden,
        }),
    }
}

fn sent(result: Option<rustix::io::Result<()>>) -> io::Result<Status> {
    match result {
        None | Some(Ok(())) => Ok(Status::Running),
        Some(Err(Errno::SRCH)) => Ok(Status::Gone),
        Some(Err(error)) => Err(error.into()),
    }
}

const fn signal(end: End) -> Signal {
    match end {
        End::Ask => Signal::TERM,
        End::Now => Signal::KILL,
    }
}

fn pid(id: u32) -> Option<Pid> {
    Pid::from_raw(i32::try_from(id).ok()?)
}

/// It is not used again until the computer restarts. On 32 bits it is cut, and then it is.
fn inode(process: &OwnedFd) -> Option<u64> {
    let is_own = cfg!(target_pointer_width = "64")
        && fstatfs(process).is_ok_and(|system| i128::from(system.f_type) == PID_FS);
    is_own.then(|| fstat(process).ok().map(|stat| stat.st_ino))?
}

/// Also if nobody waited for it yet.
fn has_ended(process: &OwnedFd) -> io::Result<bool> {
    let mut fds = [PollFd::new(process, PollFlags::IN)];
    // Even without waiting, a signal that arrives in the middle gives `EINTR`.
    Ok(retry_on_intr(|| poll(&mut fds, Some(&Timespec::default())))? > 0)
}

fn boot() -> io::Result<String> {
    const PATH: &str = "/proc/sys/kernel/random/boot_id";
    // Not the same error, because "not found" is for a process.
    let boot =
        fs::read_to_string(PATH).map_err(|error| io::Error::other(format!("{PATH}: {error}")))?;
    Ok(boot.trim().to_owned())
}

/// The number in `pid:[4026531836]`, or 0 in a kernel without containers.
fn space() -> io::Result<u64> {
    match fs::read_link("/proc/self/ns/pid") {
        Ok(link) => {
            let link = link.to_string_lossy();
            let number = link.trim_start_matches("pid:[").trim_end_matches(']');
            mark::number(number).ok_or_else(|| io::ErrorKind::InvalidData.into())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Stat {
    has_ended: bool,
    start: u64,
}

/// `/proc/[pid]/stat`, or nothing if it is not there: there is no process, or this user cannot see it.
fn stat(id: u32) -> io::Result<Option<Stat>> {
    // In a container that has the `/proc` of outside, the numbers there are others.
    if fs::read_link("/proc/self").ok() != Some(std::process::id().to_string().into()) {
        return Ok(None);
    }
    match fs::read(format!("/proc/{id}/stat")) {
        Ok(text) => {
            let stat = read_stat(&String::from_utf8_lossy(&text));
            stat.map(Some)
                .ok_or_else(|| io::ErrorKind::InvalidData.into())
        }
        Err(error) => match Errno::from_io_error(&error) {
            // It is `ESRCH` if it ends while it is read.
            Some(Errno::NOENT | Errno::SRCH | Errno::ACCESS | Errno::PERM) => Ok(None),
            _ => Err(error),
        },
    }
}

fn read_stat(text: &str) -> Option<Stat> {
    // The second field is the name, which can have anything, also spaces and parentheses.
    let mut fields = text.get(text.rfind(')')? + 1..)?.split_ascii_whitespace();
    let state = fields.next()?;
    // That was field 3. The number of threads is 20, and the start is 22.
    let threads: u32 = mark::number(fields.nth(16)?)?;
    let start = mark::number(fields.nth(1)?)?;
    // The state is of the main thread, and the others can go on without it.
    Some(Stat {
        has_ended: matches!(state, "Z" | "X" | "x") && threads <= 1,
        start,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    fn child() -> (Child, Pid, u64) {
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let start = stat(child.id()).unwrap().unwrap().start;
        let pid = pid(child.id()).unwrap();
        (child, pid, start)
    }

    #[test]
    fn names_with_anything() {
        let rest = "S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 1 18 8834721 20";
        let expected = Some(Stat {
            has_ended: false,
            start: 8_834_721,
        });
        for name in ["sleep", "a) R 1 1", "a b", ")", "", "\n(("] {
            assert_eq!(read_stat(&format!("7 ({name}) {rest}")), expected);
        }
        // The main thread ended, and with two threads there is another one that did not.
        for (threads, has_ended) in [(0, true), (1, true), (2, false)] {
            let text = format!("7 (a) Z 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 {threads} 18 5");
            let expected = Stat {
                has_ended,
                start: 5,
            };
            assert_eq!(read_stat(&text), Some(expected));
        }
        for text in [
            "",
            "7",
            "7 (a)",
            "7 (a) S",
            "7 (a) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 -5",
        ] {
            assert_eq!(read_stat(text), None);
        }
    }

    /// What is used in an old kernel gives the same.
    #[test]
    fn by_the_number() {
        let (mut child, pid, start) = child();
        assert_eq!(without_pidfd(pid, start, None).unwrap(), Status::Running);
        assert_eq!(without_pidfd(pid, start + 1, None).unwrap(), Status::Gone);
        assert_eq!(
            without_pidfd(pid, start + 1, Some(End::Now)).unwrap(),
            Status::Gone
        );
        assert_eq!(without_pidfd(pid, 0, None).unwrap(), Status::Hidden);
        assert!(child.try_wait().unwrap().is_none());
        assert_eq!(
            without_pidfd(pid, start, Some(End::Ask)).unwrap(),
            Status::Running
        );
        while !stat(child.id()).unwrap().unwrap().has_ended {
            std::thread::yield_now();
        }
        // Nobody waited for it yet.
        assert_eq!(without_pidfd(pid, start, None).unwrap(), Status::Gone);
        child.wait().unwrap();
        assert_eq!(without_pidfd(pid, start, None).unwrap(), Status::Gone);
        assert_eq!(without_pidfd(pid, 0, None).unwrap(), Status::Gone);
    }

    /// Saved by a program that could not have the inode.
    #[test]
    fn without_inode() {
        let (mut child, pid, start) = child();
        let mark = |start, inode| Mark::Linux {
            boot: boot().unwrap(),
            space: space().unwrap(),
            start,
            inode,
        };
        let id = child.id();
        assert_eq!(status(id, &mark(start, 0), None).unwrap(), Status::Running);
        assert_eq!(status(id, &mark(start + 1, 0), None).unwrap(), Status::Gone);
        assert_eq!(status(id, &mark(0, 0), None).unwrap(), Status::Hidden);
        child.kill().unwrap();
        let process = pidfd_open(pid, PidfdFlags::empty()).unwrap();
        while !has_ended(&process).unwrap() {
            std::thread::yield_now();
        }
        assert_eq!(status(id, &mark(start, 0), None).unwrap(), Status::Gone);
        assert_eq!(status(id, &mark(0, 0), None).unwrap(), Status::Gone);
        child.wait().unwrap();
        assert_eq!(status(id, &mark(start, 0), None).unwrap(), Status::Gone);
    }
}

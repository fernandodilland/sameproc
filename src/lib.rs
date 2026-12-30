//! Saves which process it was, and not only its number, to know later if that same process is still running.
//!
//! The system gives the number of a process that ended to another one. So a number in a file is not enough: with
//! `kill(pid, 0)` any other program looks like the one that was saved, and `kill(pid, SIGTERM)` ends it.
//!
//! ```
//! use sameproc::{Process, Status};
//!
//! let text = Process::current()?.to_string(); // For the file. It starts with the number.
//!
//! // Another day, or in another program.
//! let saved: Process = text.parse()?;
//! assert_eq!(saved.status()?, Status::Running);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`Process::terminate`] and [`Process::kill`] end it, and do nothing if it is another one.
//!
//! If you only want that a program does not run twice, use [`File::try_lock`](std::fs::File::try_lock) of the standard
//! library, and not this. The system releases the lock when the program ends, in any way.
//!
//! # How it knows
//!
//! - **Linux:** the identifier of the start of the computer (`boot_id`), the container, the time when the process started,
//!   and the inode of its `pidfd`, which is not used again until the computer restarts. The inode is there since Linux 6.9.
//!   The signal is sent to the `pidfd` and not to the number, so it cannot go to another process. Without it, before Linux
//!   5.3 or in a container that does not permit it, all is as on macOS, but the time is in steps of 10 ms.
//! - **Windows:** the time when it started, in units of 100 nanoseconds. It is ended with a handle, and while it is open the
//!   number is not given to another one.
//! - **macOS:** the time when it started, to the second, from its `ps`. Between looking and sending the signal there is an
//!   instant when the process could change.

mod mark;
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(target_os = "linux", target_os = "macos", windows)),
    path = "other.rs"
)]
mod system;

#[cfg(all(test, target_os = "linux"))]
#[path = "macos.rs"]
mod macos;

use mark::Mark;
use std::{fmt, io, str::FromStr};

/// One process, and not only its number, which the system gives to another one later.
///
/// As text it is one line that starts with the number, to write it in a file and read it another day, or from another
/// program. Two are equal if they are the same process, seen from the same container.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Process {
    id: u32,
    mark: Mark,
}

/// What is known of a process that was saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// It is still running.
    Running,
    /// It ended, also if another one has its number now. A child that ended and that nobody waited for is also here.
    Gone,
    /// It was saved before the computer last started, so it ended, or it was saved in another computer.
    ///
    /// If no other computer uses the file, it is the same as [`Gone`](Self::Gone). Only Linux knows it. The others give
    /// `Gone`, except for what another system saved.
    OtherBoot,
    /// It was saved in another container, which has its own numbers, or outside of this one. From here it cannot be seen.
    ///
    /// If only this container uses the file, that was before it was created again, so it ended. Only on Linux.
    OtherContainer,
    /// The number is in use, but the system does not let this user see by which process.
    Hidden,
}

/// How to end a process.
#[derive(Clone, Copy, Debug)]
enum End {
    Ask,
    Now,
}

impl Process {
    /// This program.
    ///
    /// # Errors
    ///
    /// The same as [`of`](Self::of).
    pub fn current() -> io::Result<Self> {
        Self::of(std::process::id())
    }

    /// The process that has this number now.
    ///
    /// Call it when it is sure that the number is still of the process that you want, such as a child before waiting for
    /// it.
    ///
    /// # Errors
    ///
    /// [`NotFound`](io::ErrorKind::NotFound) if there is none, [`PermissionDenied`](io::ErrorKind::PermissionDenied) if the
    /// system hides it, [`Unsupported`](io::ErrorKind::Unsupported) if this is not Linux, macOS or Windows, and any other
    /// that the system gives.
    pub fn of(id: u32) -> io::Result<Self> {
        system::mark(id).map(|mark| Self { id, mark })
    }

    /// Its number.
    #[must_use]
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// If it is still running.
    ///
    /// # Errors
    ///
    /// If the system does not answer, for example on Linux without `/proc`. It never means that the process ended.
    pub fn status(&self) -> io::Result<Status> {
        system::status(self.id, &self.mark, None)
    }

    /// Asks it to end, only if it is still the same one: with `SIGTERM`, or at once on Windows, which has nothing similar.
    ///
    /// It gives the status that it had. If it is not [`Running`](Status::Running), nothing was sent. It does not wait until
    /// it ends.
    ///
    /// # Errors
    ///
    /// The same as [`status`](Self::status), and if this user cannot end it.
    pub fn terminate(&self) -> io::Result<Status> {
        system::status(self.id, &self.mark, Some(End::Ask))
    }

    /// Ends it at once, only if it is still the same one: with `SIGKILL`, or as `terminate` on Windows.
    ///
    /// # Errors
    ///
    /// The same as [`terminate`](Self::terminate).
    pub fn kill(&self) -> io::Result<Status> {
        system::status(self.id, &self.mark, Some(End::Now))
    }
}

impl fmt::Display for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.id, self.mark)
    }
}

/// Why a text is not a process.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// It only has a number, as the files of most programs. Nobody can know if it is still the same process.
    OnlyNumber(u32),
    /// It is something else, or it is not complete.
    Invalid,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnlyNumber(id) => write!(
                f,
                "it only has the number {id}, and not which process it was"
            ),
            Self::Invalid => f.write_str("it is not a saved process"),
        }
    }
}

impl std::error::Error for ParseError {}

impl FromStr for Process {
    type Err = ParseError;

    /// Reads what [`Display`](fmt::Display) wrote. Spaces and new lines around it are ignored.
    fn from_str(text: &str) -> Result<Self, ParseError> {
        let mut words = text.split_whitespace();
        let id = words.next().and_then(mark::number).filter(|&id| id > 0);
        let id = id.ok_or(ParseError::Invalid)?;
        let mark = words.next().ok_or(ParseError::OnlyNumber(id))?;
        match (Mark::read(mark), words.next()) {
            (Some(mark), None) => Ok(Self { id, mark }),
            _ => Err(ParseError::Invalid),
        }
    }
}

//! What makes a process different from another one with the same number.

use std::{fmt, str::FromStr};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Linux {
        /// The random identifier of this start of the computer.
        boot: String,
        /// The number of the set of process numbers. Each container has one.
        space: u64,
        /// When it started, in ticks since the computer did, or 0 if it is not known.
        start: u64,
        /// The inode of its `pidfd`, or 0 if there is not one of its own.
        inode: u64,
    },
    MacOs {
        /// When it started, as `ps` writes it, with `_` for the spaces.
        start: String,
    },
    Windows {
        /// When it started, in units of 100 nanoseconds since 1601.
        start: u64,
    },
}

impl Mark {
    pub fn read(text: &str) -> Option<Self> {
        let (system, text) = text.split_once('/')?;
        let is_of =
            |is_valid: fn(u8) -> bool, text: &str| !text.is_empty() && text.bytes().all(is_valid);
        let fields: Vec<&str> = text.split('/').collect();
        match (system, &fields[..]) {
            ("linux", [boot, space, start, inode]) => {
                is_of(|byte| byte.is_ascii_hexdigit() || byte == b'-', boot).then_some(())?;
                Some(Self::Linux {
                    boot: (*boot).to_owned(),
                    space: number(space)?,
                    start: number(start)?,
                    inode: number(inode)?,
                })
            }
            ("macos", [start]) => {
                is_of(|byte| byte.is_ascii_graphic(), start).then(|| Self::MacOs {
                    start: (*start).to_owned(),
                })
            }
            ("windows", [start]) => number(start).map(|start| Self::Windows { start }),
            _ => None,
        }
    }
}

/// Only digits, without the `+` that `parse` accepts.
pub fn number<T: FromStr>(text: &str) -> Option<T> {
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|_| is_number)
}

impl fmt::Display for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Linux {
                boot,
                space,
                start,
                inode,
            } => write!(f, "linux/{boot}/{space}/{start}/{inode}"),
            Self::MacOs { start } => write!(f, "macos/{start}"),
            Self::Windows { start } => write!(f, "windows/{start}"),
        }
    }
}

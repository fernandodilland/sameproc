//! A system that is not known.

use crate::{End, Status, mark::Mark};
use std::io;

pub fn mark(_: u32) -> io::Result<Mark> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn status(_: u32, _: &Mark, _: Option<End>) -> io::Result<Status> {
    Err(io::ErrorKind::Unsupported.into())
}

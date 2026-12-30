//! Windows.
//!
//! While a process has an open handle, its number is not given to another one.

use crate::{End, Status, mark::Mark};
use std::io;
use winsafe::{HPROCESS, co, guard::CloseHandleGuard};

type Handle = CloseHandleGuard<HPROCESS>;

const LOOK: co::PROCESS = co::PROCESS::QUERY_LIMITED_INFORMATION;

pub fn mark(id: u32) -> io::Result<Mark> {
    let process = open(id, LOOK)?.ok_or(io::ErrorKind::NotFound)?;
    let start = start(&process)?;
    Ok(Mark::Windows { start })
}

pub fn status(id: u32, mark: &Mark, end: Option<End>) -> io::Result<Status> {
    let Mark::Windows { start: saved } = mark else {
        return Ok(Status::OtherBoot);
    };
    let process = match open(id, LOOK | co::PROCESS::SYNCHRONIZE) {
        Ok(Some(process)) => process,
        Ok(None) => return Ok(Status::Gone),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(Status::Hidden),
        Err(error) => return Err(error),
    };
    if has_ended(&process)? || start(&process)? != *saved {
        return Ok(Status::Gone);
    }
    if end.is_some() {
        // To ask for its number, `open` needs `LOOK` too.
        let ended = open(id, LOOK | co::PROCESS::TERMINATE).and_then(|other| {
            other.map_or(Ok(()), |other| other.TerminateProcess(1).map_err(error))
        });
        if let Err(error) = ended {
            // If it ended in the meantime, the error is that there is no permission.
            return if has_ended(&process)? {
                Ok(Status::Gone)
            } else {
                Err(error)
            };
        }
    }
    Ok(Status::Running)
}

fn open(id: u32, access: co::PROCESS) -> io::Result<Option<Handle>> {
    match HPROCESS::OpenProcess(access, false, id) {
        // The numbers are multiples of 4, and for 4001 it opens the 4000.
        Ok(process) => Ok((process.GetProcessId().map_err(error)? == id).then_some(process)),
        Err(co::ERROR::INVALID_PARAMETER) => Ok(None),
        Err(code) => Err(error(code)),
    }
}

fn has_ended(process: &Handle) -> io::Result<bool> {
    let result = process.WaitForSingleObject(Some(0)).map_err(error)?;
    Ok(result != co::WAIT::TIMEOUT)
}

fn start(process: &Handle) -> io::Result<u64> {
    let (start, ..) = process.GetProcessTimes().map_err(error)?;
    Ok(start.into())
}

fn error(code: co::ERROR) -> io::Error {
    io::Error::from_raw_os_error(code.raw().cast_signed())
}

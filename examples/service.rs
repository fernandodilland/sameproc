//! A service that leaves its process in a file, and that is not confused by an old one.
//!
//! `cargo run --example service`

use sameproc::{ParseError, Process, Status};
use std::{error::Error, fs, path::Path, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::temp_dir().join(format!("sameproc-{}", std::process::id()));
    fs::create_dir_all(&folder)?;
    let file = folder.join("server.pid");

    println!("{:<34}{}", "the file is not there:", look(&file)?);

    let mut server = Command::new("sleep").arg("60").spawn()?;
    fs::write(&file, Process::of(server.id())?.to_string())?;
    println!("{:<34}{}", "the server started:", look(&file)?);

    server.kill()?;
    server.wait()?;
    println!("{:<34}{}", "the server ended:", look(&file)?);

    // The file of another server, with the number of a program that is running: this one.
    let me = Process::current()?.to_string();
    let last = me.chars().last().ok_or("empty")?;
    let other = if last == '1' { '2' } else { '1' };
    fs::write(&file, format!("{}{other}", &me[..me.len() - 1]))?;
    println!(
        "{:<34}{}",
        "its number is of another program:",
        look(&file)?
    );

    fs::write(&file, std::process::id().to_string())?;
    println!("{:<34}{}", "a file that only has the number:", look(&file)?);
    fs::remove_dir_all(&folder)?;
    Ok(())
}

/// What to do with what the file says.
fn look(file: &Path) -> Result<String, Box<dyn Error>> {
    let Ok(text) = fs::read_to_string(file) else {
        return Ok("start".into());
    };
    let process = match text.parse::<Process>() {
        Ok(process) => process,
        Err(error @ ParseError::OnlyNumber(_)) => return Ok(format!("ask: {error}")),
        Err(error) => return Err(error.into()),
    };
    Ok(match process.status()? {
        Status::Running => "do not start: it is running".into(),
        Status::Gone | Status::OtherBoot => "start: that one ended".into(),
        Status::OtherContainer | Status::Hidden => "ask: it is not known".into(),
    })
}

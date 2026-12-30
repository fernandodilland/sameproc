//! A signal that arrives while asking is not an error.
#![cfg(target_os = "linux")]

use rustix::process::{Pid, Signal, kill_process};
use sameproc::{Process, Status};
use signal_hook::{consts::SIGUSR1, flag};
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

#[test]
fn signals() {
    let was_received = Arc::new(AtomicBool::new(false));
    flag::register(SIGUSR1, Arc::clone(&was_received)).unwrap();
    // The system gives the signal to this thread if it can, and not to another one of the process.
    let this = fs::read_link("/proc/thread-self").unwrap();
    let this = this.file_name().unwrap().to_str().unwrap().parse().unwrap();
    let this = Pid::from_raw(this).unwrap();

    let me = Process::current().unwrap();
    let is_done = AtomicBool::new(false);
    let found = thread::scope(|scope| {
        scope.spawn(|| {
            while !is_done.load(Ordering::Relaxed) {
                kill_process(this, Signal::USR1).unwrap();
            }
        });
        // It does not stop at the first error, so that the other thread always ends.
        let found: Vec<_> = (0..5_000).map(|_| me.status().ok()).collect();
        is_done.store(true, Ordering::Relaxed);
        found
    });
    let wrong = found
        .iter()
        .filter(|&&status| status != Some(Status::Running));
    assert_eq!(wrong.count(), 0);
    assert!(was_received.load(Ordering::Relaxed));
}

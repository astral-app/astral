use core::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};

use astral_base::bridge::path;
use astral_base::files::{remove, write_atomically};

const FILE: &str = "exit-record";
pub const CRASHED: &str = "crashed";
pub const TASK: &str = "Background task: ";
pub const EXIT_UNKNOWN: c_int = 0;
pub const EXIT_CRASHED: c_int = 1;
pub const EXIT_ENDED: c_int = 2;

pub struct CapturedCrash {
    pub time: i64,
    pub signal: i64,
    pub description: String,
    pub trace: String,
}

pub struct PreviousExit {
    pub kind: c_int,
    pub crash: Option<CapturedCrash>,
}

pub fn file(state: &Path) -> PathBuf {
    state.join(FILE)
}

fn record(directory: *const c_char, length: usize) -> PathBuf {
    file(path(directory, length))
}

pub fn clear(state: &Path) -> bool {
    let record = file(state);

    !record.exists() || remove(&record)
}

pub fn parse_crash(text: &str) -> Option<CapturedCrash> {
    let mut lines = text.lines();

    if lines.next()? != CRASHED {
        return None;
    }

    let time = lines.next()?.trim().parse().ok()?;
    let signal = lines.next()?.trim().parse().ok()?;
    let description = lines.next().unwrap_or_default().to_owned();
    let (task, mut trace): (Vec<&str>, Vec<&str>) = lines.partition(|line| line.starts_with(TASK));
    trace.extend(task);
    let trace = trace.join("\n");

    Some(CapturedCrash {
        time,
        signal,
        description,
        trace,
    })
}

pub fn take(state: &Path) -> PreviousExit {
    let previous = read(state);
    clear(state);

    previous
}

pub fn read(state: &Path) -> PreviousExit {
    let text = std::fs::read(file(state))
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());

    match text {
        None => PreviousExit {
            kind: EXIT_UNKNOWN,
            crash: None,
        },
        Some(text) if text.starts_with(CRASHED) => PreviousExit {
            kind: EXIT_CRASHED,
            crash: parse_crash(&text),
        },
        Some(_) => PreviousExit {
            kind: EXIT_ENDED,
            crash: None,
        },
    }
}

pub unsafe fn astral_exit_record_mark_ended(directory: *const c_char, length: usize) -> c_int {
    c_int::from(write_atomically(&record(directory, length), b"ended"))
}

pub unsafe fn astral_exit_record_clear(directory: *const c_char, length: usize) -> c_int {
    c_int::from(clear(path(directory, length)))
}

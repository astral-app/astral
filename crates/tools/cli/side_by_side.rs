use std::net::{Ipv4Addr, TcpListener};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::repo;

/// More phones than this wait for each other's memory rather than the processor.
const MOST_AT_ONCE: usize = 6;
const STUDIO_PORT: &str = "ASTRAL_STUDIO_PORT";

fn free_port() -> Result<u16, String> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| format!("no free port: {error}"))
}

/// Runs `astral` once and prints what it said in one piece.
fn finished(arguments: &[String]) -> Result<(), String> {
    let output = std::env::current_exe()
        .and_then(|astral| {
            Command::new(astral)
                .args(arguments)
                .env(
                    STUDIO_PORT,
                    free_port().map_err(std::io::Error::other)?.to_string(),
                )
                .stdin(Stdio::null())
                .output()
        })
        .map_err(|error| format!("astral {}: {error}", arguments.join(" ")))?;
    print!("{}", String::from_utf8_lossy(&output.stdout));

    if output.status.success() {
        return Ok(());
    }

    let problem = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Err(format!("astral {}: {problem}", arguments.join(" ")))
}

const WAITING_FOR_A_PROCESSOR: usize = 3;

fn processors() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Runs each command in a process and on a port of its own, since a process holds one phone at a time.
pub fn run(commands: &[Vec<String>]) -> Result<(), String> {
    run_up_to(processors().min(MOST_AT_ONCE), commands)
}

pub fn run_mostly_waiting(commands: &[Vec<String>]) -> Result<(), String> {
    run_up_to(processors() * WAITING_FOR_A_PROCESSOR, commands)
}

fn run_up_to(at_once: usize, commands: &[Vec<String>]) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());

    std::thread::scope(|scope| {
        for _ in 0..at_once.min(commands.len()) {
            scope.spawn(|| {
                while let Some(command) = commands.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(problem) = finished(command) {
                        problems
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push(problem);
                    }
                }
            });
        }
    });

    let problems = problems
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Runs commands that each write their answer to the file named last, and reads the answers in order.
pub fn answers<T: DeserializeOwned>(commands: &[Vec<String>]) -> Result<Vec<T>, String> {
    let scratch = repo::scratch()?;
    let files: Vec<_> = (0..commands.len())
        .map(|index| scratch.0.join(format!("{index}.json")))
        .collect();
    let commands: Vec<Vec<String>> = commands
        .iter()
        .zip(&files)
        .map(|(command, file)| {
            let mut command = command.clone();
            command.push(file.to_string_lossy().into_owned());
            command
        })
        .collect();
    run(&commands)?;

    files
        .iter()
        .map(|file| {
            let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
            serde_json::from_slice(&bytes).map_err(|error| error.to_string())
        })
        .collect()
}

pub fn answer(value: &impl Serialize, file: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    std::fs::write(file, bytes).map_err(|error| format!("{file}: {error}"))
}

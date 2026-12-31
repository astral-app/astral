use std::process::ExitCode;

use astral_start::rust;

const USAGE: &str = "usage: astral-start <command>
  lint --only rust
  test --only rust";

type Run = fn() -> Result<(), String>;

fn command(arguments: &[String]) -> Option<Run> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();

    match words.as_slice() {
        ["lint", "--only", "rust"] => Some(rust::lint),
        ["test", "--only", "rust"] => Some(rust::test),
        _ => None,
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    let Some(run) = command(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astral-start {}: {error}", arguments.join(" "));
            ExitCode::FAILURE
        }
    }
}

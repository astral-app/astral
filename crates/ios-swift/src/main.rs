use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use astral_ios_swift::{Compiler, build};

fn xcrun(arguments: &[&str]) -> Result<PathBuf, String> {
    let output = Command::new("xcrun")
        .args(["--sdk", "iphoneos"])
        .args(arguments)
        .output()
        .map_err(|error| format!("Failed to start xcrun: {error}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }

    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim(),
    ))
}

fn run() -> Result<PathBuf, String> {
    let output = std::env::args()
        .nth(1)
        .ok_or("usage: astral-ios-swift <output folder>, from the repository's root")?;

    let compiler = Compiler {
        program: xcrun(&["--find", "swiftc"])?,
        sdk: xcrun(&["--show-sdk-path"])?,
    };

    build(Path::new("."), Path::new(&output), &compiler)
}

fn main() -> ExitCode {
    match run() {
        Ok(archive) => {
            println!("{}", archive.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

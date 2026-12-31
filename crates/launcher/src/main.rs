use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use astral_launcher::{DIGEST, NOTE, built_tool, digest, only_swaps};

fn note() -> Option<PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .with_file_name("astral-build-note"),
    )
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sources = digest(&root).ok().zip(note());

    if only_swaps(&arguments)
        && let Some((digest, note)) = &sources
        && let Some(tool) = built_tool(note, digest)
    {
        let error = Command::new(&tool).args(&arguments).exec();
        eprintln!("{}: {error}; building it again", tool.display());
    }

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args(["run", "--quiet", "-p", "astral-tools", "--"])
        .args(&arguments);

    if let Some((digest, note)) = sources {
        command.env(DIGEST, digest).env(NOTE, note);
    }

    let error = command.exec();
    eprintln!("cargo: {error}");

    ExitCode::FAILURE
}

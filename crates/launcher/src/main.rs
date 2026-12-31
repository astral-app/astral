use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use astral_launcher::{DIGEST, NOTE, built_tool, digest, only_swaps, repository};

fn note() -> Option<PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .with_file_name("astral-build-note"),
    )
}

const WHIZZLER: &str = "__WHIZZLER_";

/// The program that started this one, or everything is compiled a second time. Whizzler tells only through its own variables.
/// mbx stands in front of the real cargo that `CARGO` names, and without it nothing comes from its cache.
fn builder() -> OsString {
    let is_whizzler =
        std::env::vars_os().any(|(name, _)| name.to_string_lossy().starts_with(WHIZZLER));

    if is_whizzler {
        return "whizzler".into();
    }

    std::env::var_os("CARGO")
        .filter(|_| std::env::var_os("MBX_CARGO_SHIM_DEPTH").is_none())
        .unwrap_or_else(|| "cargo".into())
}

/// The inner cargo must see what the first one saw: another environment, or one without the build cache, compiles everything again.
fn set_by_the_outer_cargo(name: &str) -> bool {
    name == "CARGO"
        || [
            "CARGO_BIN_",
            "CARGO_MANIFEST_",
            "CARGO_PKG_",
            "MBX_CARGO_SHIM_",
            WHIZZLER,
        ]
        .iter()
        .any(|start| name.starts_with(start))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let sources = std::env::current_dir()
        .ok()
        .and_then(|directory| digest(repository(&directory)?).ok())
        .zip(note());

    if only_swaps(&arguments)
        && let Some((digest, note)) = &sources
        && let Some(tool) = built_tool(note, digest)
    {
        let error = Command::new(&tool).args(&arguments).exec();
        eprintln!("{}: {error}; building it again", tool.display());
    }

    let builder = builder();
    let mut command = Command::new(&builder);

    for (name, _) in std::env::vars_os() {
        if set_by_the_outer_cargo(&name.to_string_lossy()) {
            command.env_remove(name);
        }
    }

    command
        .args(["run", "--quiet", "-p", "astral-tools", "--"])
        .args(&arguments);

    if let Some((digest, note)) = sources {
        command.env(DIGEST, digest).env(NOTE, note);
    }

    let error = command.exec();
    eprintln!("{}: {error}", builder.display());

    ExitCode::FAILURE
}

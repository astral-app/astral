use std::path::{Path, PathBuf};

use astral_core::lua::compiler::syntax_error;
use astral_tools_build::repo;

use astral_lint::format::{format, format_plain_lua};
use astral_lint::shorter::shortened;

pub const SDK_LIBRARY: &str = "packages/sdk/library";

pub fn sdk_files() -> Result<Vec<String>, String> {
    let directory = repo::path(&[SDK_LIBRARY]);
    let mut files: Vec<String> = std::fs::read_dir(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".lua"))
        .map(|name| format!("{SDK_LIBRARY}/{name}"))
        .collect();
    files.extend(
        crate::api_examples::files()?
            .iter()
            .filter_map(|file| file.strip_prefix(repo::path(&[])).ok())
            .map(|file| file.to_string_lossy().into_owned()),
    );
    files.sort();
    Ok(files)
}

pub fn check(files: &[String]) -> Result<(), String> {
    let mut unformatted = Vec::new();

    for file in files {
        let source = repo::read(&repo::path(&[file]))?;

        if format_plain_lua(&source) != source {
            unformatted.push(format!("{file}: not formatted; `astral format` fixes it"));
        }
    }

    if unformatted.is_empty() {
        Ok(())
    } else {
        Err(format!("lua format:\n{}", unformatted.join("\n")))
    }
}

pub fn fix(files: &[String]) -> Result<(), String> {
    for file in files {
        let path = repo::path(&[file]);
        let source = repo::read(&path)?;
        let formatted = format_plain_lua(&source);

        if formatted != source {
            std::fs::write(&path, formatted).map_err(|error| format!("{file}: {error}"))?;
        }
    }

    Ok(())
}

fn collect(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_file() {
        files.push(path.to_owned());
        return Ok(());
    }

    let entries =
        std::fs::read_dir(path).map_err(|error| format!("{}: {error}", path.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        let is_lua = path
            .extension()
            .is_some_and(|extension| extension == "lua" || extension == "pluto");

        if path.is_dir() || is_lua {
            collect(&path, files)?;
        }
    }

    Ok(())
}

fn rewrite(paths: &[String], change: impl Fn(&str) -> String) -> Result<(), String> {
    let mut files = Vec::new();

    for path in paths {
        collect(Path::new(path), &mut files)?;
    }

    files.sort();

    for file in files {
        let failed = |error| format!("{}: {error}", file.display());
        let source = std::fs::read_to_string(&file).map_err(failed)?;
        let changed = change(&source);

        if changed != source {
            std::fs::write(&file, changed).map_err(failed)?;
            println!("{}", file.display());
        }
    }

    Ok(())
}

/// Spaces, wraps and indents the code of addons, given as files or folders.
pub fn lay_out(paths: &[String]) -> Result<(), String> {
    rewrite(paths, format)
}

/// Writes code the short way wherever that still compiles, and lays out the files that changed.
pub fn shorten(paths: &[String]) -> Result<(), String> {
    rewrite(paths, |source| {
        let short = shortened(source);
        let is_safe = short != source && syntax_error(&short).is_none();

        if is_safe {
            format(&short)
        } else {
            source.to_owned()
        }
    })
}

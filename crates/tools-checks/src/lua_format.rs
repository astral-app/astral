use astral_tools_build::repo;

use astral_lint::format::format_plain_lua;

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

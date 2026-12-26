use std::collections::BTreeSet;
use std::process::{Child, Command, Stdio};

use crate::parity::plugin_folders;
use crate::plugin_walk::settled;
use crate::repo;
use crate::studio_phone::{Look, start_phone};

const AT_ONCE: usize = 4;

fn languages(folders: &[String]) -> BTreeSet<String> {
    folders
        .iter()
        .filter_map(|folder| std::fs::read_dir(repo::path(&[folder, "i18n"])).ok())
        .flat_map(Iterator::flatten)
        .filter_map(|entry| Some(entry.path().file_stem()?.to_string_lossy().into_owned()))
        .collect()
}

/// Starts every addon on a phone set to one language, and names those that don't start.
pub fn start_in(language: &str) -> Result<(), String> {
    let state = repo::scratch()?;
    let look = Look {
        language: language.to_owned(),
        ..Look::default()
    };
    let mut phone = start_phone(&state.0, &look, &plugin_folders()?)?;
    let status = settled(&mut phone);
    let stopped: Vec<String> = status["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| plugin["running"] != true || plugin["failed"] == true)
        .map(|plugin| {
            let text = |field: &str| plugin[field].as_str().unwrap_or_default().to_owned();
            format!("{language}: {}: {}", text("id"), text("error"))
        })
        .collect();

    if status["plugins"].as_array().is_none_or(Vec::is_empty) {
        return Err(format!("{language}: the phone lists no addons"));
    }

    if stopped.is_empty() {
        Ok(())
    } else {
        Err(stopped.join("\n"))
    }
}

fn started(language: &str) -> Result<Child, String> {
    std::env::current_exe()
        .and_then(|astral| {
            Command::new(astral)
                .args(["parity", "language", language])
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
        })
        .map_err(|error| format!("{language}: {error}"))
}

/// Starts every addon in every language, each language in a process of its own.
pub fn check() -> Result<(), String> {
    let languages: Vec<String> = languages(&plugin_folders()?).into_iter().collect();
    let mut problems = Vec::new();

    for batch in languages.chunks(AT_ONCE) {
        let children: Vec<_> = batch.iter().map(|language| started(language)).collect();

        for child in children {
            let finished = child?
                .wait_with_output()
                .map_err(|error| error.to_string())?;

            if !finished.status.success() {
                problems.push(String::from_utf8_lossy(&finished.stderr).trim().to_owned());
            }
        }
    }

    println!("{} languages", languages.len());

    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("addons that don't start:\n{}", problems.join("\n")))
    }
}

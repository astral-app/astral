//! Turns an addon's crash report into a test: looks for made-up steps on the simulated phone that
//! fail the way the report says, and keeps them next to the addon.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use astral_core::lua::host;
use astral_phone::Simulator;
use astral_phone::hunt::{Attempt, Deed, Failure, Hunt};
use astral_tools_build::files;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::flags::Flags;
use crate::repo;
use crate::studio_phone::{Look, start_phone};

const USAGE: &str = "usage: astral crash <issue number|report.md> [--trials 400] [--old] [--write] | astral crash check";
const PLUGINS: [&str; 3] = ["packages", "addons", "plugins"];
const CRASHES: &str = "crashes";
const TRIALS: &str = "400";
const TRIALS_PER_STEP: usize = 20;
const SEED: u64 = 1;
const SCENE: &str = "lounge";
const TURNED_OFF: &str = "' is turned off";
const PERMISSION: &str = "permission '";
const STARTED_AT: &str = " (started at ";
const LEFT_OUT: [&str; 2] = ["signature", "main.luac"];

/// What a report says about how an addon failed, and the steps that make it fail again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    pub issue: Option<u64>,
    #[serde(skip)]
    pub plugin: String,
    #[serde(skip)]
    pub commit: String,
    pub stage: String,
    pub message: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub android: bool,
    #[serde(default)]
    pub permissions_off: Vec<String>,
    /// Where the addon's random numbers start.
    #[serde(default)]
    pub random_start: u32,
    #[serde(default)]
    pub steps: Vec<Deed>,
}

fn row<'a>(report: &'a str, name: &str) -> &'a str {
    report
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.strip_suffix(" |"))
        .filter_map(|line| line.split_once(" | "))
        .find(|(key, _)| *key == name)
        .map_or("", |(_, value)| value.trim())
}

fn permissions_off(message: &str) -> Vec<String> {
    message
        .split_once(TURNED_OFF)
        .and_then(|(before, _)| before.rsplit_once(PERMISSION))
        .map(|(_, permission)| permission.to_owned())
        .into_iter()
        .collect()
}

/// Reads the text of a crash issue.
pub fn read_report(report: &str) -> Result<Reported, String> {
    let plugin = report
        .lines()
        .find_map(|line| line.strip_prefix("- Plugin: `")?.strip_suffix('`'))
        .ok_or("the report names no addon")?;
    let failure = report
        .split("```")
        .nth(1)
        .and_then(|block| block.trim().lines().next())
        .ok_or("the report has no error")?;
    let (stage, message) = failure
        .split_once(": ")
        .ok_or("the report does not say when the addon failed")?;
    let message = message.split(STARTED_AT).next().unwrap_or(message);

    Ok(Reported {
        plugin: plugin.to_owned(),
        commit: row(report, "commit").to_owned(),
        stage: stage.to_owned(),
        message: message.to_owned(),
        language: row(report, "locale").to_owned(),
        android: row(report, "platform") == "android",
        permissions_off: permissions_off(message),
        ..Reported::default()
    })
}

/// A message without what differs from one phone to the next.
fn gist(message: &str) -> String {
    message
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_ascii_digit())
        .collect::<String>()
        .replace("<id>", "")
}

fn is_reported(failure: &Failure, reported: &Reported) -> bool {
    gist(&failure.message).contains(&gist(&reported.message))
}

fn copy_source(from: &Path, into: &Path) -> Result<(), String> {
    let mut failure = None;

    files::walk(from, &|_| false, &mut |file| {
        let Ok(relative) = file.strip_prefix(from) else {
            return;
        };

        if LEFT_OUT.iter().any(|name| relative == Path::new(name)) {
            return;
        }

        let copy = into.join(relative);
        let copied = copy
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::copy(file, &copy).map(|_| ()));

        if let Err(error) = copied {
            failure = Some(format!("{}: {error}", file.display()));
        }
    });

    failure.map_or(Ok(()), Err)
}

fn folder_of(plugin: &str) -> Result<PathBuf, String> {
    repo::plugin_folders()?
        .into_iter()
        .find(|folder| {
            fs::read_to_string(folder.join("manifest.toml"))
                .is_ok_and(|manifest| manifest.contains(&format!("id = \"{plugin}\"\n")))
        })
        .ok_or_else(|| format!("{plugin} is not an addon of this repository"))
}

fn source_at(commit: &str, folder: &Path, into: &Path) -> Result<PathBuf, String> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let path = [PLUGINS.join("/"), name.into_owned()].join("/");
    let archive = into.join("source.tar");
    fs::create_dir_all(into).map_err(|error| error.to_string())?;
    repo::git(&[
        "archive",
        "--output",
        &archive.to_string_lossy(),
        commit,
        "--",
        &path,
    ])?;

    let unpacked = Command::new("tar")
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(into)
        .status()
        .map_err(|error| error.to_string())?;

    if unpacked.success() {
        Ok(into.join(path))
    } else {
        Err(format!("could not unpack {path} at {commit}"))
    }
}

fn phone_with(folder: &Path, reported: &Reported, state: &Path) -> Result<Simulator, String> {
    let source = state
        .join("source")
        .join(folder.file_name().unwrap_or_default());
    copy_source(folder, &source)?;

    let look = Look {
        scene: SCENE.to_owned(),
        language: reported.language.clone(),
        android: reported.android,
        ..Look::default()
    };

    let simulator = start_phone(
        &state.join("phone"),
        &look,
        &[source.to_string_lossy().into_owned()],
    )?;

    for permission in &reported.permissions_off {
        host::set_permission_revoked(&reported.plugin, permission, true);
    }

    Ok(simulator)
}

/// Looks for steps that make the addon in `folder` fail the way the report says.
pub fn hunt_for(
    folder: &Path,
    reported: &Reported,
    trials: usize,
) -> Result<Option<Attempt>, String> {
    let state = repo::scratch()?;
    let mut simulator = phone_with(folder, reported, &state.0)?;
    let mut hunt = Hunt::begin(&mut simulator, &reported.plugin, SEED)?;

    let nothing = Attempt {
        seed: 0,
        deeds: Vec::new(),
    };

    if hunt
        .try_out(&mut simulator, &nothing)
        .is_some_and(|failure| is_reported(&failure, reported))
    {
        return Ok(Some(nothing));
    }

    for _ in 0..trials.div_ceil(TRIALS_PER_STEP) {
        hunt.step(&mut simulator, TRIALS_PER_STEP);

        let found = hunt
            .crashes()
            .find(|crash| is_reported(&crash.failure, reported));

        if let Some(crash) = found {
            return Ok(Some(crash.attempt.clone()));
        }
    }

    for crash in hunt.crashes() {
        println!(
            "something else failed: {}",
            crash.failure.message.lines().next().unwrap_or_default()
        );
    }

    Ok(None)
}

fn without_nulls(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|_, value| !value.is_null());
            fields.values_mut().for_each(without_nulls);
        }
        Value::Array(items) => {
            items.retain(|item| !item.is_null());
            items.iter_mut().for_each(without_nulls);
        }
        _ => {}
    }
}

fn plain(steps: &[Deed]) -> Result<Vec<Deed>, String> {
    let mut steps = serde_json::to_value(steps).map_err(|error| error.to_string())?;
    without_nulls(&mut steps);

    serde_json::from_value(steps).map_err(|error| error.to_string())
}

fn write(folder: &Path, reported: &Reported) -> Result<PathBuf, String> {
    let name = reported
        .issue
        .map_or_else(|| "report".to_owned(), |issue| issue.to_string());
    let path = folder
        .join("tests")
        .join(CRASHES)
        .join(format!("{name}.toml"));
    let text = toml::to_string_pretty(reported).map_err(|error| error.to_string())?;

    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, text))
        .map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(path)
}

fn issue_text(issue: u64) -> Result<String, String> {
    let output = Command::new("gh")
        .args([
            "issue",
            "view",
            &issue.to_string(),
            "--json",
            "body",
            "--jq",
            ".body",
        ])
        .current_dir(repo::path(&[]))
        .output()
        .map_err(|error| format!("gh: {error}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

fn from_report(source: &str, flags: &Flags) -> Result<(), String> {
    let issue = source.parse::<u64>().ok();

    let text = match issue {
        Some(issue) => issue_text(issue)?,
        None => fs::read_to_string(source).map_err(|error| format!("{source}: {error}"))?,
    };

    let mut reported = Reported {
        issue,
        ..read_report(&text)?
    };

    let trials = flags.get("trials").parse().map_err(|_| USAGE.to_owned())?;
    let folder = folder_of(&reported.plugin)?;
    let old = repo::scratch()?;

    let tried = if flags.flag("old") {
        source_at(&reported.commit, &folder, &old.0)?
    } else {
        folder.clone()
    };

    println!(
        "{} failed in {}: {}",
        reported.plugin, reported.stage, reported.message
    );

    let Some(found) = hunt_for(&tried, &reported, trials)? else {
        println!("no made-up steps fail this way in {trials} tries");
        return Ok(());
    };

    reported.random_start = found.seed;
    reported.steps = plain(&found.deeds)?;
    println!("it fails again after {} steps", reported.steps.len());

    for step in &reported.steps {
        println!("  {}", serde_json::to_string(step).unwrap_or_default());
    }

    if flags.flag("write") {
        println!("wrote {}", write(&folder, &reported)?.display());
    }

    Ok(())
}

fn kept_reports() -> Result<Vec<PathBuf>, String> {
    let mut kept = Vec::new();

    for folder in repo::plugin_folders()? {
        let Ok(entries) = fs::read_dir(folder.join("tests").join(CRASHES)) else {
            continue;
        };

        kept.extend(entries.flatten().map(|entry| entry.path()));
    }

    kept.sort();

    Ok(kept)
}

fn replay(file: &Path) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let mut reported: Reported =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))?;
    let folder = file
        .ancestors()
        .nth(3)
        .ok_or("the report is not in an addon's tests")?;
    let manifest = fs::read_to_string(folder.join("manifest.toml"))
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    let manifest: toml::Table = toml::from_str(&manifest).map_err(|error| error.to_string())?;
    reported.plugin = manifest["id"].as_str().unwrap_or_default().to_owned();

    let state = repo::scratch()?;
    let mut simulator = phone_with(folder, &reported, &state.0)?;
    let mut hunt = Hunt::begin(&mut simulator, &reported.plugin, SEED)?;

    let attempt = Attempt {
        seed: reported.random_start,
        deeds: reported.steps.clone(),
    };

    match hunt.try_out(&mut simulator, &attempt) {
        Some(failure) if is_reported(&failure, &reported) => Err(format!(
            "{} fails again: {}",
            reported.plugin, failure.message
        )),
        _ => Ok(()),
    }
}

/// Replays every kept report, each on a phone of its own.
pub fn check() -> Result<(), String> {
    let astral = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut failed = Vec::new();
    let kept = kept_reports()?;

    for file in &kept {
        let passed = Command::new(&astral)
            .args(["crash", "replay"])
            .arg(file)
            .status()
            .map_err(|error| error.to_string())?
            .success();

        if !passed {
            failed.push(file.display().to_string());
        }
    }

    if failed.is_empty() {
        println!("{} reported crashes stay fixed", kept.len());
        Ok(())
    } else {
        Err(format!("reported crashes are back: {}", failed.join(", ")))
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [command] if command == "check" => check(),
        [command, file] if command == "replay" => replay(Path::new(file)),
        [source, rest @ ..] if !source.starts_with('-') => {
            let flags = Flags::new("crash")
                .string("trials", TRIALS)
                .boolean("old")
                .boolean("write")
                .parse(rest)?;

            from_report(source, &flags)
        }
        _ => Err(USAGE.to_owned()),
    }
}

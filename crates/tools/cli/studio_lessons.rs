use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::dev::Dev;
use crate::e2e::{self, Device, Step};
use crate::studio_phone::{Look, RunningPhone};
use crate::{repo, side_by_side};

const LESSONS: [&str; 2] = ["packages", "lessons"];
const PERMISSIONS: [&str; 3] = ["packages", "sdk", "permissions.toml"];
const INTERNAL: &str = "internal";
const PLUGIN: &str = "astral.lesson";
const ROOT: &str = "astral.";
const USAGE: &str = "usage: studio lessons [id]";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub start: String,
    pub steps: Vec<LessonStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonStep {
    pub title: String,
    pub text: String,
    pub hint: String,
    pub solution: String,
    #[serde(default)]
    pub calls: Vec<String>,
    #[serde(default)]
    pub checks: Vec<Step>,
}

pub fn lessons() -> Result<Vec<Lesson>, String> {
    let folder = repo::path(&LESSONS);
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    files.sort();

    files
        .iter()
        .map(|file| {
            toml::from_str(&repo::read(file)?)
                .map_err(|error| format!("{}: {error}", file.display()))
        })
        .collect()
}

fn manifest() -> Result<String, String> {
    let table: toml::Table = toml::from_str(&repo::read(&repo::path(&PERMISSIONS))?)
        .map_err(|error| format!("permissions.toml: {error}"))?;
    let permissions: BTreeSet<&str> = table
        .get("permissions")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(toml::Value::as_str)
        .filter(|permission| *permission != INTERNAL)
        .collect();
    let permissions: Vec<&str> = permissions.into_iter().collect();

    Ok(crate::create::manifest(
        PLUGIN,
        "Lesson",
        "adrian",
        &permissions,
    ))
}

fn load(phone: &Dev, manifest: &str, source: &str) -> Result<(), String> {
    phone.json(
        "POST",
        "/activity",
        &json!({ "record": true, "clear": true }),
    )?;
    let reply = phone.json(
        "PUT",
        "/plugin",
        &json!({ "manifest": manifest, "main": source }),
    )?;
    let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;

    if reply["running"] == true {
        Ok(())
    } else {
        Err(format!("the plugin did not start: {reply}"))
    }
}

fn missing_call(phone: &Dev, step: &LessonStep) -> Result<Option<String>, String> {
    let reply = phone.json("POST", "/activity", &json!({}))?;
    let activity: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
    let made: BTreeSet<&str> = activity["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "call" && entry["plugin"] == PLUGIN)
        .filter_map(|entry| entry["path"].as_str())
        .collect();

    Ok(step
        .calls
        .iter()
        .find(|call| !made.contains(call.trim_start_matches(ROOT)))
        .cloned())
}

fn check(phone: &Dev, step: &mut LessonStep) -> Result<(), String> {
    for check in &mut step.checks {
        check.run_in(PLUGIN);
        e2e::run_step(Device::Studio, check, Path::new(""))?;
    }

    match missing_call(phone, step)? {
        Some(call) => Err(format!("the plugin did not call {call}")),
        None => Ok(()),
    }
}

fn work_through(lesson: &mut Lesson, manifest: &str) -> Result<(), String> {
    let _phone = RunningPhone::start(&Look::default(), &[])?;
    let phone = Dev::studio();
    let mut written = lesson.start.clone();

    for step in &mut lesson.steps {
        let place = format!("{}, {}", lesson.id, step.title);

        load(&phone, manifest, &written).map_err(|error| format!("{place}: {error}"))?;

        if check(&phone, step).is_ok() {
            return Err(format!("{place}: passes before it is done"));
        }

        written.clone_from(&step.solution);
        load(&phone, manifest, &written).map_err(|error| format!("{place}: {error}"))?;
        check(&phone, step).map_err(|error| format!("{place}: the solution fails: {error}"))?;
        println!("  ✓ {}", step.title);
    }

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let wanted = match arguments {
        [] => None,
        [id] if !id.starts_with('-') => Some(id),
        _ => return Err(USAGE.into()),
    };
    let mut chosen = lessons()?;
    chosen.retain(|lesson| wanted.is_none_or(|id| *id == lesson.id));

    if chosen.is_empty() {
        return Err("there is no such lesson".into());
    }

    if let [lesson] = chosen.as_mut_slice() {
        println!("{}", lesson.title);
        return work_through(lesson, &manifest()?);
    }

    let commands: Vec<_> = chosen
        .iter()
        .map(|lesson| {
            ["studio", "lessons", &lesson.id]
                .map(str::to_owned)
                .to_vec()
        })
        .collect();
    side_by_side::run(&commands)
}

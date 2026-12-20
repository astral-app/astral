use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::{Value, json};

use crate::{dev, plugin_tests, repo, signing};

const USAGE: &str = "usage: astral-dev editor <settings | folder <file> | save <file> | push|test|lint|errors <file> | eval <file> <lua>>";
const ERROR_LOCATION: &str = r"([\w./-]+):(\d+): ([^\n]*)";
const PUSHED_EXTENSIONS: [&str; 4] = ["lua", "toml", "png", "json"];

pub fn plugin_folder(file: &Path) -> Option<PathBuf> {
    file.ancestors()
        .skip(1)
        .find(|directory| directory.join("manifest.toml").is_file())
        .map(Path::to_path_buf)
}

pub fn pushes_on_save(file: &Path) -> bool {
    let pushed_kind = file
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| PUSHED_EXTENSIONS.contains(&extension));
    let in_tests = file
        .components()
        .any(|component| component.as_os_str() == "tests");

    pushed_kind && !in_tests
}

fn module_of<'a>(chunk: &'a str, id: &str, main: &'a str) -> &'a str {
    if chunk == id {
        return main;
    }

    chunk
        .strip_prefix(id)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(chunk)
}

pub fn error_locations(error: &str, folder: &Path, id: &str, main: &str) -> Vec<Value> {
    let pattern = Regex::new(ERROR_LOCATION).expect("pattern");

    pattern
        .captures_iter(error)
        .filter_map(|found| {
            let file = folder.join(module_of(&found[1], id, main));
            file.is_file().then(|| {
                json!({
                    "file": repo::text(&file),
                    "line": found[2].parse::<u64>().unwrap_or(1),
                    "message": found[3].trim(),
                })
            })
        })
        .collect()
}

fn device_error(id: &str) -> Result<String, String> {
    let mut device = dev::Dev::new();
    device.forward()?;
    let status: Value = serde_json::from_str(&device.request("GET", "/status", None)?)
        .map_err(|error| format!("Failed to read the device status: {error}"))?;

    Ok(status["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == id)
        .and_then(|plugin| plugin["error"].as_str())
        .unwrap_or_default()
        .to_owned())
}

fn errors(file: &str) -> Result<(), String> {
    let folder = folder_of(file)?;
    let manifest = signing::read_manifest(&folder)?;
    let error = device_error(&manifest.id)?;
    println!(
        "{}",
        Value::from(error_locations(
            &error,
            &folder,
            &manifest.id,
            &manifest.main
        ))
    );

    Ok(())
}

fn eval(file: &str, code: &str) -> Result<(), String> {
    let folder = folder_of(file)?;
    let id = signing::read_manifest(&folder)?.id;

    dev::run(&["eval".to_owned(), id, code.to_owned()])
}

fn folder_of(file: &str) -> Result<PathBuf, String> {
    plugin_folder(Path::new(file)).ok_or_else(|| format!("{file} is not inside a plugin folder"))
}

fn on_folder(command: &str, file: &str) -> Result<(), String> {
    let folder = repo::text(&folder_of(file)?);

    match command {
        "test" => {
            let count = plugin_tests::run_folder(Path::new(&folder))?;
            println!("{folder}: {count} test files passed");
            Ok(())
        }
        "lint" => crate::author::run(&["lint".to_owned(), folder]),
        _ => dev::run(&["push".to_owned(), folder]),
    }
}

fn save(file: &str) -> Result<(), String> {
    if !pushes_on_save(Path::new(file)) {
        return Ok(());
    }

    match plugin_folder(Path::new(file)) {
        Some(folder) => dev::run(&["push".to_owned(), repo::text(&folder)]),
        None => Ok(()),
    }
}

fn connected() -> Result<dev::Dev, String> {
    let mut device = dev::Dev::new();
    device.forward()?;
    Ok(device)
}

fn file_argument(arguments: &[Value]) -> Result<&str, String> {
    arguments
        .first()
        .and_then(Value::as_str)
        .ok_or_else(|| "the command needs the file it runs for".to_owned())
}

fn pushed(file: &str) -> Result<Value, String> {
    let reply = connected()?.upload(&folder_of(file)?)?;
    Ok(Value::String(reply))
}

fn evaluated(file: &str, code: &str) -> Result<Value, String> {
    let id = signing::read_manifest(&folder_of(file)?)?.id;
    let body = json!({ "plugin": id, "code": code })
        .to_string()
        .into_bytes();
    let reply: Value = serde_json::from_str(&connected()?.request("POST", "/eval", Some(body))?)
        .map_err(|error| format!("Failed to read the eval reply for {id}: {error}"))?;

    Ok(reply.get("result").cloned().unwrap_or(Value::Null))
}

fn located_errors(file: &str) -> Result<Value, String> {
    let folder = folder_of(file)?;
    let manifest = signing::read_manifest(&folder)?;
    let error = device_error(&manifest.id)?;

    Ok(Value::from(error_locations(
        &error,
        &folder,
        &manifest.id,
        &manifest.main,
    )))
}

pub fn command(name: &str, arguments: &[Value]) -> Result<Value, String> {
    let file = file_argument(arguments)?;

    match name {
        "astral-dev.push" => pushed(file),
        "astral-dev.save"
            if pushes_on_save(Path::new(file)) && plugin_folder(Path::new(file)).is_some() =>
        {
            pushed(file)
        }
        "astral-dev.save" => Ok(Value::Null),
        "astral-dev.eval" => {
            let code = arguments
                .get(1)
                .and_then(Value::as_str)
                .ok_or("astral-dev.eval needs the Lua to run")?;
            evaluated(file, code)
        }
        "astral-dev.deviceErrors" => located_errors(file),
        _ => Err(format!("{name} is not a device command")),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["folder", file] => {
            println!("{}", repo::text(&folder_of(file)?));
            Ok(())
        }
        ["save", file] => save(file),
        ["errors", file] => errors(file),
        ["eval", file, code] => eval(file, code),
        [command @ ("push" | "test" | "lint"), file] => on_folder(command, file),
        _ => Err(USAGE.into()),
    }
}

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::flags::environment;
use crate::repo::{self, strings};

const PLUGINS: &str = "packages/addons/plugins/";

const RESOURCES: [&str; 2] = ["packages/addons/themes/", "docs/themes/palettes/"];
const VENDORED: &str = "vendor/";
const IOS_CRATE: &str = "apps/ios";
const ANDROID_CRATE: &str = "apps/android/native";
const DEPENDENCY_TABLES: [&str; 2] = ["dependencies", "build-dependencies"];
const POLL: Duration = Duration::from_millis(400);
const SETTLE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Device {
    Ios,
    Android,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    PushPlugin(String),
    Swap(Device),
    Deploy(Device),
}

pub fn device_from(value: &str) -> Device {
    if value == "android" || value.starts_with("android:") {
        Device::Android
    } else {
        Device::Ios
    }
}

fn plugin_folder(file: &str) -> Option<String> {
    let name = file.strip_prefix(PLUGINS)?.split('/').next()?;
    let inside = file.len() > PLUGINS.len() + name.len() + 1;
    let tests = file.contains("/tests/");

    (inside && !name.is_empty() && !tests).then(|| format!("{PLUGINS}{name}"))
}

fn is_native_source(file: &str) -> bool {
    !file.ends_with(".md") && !file.contains("/tests/") && !file.contains("/benches/")
}

fn path_dependencies(manifest: &toml::Table) -> Vec<&str> {
    let platforms = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(toml::Value::as_table);

    std::iter::once(manifest)
        .chain(platforms)
        .flat_map(|section| {
            DEPENDENCY_TABLES
                .iter()
                .filter_map(|name| section.get(*name)?.as_table())
        })
        .flat_map(toml::Table::values)
        .filter_map(|dependency| dependency.get("path")?.as_str())
        .collect()
}

pub fn native_folders(root: &Path, device: Device) -> Vec<String> {
    let start = match device {
        Device::Ios => IOS_CRATE,
        Device::Android => ANDROID_CRATE,
    };

    let mut found = BTreeSet::new();
    let mut waiting = vec![root.join(start)];

    while let Some(folder) = waiting.pop() {
        let Ok(folder) = folder.canonicalize() else {
            continue;
        };

        if !found.insert(folder.clone()) {
            continue;
        }

        let Ok(text) = std::fs::read_to_string(folder.join("Cargo.toml")) else {
            continue;
        };

        if let Ok(manifest) = toml::from_str::<toml::Table>(&text) {
            waiting.extend(
                path_dependencies(&manifest)
                    .into_iter()
                    .map(|path| folder.join(path)),
            );
        }
    }

    let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());

    found
        .iter()
        .filter_map(|folder| folder.strip_prefix(&root).ok())
        .map(|folder| format!("{}/", folder.display()))
        .chain([VENDORED.to_owned()])
        .collect()
}

pub fn actions(files: &[String], device: Device, native: &[String]) -> Vec<Action> {
    let mut planned = BTreeSet::new();

    for file in files {
        if let Some(folder) = plugin_folder(file) {
            planned.insert(Action::PushPlugin(folder));
        } else if RESOURCES.iter().any(|folder| file.starts_with(folder)) {
            planned.insert(Action::Deploy(device));
        } else if is_native_source(file) && native.iter().any(|folder| file.starts_with(folder)) {
            planned.insert(Action::Swap(device));
        }
    }

    if planned.contains(&Action::Deploy(device)) {
        planned.remove(&Action::Swap(device));
    }

    planned.into_iter().collect()
}

fn changed_files(root: &Path) -> Vec<String> {
    let listed = repo::output(
        root,
        "git",
        &strings(&["status", "--porcelain", "--untracked-files=all"]),
    )
    .unwrap_or_default();

    listed
        .lines()
        .filter_map(|line| line.get(3..))
        .map(|path| path.rsplit(" -> ").next().unwrap_or(path).to_owned())
        .collect()
}

fn modified(root: &Path, files: &[String]) -> BTreeMap<String, SystemTime> {
    files
        .iter()
        .map(|file| {
            let time = std::fs::metadata(root.join(file))
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (file.clone(), time)
        })
        .collect()
}

pub fn touched_files(
    seen: &BTreeMap<String, SystemTime>,
    current: &BTreeMap<String, SystemTime>,
) -> Vec<String> {
    let edited = current
        .iter()
        .filter(|(file, time)| seen.get(*file) != Some(*time))
        .map(|(file, _)| file.clone());
    let restored = seen
        .keys()
        .filter(|file| !current.contains_key(*file))
        .cloned();

    edited.chain(restored).collect()
}

fn arguments(action: &Action) -> Vec<String> {
    match action {
        Action::PushPlugin(folder) => strings(&["dev", "push", folder]),
        Action::Swap(Device::Ios) => strings(&["vphone", "swap"]),
        Action::Swap(Device::Android) => strings(&["avd", "swap"]),
        Action::Deploy(Device::Ios) => strings(&["vphone", "deploy"]),
        Action::Deploy(Device::Android) => strings(&["avd", "deploy"]),
    }
}

fn perform(action: &Action) {
    let command = arguments(action);
    eprintln!("watch: astral {}", command.join(" "));
    let status = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|astral| {
            std::process::Command::new(astral)
                .args(&command)
                .status()
                .map_err(|error| error.to_string())
        });

    match status {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("watch: astral {} exited with {status}", command.join(" ")),
        Err(error) => eprintln!("Failed to run astral {}: {error}", command.join(" ")),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err("usage: astral watch (DEVICE=android follows the emulator)".into());
    }

    let root = repo::path(&[]);
    let device = device_from(&environment("DEVICE"));
    let native = native_folders(&root, device);
    eprintln!(
        "watch: {device:?}; plugin edits push, code edits swap in an unoptimised library, theme edits deploy; deploy again before judging speed"
    );
    let mut seen = modified(&root, &changed_files(&root));

    loop {
        std::thread::sleep(POLL);
        let current = modified(&root, &changed_files(&root));
        let touched = touched_files(&seen, &current);

        if touched.is_empty() {
            seen = current;
            continue;
        }

        std::thread::sleep(SETTLE);

        for action in actions(&touched, device, &native) {
            perform(&action);
        }

        seen = modified(&root, &changed_files(&root));
    }
}

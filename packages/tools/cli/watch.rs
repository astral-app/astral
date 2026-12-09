use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::flags::environment;
use crate::repo::{self, strings};

const PLUGINS: &str = "packages/addons/plugins/";

const SHARED_NATIVE: [&str; 11] = [
    "packages/core/",
    "packages/lua/",
    "packages/runtime/",
    "packages/support/",
    "packages/types/",
    "packages/wire/",
    "packages/diagnostics/",
    "packages/discord/",
    "packages/network/",
    "packages/graphics/",
    "vendor/",
];

const IOS_NATIVE: &str = "packages/ios/";
const ANDROID_NATIVE: &str = "packages/android/";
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

fn reaches_device(file: &str, device: Device) -> bool {
    if !is_native_source(file) {
        return false;
    }

    let own = match device {
        Device::Ios => IOS_NATIVE,
        Device::Android => ANDROID_NATIVE,
    };

    file.starts_with(own) || SHARED_NATIVE.iter().any(|shared| file.starts_with(shared))
}

pub fn actions(files: &[String], device: Device) -> Vec<Action> {
    let mut planned = BTreeSet::new();

    for file in files {
        if let Some(folder) = plugin_folder(file) {
            planned.insert(Action::PushPlugin(folder));
        } else if reaches_device(file, device) {
            planned.insert(Action::Deploy(device));
        }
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
        return Err("usage: astral watch (DEVICE=android deploys to the emulator)".into());
    }

    let root = repo::path(&[]);
    let device = device_from(&environment("DEVICE"));
    eprintln!("watch: {device:?}; plugin edits push, native edits deploy");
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

        for action in actions(&touched, device) {
            perform(&action);
        }

        seen = modified(&root, &changed_files(&root));
    }
}

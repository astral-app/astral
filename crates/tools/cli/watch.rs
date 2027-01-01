use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

use astral_devices::saved_files::SavedFiles;

use crate::flags::environment;
use crate::repo::{self, strings};
use crate::signing;

const PLUGINS: &str = "packages/addons/plugins/";

const BUILT_IN: &str = "packages/addons/internal/";

const PACKS: [&str; 6] = [
    "packages/addons/bundles/",
    "packages/addons/emoji-packs/",
    "packages/addons/font-packs/",
    "packages/addons/icon-packs/",
    "packages/addons/shaders/",
    "packages/addons/sound-packs/",
];

const RESOURCES: [&str; 3] = [
    "packages/addons/themes/",
    "packages/assets/",
    "docs/themes/palettes/",
];

const EMBEDDED: [&str; 2] = ["packages/sdk/library/astral.lua", "keys/"];
const VENDORED: &str = "vendor/";
const IOS_CRATE: &str = "apps/ios";
const ANDROID_CRATE: &str = "apps/android/native";
const DEPENDENCY_TABLES: [&str; 2] = ["dependencies", "build-dependencies"];
const POLL: Duration = Duration::from_millis(400);
const BUILT: [&str; 3] = ["target", "node_modules", ".git"];

const WATCHED: [&str; 7] = [
    "apps/android",
    "apps/ios",
    "crates",
    "docs/themes",
    "keys",
    "packages",
    "vendor",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Device {
    Ios,
    Android,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    PushPlugin(String),
    PushPackFiles(Vec<String>),
    CompileBuiltIn(String),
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

fn addon_folder(root: &str, file: &str) -> Option<String> {
    let name = file.strip_prefix(root)?.split('/').next()?;
    let inside = file.len() > root.len() + name.len() + 1;
    let tests = file.contains("/tests/");
    let compiled = file.ends_with(".luac");

    (inside && !name.is_empty() && !tests && !compiled).then(|| format!("{root}{name}"))
}

fn is_pack_file(file: &str) -> bool {
    PACKS.iter().any(|root| {
        addon_folder(root, file).is_some_and(|folder| file != format!("{folder}/signature"))
    })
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
    let pack_files: Vec<String> = files
        .iter()
        .filter(|file| is_pack_file(file))
        .cloned()
        .collect();

    if !pack_files.is_empty() {
        planned.insert(Action::PushPackFiles(pack_files));
    }

    for file in files {
        if let Some(folder) = addon_folder(PLUGINS, file) {
            planned.insert(Action::PushPlugin(folder));
        } else if let Some(folder) = addon_folder(BUILT_IN, file) {
            planned.insert(Action::CompileBuiltIn(folder));
            planned.insert(Action::Swap(device));
        } else if EMBEDDED.iter().any(|folder| file.starts_with(folder)) {
            planned.insert(Action::Swap(device));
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

fn command(action: &Action) -> Vec<String> {
    match action {
        Action::PushPlugin(folder) => strings(&["dev", "push", folder]),
        Action::PushPackFiles(files) => {
            let mut command = strings(&["dev", "push-files"]);
            command.extend(files.iter().cloned());
            command
        }
        Action::CompileBuiltIn(_) => Vec::new(),
        Action::Swap(Device::Ios) => strings(&["vphone", "swap"]),
        Action::Swap(Device::Android) => strings(&["avd", "swap"]),
        Action::Deploy(Device::Ios) => strings(&["vphone", "deploy"]),
        Action::Deploy(Device::Android) => strings(&["avd", "deploy"]),
    }
}

fn run_astral(command: &[String]) -> Result<(), String> {
    let command_line = command.join(" ");
    eprintln!("watch: astral {command_line}");

    let status = std::env::current_exe()
        .and_then(|astral| std::process::Command::new(astral).args(command).status())
        .map_err(|error| format!("Failed to run astral {command_line}: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("astral {command_line} exited with {status}"))
    }
}

fn perform(action: &Action) -> Result<(), String> {
    match action {
        Action::CompileBuiltIn(folder) => {
            eprintln!("watch: compile {folder}");
            signing::compile_plugin(&repo::path(&[folder]))
                .map_err(|error| format!("{folder} does not compile: {error}"))
        }
        _ => run_astral(&command(action)),
    }
}

/// Runs the planned actions. A library with a built-in addon that does not compile is not built.
fn perform_all(planned: &[Action]) {
    for action in planned {
        if let Err(error) = perform(action) {
            eprintln!("watch: {error}");

            if matches!(action, Action::CompileBuiltIn(_)) {
                return;
            }
        }
    }
}

fn snapshot(root: &Path) -> BTreeMap<String, SystemTime> {
    modified(root, &changed_files(root))
}

/// Acts on what changed since `seen`. The snapshot it returns is from before the actions, so a file saved while they run counts as changed in the next pass.
pub fn pass(
    root: &Path,
    seen: &BTreeMap<String, SystemTime>,
    settle: &dyn Fn(),
    act: &mut dyn FnMut(&[String]),
) -> BTreeMap<String, SystemTime> {
    let current = snapshot(root);

    if touched_files(seen, &current).is_empty() {
        return current;
    }

    settle();
    let settled = snapshot(root);
    act(&touched_files(seen, &settled));

    settled
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err("usage: astral watch (DEVICE=android follows the emulator)".into());
    }

    let root = repo::path(&[]);
    let device = device_from(&environment("DEVICE"));
    let native = native_folders(&root, device);
    eprintln!(
        "watch: {device:?}; addon edits push, code and built-in addon edits swap in an unoptimised library, theme edits deploy; deploy again before judging speed"
    );
    let folders: Vec<_> = WATCHED.iter().map(|folder| root.join(folder)).collect();
    let saved = SavedFiles::in_folders(&folders, &BUILT, POLL);
    let mut seen = snapshot(&root);

    loop {
        saved.wait();
        seen = pass(&root, &seen, &|| saved.settle(), &mut |touched| {
            perform_all(&actions(touched, device, &native));
        });
    }
}

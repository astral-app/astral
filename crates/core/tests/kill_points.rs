use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use astral_core::plugins::addon_archive::{Archive, install};
use astral_core::plugins::data_rollback::{Data, keep};

use astral_core::plugins::rollback::{
    finish_replacements, finish_roll_backs, installed_version, previous_path, roll_back, settle,
};

use astral_core::plugins::{bundles, packs, store};
use astral_core::support::files::write_atomically;
use astral_core::support::kill_points::{self, Disk, killed_after};
use serde_json::Value;

const ADDON: &str = "app.example";
const PACK: &str = "campfire";
const SHARED: &str = "return 1";

const LEFTOVERS: [&str; 5] = [
    ".installing",
    ".restoring",
    ".replaced",
    ".undoing",
    ".tmp-",
];

const DISKS: [Disk; 5] = [
    Disk {
        refuses_hard_links: false,
        removes_last_file_first: false,
        loses_unflushed: false,
    },
    Disk {
        refuses_hard_links: true,
        removes_last_file_first: false,
        loses_unflushed: false,
    },
    Disk {
        refuses_hard_links: false,
        removes_last_file_first: true,
        loses_unflushed: false,
    },
    Disk {
        refuses_hard_links: false,
        removes_last_file_first: false,
        loses_unflushed: true,
    },
    Disk {
        refuses_hard_links: true,
        removes_last_file_first: true,
        loses_unflushed: true,
    },
];

static STAGES: AtomicUsize = AtomicUsize::new(0);

struct Scene {
    name: &'static str,
    before: fn(&Path),
    act: fn(&Path),
    start: fn(&Path),
    problem: fn(&Path) -> Option<String>,
}

fn plugins(state: &Path) -> PathBuf {
    state.join("plugins")
}

fn pack_folder(state: &Path) -> PathBuf {
    state.join(packs::FOLDERS[0])
}

fn contents(identifier: &str, version: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (
            "manifest.toml",
            format!("id = \"{identifier}\"\nname = \"Example\"\nversion = \"{version}\"\n"),
        ),
        ("main.lua", format!("return {version}")),
        ("lib/shared.lua", SHARED.to_owned()),
    ]
    .into_iter()
    .map(|(name, text)| (name.to_owned(), text.into_bytes()))
    .collect()
}

fn install_version(state: &Path, version: &str) {
    let archive = Archive {
        identifier: ADDON.to_owned(),
        manifest: Value::Null,
        files: contents(ADDON, version),
        signature: None,
    };

    install(&plugins(state), &archive, false).expect("install");
}

fn replace_pack(state: &Path, version: &str) {
    let root = pack_folder(state);
    let staging = root.join(format!(".{PACK}.installing"));

    for (name, text) in contents(PACK, version) {
        assert!(write_atomically(&staging.join(name), &text));
    }

    packs::replace(&root, PACK, &staging).expect("replace");
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();

    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }

    found
}

fn whole_version(folder: &Path, identifier: &str) -> Result<Option<String>, String> {
    if !folder.exists() {
        return Ok(None);
    }

    let version =
        installed_version(folder).ok_or_else(|| format!("{identifier} has no manifest"))?;
    let found: BTreeMap<String, Vec<u8>> = files(folder)
        .into_iter()
        .map(|file| {
            let name = file.strip_prefix(folder).expect("inside").to_string_lossy();
            (name.into_owned(), std::fs::read(&file).expect("read"))
        })
        .collect();

    if found == contents(identifier, &version) {
        Ok(Some(version))
    } else {
        Err(format!("{identifier} {version} is not whole"))
    }
}

fn leftover(root: &Path) -> Option<String> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| LEFTOVERS.iter().any(|leftover| name.contains(leftover)))
        .map(|name| format!("{name} stayed behind"))
}

fn problem_in(root: &Path, identifier: &str, allowed: &[Option<&str>]) -> Option<String> {
    match whole_version(&root.join(identifier), identifier) {
        Err(problem) => Some(problem),
        Ok(version) if allowed.contains(&version.as_deref()) => leftover(root),
        Ok(version) => Some(format!("{identifier} is at {version:?}")),
    }
}

fn start_plugins(state: &Path) {
    finish_replacements(&plugins(state));
    finish_roll_backs(&plugins(state));
}

fn unreferenced(state: &Path) -> Option<String> {
    let store = store::root_beside(&plugins(state));

    for file in files(&store) {
        File::options()
            .write(true)
            .open(file)
            .and_then(|file| file.set_modified(UNIX_EPOCH))
            .expect("age");
    }

    settle(&plugins(state));
    let listed: BTreeSet<String> = store::versions(&store, ADDON)
        .iter()
        .flat_map(|version| {
            store::manifest(&store, ADDON, version)
                .unwrap_or_default()
                .into_values()
        })
        .collect();

    files(&store)
        .into_iter()
        .map(|file| {
            file.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .find(|name| !name.ends_with(".toml") && !listed.contains(name))
        .map(|name| format!("{name} stayed in the store"))
}

fn installing() -> Scene {
    Scene {
        name: "install",
        before: |_| {},
        act: |state| install_version(state, "1"),
        start: start_plugins,
        problem: |state| {
            problem_in(&plugins(state), ADDON, &[None, Some("1")]).or_else(|| unreferenced(state))
        },
    }
}

fn updated_problem(state: &Path) -> Option<String> {
    let root = plugins(state);

    if let Some(problem) = problem_in(&root, ADDON, &[Some("1"), Some("2")]) {
        return Some(problem);
    }

    if installed_version(&root.join(ADDON)).as_deref() == Some("2") {
        roll_back(&root);

        if let Some(problem) = problem_in(&root, ADDON, &[Some("1")]) {
            return Some(format!("after a rollback {problem}"));
        }
    }

    unreferenced(state)
}

fn updating() -> Scene {
    Scene {
        name: "update",
        before: |state| {
            install_version(state, "1");
            settle(&plugins(state));
        },
        act: |state| install_version(state, "2"),
        start: start_plugins,
        problem: updated_problem,
    }
}

fn rolled_back_problem(state: &Path) -> Option<String> {
    let root = plugins(state);

    if let Some(problem) = problem_in(&root, ADDON, &[Some("1"), Some("2")]) {
        return Some(problem);
    }

    let returned = installed_version(&root.join(ADDON)).as_deref() == Some("1");
    let waits = previous_path(&root, ADDON).exists();
    let returning = root.join(format!(".{ADDON}.returning")).exists();

    if returned == waits || returned != returning {
        return Some(format!(
            "rolled back: {returned}, waits: {waits}, data returns: {returning}"
        ));
    }

    unreferenced(state)
}

fn rolling_back() -> Scene {
    Scene {
        name: "roll back",
        before: |state| {
            install_version(state, "1");
            settle(&plugins(state));
            install_version(state, "2");
            keep(&plugins(state), ADDON, Data::default(), true);
        },
        act: |state| {
            roll_back(&plugins(state));
        },
        start: start_plugins,
        problem: rolled_back_problem,
    }
}

fn replacing_a_pack() -> Scene {
    Scene {
        name: "pack",
        before: |state| replace_pack(state, "1"),
        act: |state| replace_pack(state, "2"),
        start: bundles::recover,
        problem: |state| problem_in(&pack_folder(state), PACK, &[Some("1"), Some("2")]),
    }
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");

    for entry in std::fs::read_dir(from).expect("read").flatten() {
        let copy = to.join(entry.file_name());

        if entry.path().is_dir() {
            copy_folder(&entry.path(), &copy);
        } else {
            std::fs::copy(entry.path(), copy).expect("copy");
        }
    }
}

struct Stage {
    scene: Scene,
    folder: PathBuf,
}

impl Stage {
    fn new(scene: Scene) -> Self {
        let number = STAGES.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("astral-kill-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let stage = Self { scene, folder };
        std::fs::create_dir_all(stage.template()).expect("template folder");
        (stage.scene.before)(&stage.template());

        stage
    }

    fn template(&self) -> PathBuf {
        self.folder.join("template")
    }

    fn prepared(&self) -> PathBuf {
        let state = self.folder.join("state");
        let _ = std::fs::remove_dir_all(&state);
        copy_folder(&self.template(), &state);

        state
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn steps(stage: &Stage, disk: Disk) -> usize {
    let state = stage.prepared();

    kill_points::steps(disk, || (stage.scene.act)(&state))
}

fn killed_at(stage: &Stage, disk: Disk, step: usize) -> PathBuf {
    let state = stage.prepared();
    assert!(killed_after(disk, step, || (stage.scene.act)(&state)));

    state
}

fn problem_after(stage: &Stage, state: &Path, killed: &str) -> Option<String> {
    let problem = (stage.scene.problem)(state);
    std::fs::remove_dir_all(state).expect("cleanup");

    problem.map(|problem| format!("{} killed at {killed}: {problem}", stage.scene.name))
}

fn problems_when_the_launch_is_killed_too(
    stage: &Stage,
    disk: Disk,
    step: usize,
    launch_steps: usize,
) -> Vec<String> {
    (0..launch_steps)
        .filter_map(|launch_step| {
            let state = killed_at(stage, disk, step);
            assert!(killed_after(disk, launch_step, || (stage.scene.start)(
                &state
            )));
            (stage.scene.start)(&state);

            problem_after(
                stage,
                &state,
                &format!("step {step} and step {launch_step} of the next launch, {disk:?}"),
            )
        })
        .collect()
}

fn problems(stage: &Stage) -> Vec<String> {
    let mut found = Vec::new();

    for disk in DISKS {
        let mut last_launch_steps = 0;

        for step in 0..steps(stage, disk) {
            let state = killed_at(stage, disk, step);
            let launch_steps = kill_points::steps(disk, || (stage.scene.start)(&state));
            found.extend(problem_after(
                stage,
                &state,
                &format!("step {step}, {disk:?}"),
            ));

            if launch_steps != last_launch_steps && disk.refuses_hard_links && disk.loses_unflushed
            {
                found.extend(problems_when_the_launch_is_killed_too(
                    stage,
                    disk,
                    step,
                    launch_steps,
                ));
            }

            last_launch_steps = launch_steps;
        }
    }

    found
}

fn survives(scene: Scene) {
    let stage = Stage::new(scene);
    assert!(steps(&stage, Disk::default()) > 0);
    let found = problems(&stage);
    assert!(
        found.is_empty(),
        "{} problems:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn an_install_survives_a_kill_at_every_step() {
    survives(installing());
}

#[test]
fn an_update_survives_a_kill_at_every_step() {
    survives(updating());
}

#[test]
fn a_roll_back_survives_a_kill_at_every_step() {
    survives(rolling_back());
}

#[test]
fn a_pack_replacement_survives_a_kill_at_every_step() {
    survives(replacing_a_pack());
}

#[test]
fn an_install_works_again_after_a_kill_at_every_step() {
    for scene in [updating(), replacing_a_pack()] {
        let stage = Stage::new(scene);

        for step in 0..steps(&stage, Disk::default()) {
            let state = killed_at(&stage, Disk::default(), step);
            (stage.scene.start)(&state);
            (stage.scene.act)(&state);
            assert_eq!(
                (stage.scene.problem)(&state),
                None,
                "{} {step}",
                stage.scene.name
            );
            std::fs::remove_dir_all(state).expect("cleanup");
        }
    }
}

#[test]
fn without_the_cleanup_at_launch_a_kill_loses_the_addon() {
    for mut scene in [updating(), replacing_a_pack()] {
        scene.start = |_| {};
        let stage = Stage::new(scene);
        assert!(
            problems(&stage)
                .iter()
                .any(|problem| problem.contains("is at None")),
            "{}",
            stage.scene.name
        );
    }
}

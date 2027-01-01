//! Discord may change a screen in several ways: list by list, edit by edit, or over several batches. Whatever astral
//! adds has to look the same afterwards.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use astral_core::app;
use astral_phone::{Route, SCREENS, Setup, Simulator};
use serde_json::{Value, json};

static SLEPT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const SHOWN: usize = 600;
const EVERY: usize = 8;
const MOST_TICKS: usize = 200;
const STILL_TICKS: usize = 4;
const BETWEEN_TICKS: std::time::Duration = std::time::Duration::from_millis(30);
const WHILE_PENDING: std::time::Duration = std::time::Duration::from_millis(1);

/// A busy computer brings an addon's labels late, so a difference counts only if it is still there with more time.
const PATIENCE: [u32; 4] = [0, 1, 5, 20];

const NOW_MS: f64 = 1_798_300_000_000.0;

const RECORDINGS: [&str; 10] = [
    "flow", "session", "pages", "tour", "voice", "emoji", "menus", "rooms", "sheets", "social",
];

const PLUGINS: [&str; 11] = [
    "avatar-radius",
    "better-you-bar",
    "channel-typing-indicators",
    "character-counter",
    "chat-bubbles",
    "message-latency",
    "more-user-tags",
    "platform-indicators",
    "role-color-everywhere",
    "show-me-your-name",
    "view-raw",
];

const ROUTES: [Route; 3] = [Route::Discord, Route::WholeLists, Route::Split];

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");

    for entry in std::fs::read_dir(from).expect("an addon").flatten() {
        let target = to.join(entry.file_name());

        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file");
        }
    }
}

fn phone(root: &Path) -> Simulator {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");

    for name in PLUGINS {
        copy_folder(
            &repository.join("packages/addons/plugins").join(name),
            &root.join("plugins").join(name),
        );
    }

    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(),
        "version": "9.0.0",
        "now_ms": NOW_MS,
        "scene": "usual",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");

    for name in RECORDINGS {
        let path = repository.join(format!("apps/web/screens/{name}.bin"));
        simulator
            .add_screen(name, &std::fs::read(path).expect("a recording"))
            .expect("a screen");
    }

    simulator.boot();
    simulator
}

/// The screen without the numbers its views happen to have. A corner radius of 0 is what a view has without one.
fn looks(tree: &Value) -> Value {
    let mut props = tree["props"].clone();

    if props["radius"] == 0 {
        props.as_object_mut().map(|props| props.remove("radius"));
    }

    json!({
        "kind": tree["kind"],
        "props": props,
        "children": tree["children"].as_array().into_iter().flatten().map(looks).collect::<Vec<_>>(),
    })
}

fn ids(trees: &[Value]) -> String {
    let mut found = Vec::new();
    let mut open: Vec<&Value> = trees.iter().rev().collect();

    while let Some(tree) = open.pop() {
        for name in ["accessibilityId", "text", "accessibilityLabel"] {
            if let Some(value) = tree["props"].get(name).filter(|value| !value.is_null()) {
                found.push(value.to_string());
            }
        }

        open.extend(tree["children"].as_array().into_iter().flatten().rev());
    }

    found.join(" ")
}

fn difference(left: &Value, right: &Value, path: &str) -> Option<String> {
    if left["kind"] != right["kind"] {
        return Some(format!("{path}: {} is not {}", left["kind"], right["kind"]));
    }

    let props = |tree: &Value| tree["props"].as_object().cloned().unwrap_or_default();
    let (before, after) = (props(left), props(right));
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();

    for name in names {
        let (one, other) = (before.get(name), after.get(name));

        if one != other {
            let shown =
                |value: Option<&Value>| value.map_or("nothing".to_owned(), Value::to_string);

            return Some(format!(
                "{path} ({}): {name} {} is not {}",
                left["props"]["accessibilityId"],
                shown(one),
                shown(other)
            ));
        }
    }

    let children = |tree: &Value| tree["children"].as_array().cloned().unwrap_or_default();
    let name = left["props"]["accessibilityId"].to_string();
    let (left, right) = (children(left), children(right));

    if left.len() != right.len() {
        return Some(format!(
            "{path} ({}): {} children, not {}: {} / {}",
            name,
            left.len(),
            right.len(),
            ids(&left),
            ids(&right)
        ));
    }

    left.iter()
        .zip(&right)
        .enumerate()
        .find_map(|(index, (left, right))| difference(left, right, &format!("{path}/{index}")))
}

/// The screen once it stops changing. The emoji picker, for one, fills in a few rows at a time, and addons add
/// their labels from another thread.
fn settled(simulator: &mut Simulator, patience: u32) -> Value {
    let mut before = Value::Null;
    let mut still = 0;

    for _ in 0..MOST_TICKS {
        simulator.tick(NOW_MS);
        let now = simulator.phone().tree().unwrap_or_default();
        let is_done = now == before && !app::decorations_pending();
        still = if is_done { still + 1 } else { 0 };
        before = now;

        if still == STILL_TICKS {
            break;
        }

        if patience > 0 {
            std::thread::sleep(BETWEEN_TICKS * patience);
        } else if app::decorations_pending() {
            std::thread::sleep(WHILE_PENDING);
        }
    }

    looks(&before)
}

/// How a screen reached this way differs from the same one drawn again, if both opened.
fn differs(
    simulator: &mut Simulator,
    through: Route,
    screen: &str,
    patience: u32,
) -> Option<Option<String>> {
    simulator.phone().draw_through(through);

    if !simulator.visit(screen) {
        return None;
    }

    let reached = settled(simulator, patience);
    simulator.phone().draw_through(Route::Discord);
    simulator.phone().draw_again();

    Some(difference(&reached, &settled(simulator, patience), ""))
}

fn compare(name: &str, visits: impl Iterator<Item = (Route, &'static str)>) {
    let root = std::env::temp_dir().join(format!("astral-routes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut simulator = phone(&root);
    let mut wrong = Vec::new();
    let mut compared = 0;

    for (through, screen) in visits {
        let mut found = None;
        let mut opened = false;

        for patience in PATIENCE {
            let Some(difference) = differs(&mut simulator, through, screen, patience) else {
                break;
            };

            opened = true;
            found = difference;

            if found.is_none() {
                break;
            }
        }

        compared += usize::from(opened);

        if let Some(found) = found {
            let found: String = found.chars().take(SHOWN).collect();
            wrong.push(format!("{screen} through {through:?}: {found}"));
        }
    }

    let _ = std::fs::remove_dir_all(&root);
    println!(
        "slept {} compared {compared}",
        SLEPT.load(std::sync::atomic::Ordering::Relaxed)
    );
    assert!(compared > 0, "no screen opened");
    assert!(
        wrong.is_empty(),
        "{} of {compared}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_changed_screen_looks_like_one_drawn_again() {
    let screens = SCREENS.iter().step_by(EVERY).map(|screen| screen.route);

    compare("some", ROUTES.into_iter().cycle().zip(screens));
}

#[test]
#[ignore = "takes minutes, runs every night"]
fn every_route_to_every_screen_looks_the_same() {
    let visits = ROUTES
        .into_iter()
        .flat_map(|route| SCREENS.iter().map(move |screen| (route, screen.route)));

    compare("all", visits);
}

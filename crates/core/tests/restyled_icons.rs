use std::path::PathBuf;
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use astral_core::app::state::{self, PackKind, Platform, Setup};
use astral_core::plugins::restyled_icons::{path, set_reader};
use astral_icon_recipe::{Picture, Recipe};
use serde_json::Value;

use crate::support::{work, write};

const SIDE: usize = 72;
const RECIPE: &str = "[fill]\nfrom = \"#ff0000\"\n";
const PATIENCE: Duration = Duration::from_secs(10);

static READ_ON: Mutex<Vec<(String, ThreadId)>> = Mutex::new(Vec::new());

fn read(name: &str) -> Option<Picture> {
    READ_ON
        .lock()
        .expect("the list")
        .push((name.to_owned(), std::thread::current().id()));

    let ink = match name {
        "ic_white" => [255; 4],
        "ic_green" => [0, 255, 0, 255],
        _ => return None,
    };

    let pixels = (0..SIDE * SIDE)
        .flat_map(|index| {
            let is_inside =
                (24..48).contains(&(index % SIDE)) && (24..48).contains(&(index / SIDE));
            if is_inside { ink } else { [0; 4] }
        })
        .collect();

    Some(Picture {
        width: SIDE,
        height: SIDE,
        pixels,
    })
}

fn times_read(name: &str) -> usize {
    READ_ON
        .lock()
        .expect("the list")
        .iter()
        .filter(|(read, _)| read == name)
        .count()
}

fn until(what: &str, mut is_done: impl FnMut() -> bool) {
    let started = Instant::now();

    while !is_done() {
        assert!(started.elapsed() < PATIENCE, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn icons_are_restyled_away_from_whoever_asks_and_kept() {
    let state: PathBuf = std::env::temp_dir().join(format!("restyled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    let recipe: Recipe = toml::from_str(RECIPE).expect("the recipe");
    set_reader(read);

    assert_eq!(path(&state, "1", &recipe, "ic_white"), None);
    assert_eq!(path(&state, "1", &recipe, "ic_green"), None);
    assert_eq!(path(&state, "1", &recipe, "ic_missing"), None);

    until("the icon", || {
        path(&state, "1", &recipe, "ic_white").is_some()
    });
    until("the others", || times_read("ic_missing") == 1);
    let file = path(&state, "1", &recipe, "ic_white").expect("the icon");
    let png = std::fs::read(&file).expect("the picture");
    let picture = astral_core::render::convert::to_rgba(&png, 72).expect("a readable picture");
    let middle = (SIDE * SIDE / 2 + SIDE / 2) * 4;
    assert_eq!(picture.data[middle..middle + 4], [255, 0, 0, 255]);

    assert_eq!(path(&state, "1", &recipe, "ic_green"), None);
    assert_eq!(times_read("ic_white"), 1);
    let asking = std::thread::current().id();
    assert!(
        READ_ON
            .lock()
            .expect("the list")
            .iter()
            .all(|(_, thread)| *thread != asking)
    );

    assert_eq!(path(&state, "2", &recipe, "ic_white"), None);
    until("the new build", || {
        path(&state, "2", &recipe, "ic_white").is_some()
    });
    assert!(!std::path::Path::new(&file).exists());
    std::fs::remove_dir_all(&state).expect("the folder is removed");
}

fn restyles_on(name: &str, discord_version: &str) -> bool {
    let root = work(name);
    let state = root.join("state");
    write(
        &state.join("icon-packs/red/manifest.toml"),
        "id = \"red\"\nname = \"Red\"\n\n[recipe.fill]\nfrom = \"#ff0000\"\n",
    );
    set_reader(read);
    let app = state::install(Setup {
        platform: Platform::Android,
        version: "0.0.1".to_owned(),
        commit: String::new(),
        state: state.to_string_lossy().into_owned(),
        resources: root.join("resources").to_string_lossy().into_owned(),
        discord_directory: String::new(),
        discord_version: discord_version.to_owned(),
        languages: Vec::new(),
        recovering: false,
        failed_launches: 0,
        environment: Value::Null,
    });
    assert!(app.select_pack(PackKind::Icons, "red"));
    assert_eq!(app.icon_path("ic_white"), "");
    assert_eq!(app.icon_path("ic_white__secondary"), "");
    let started = Instant::now();

    while started.elapsed() < Duration::from_secs(2) {
        if !app.icon_path("ic_white").is_empty() {
            assert_eq!(times_read("ic_white__secondary"), 0);
            assert_eq!(app.restyled_icons(), ["ic_white"]);
            return true;
        }

        std::thread::sleep(Duration::from_millis(5));
    }

    false
}

#[test]
fn icons_are_redrawn_for_the_discord_version_that_launched() {
    assert!(restyles_on("restyled-version", "361.0"));
}

#[test]
fn an_unknown_discord_version_keeps_discords_icons() {
    assert!(!restyles_on("restyled-unknown", ""));
    assert_eq!(times_read("ic_white"), 0);
}

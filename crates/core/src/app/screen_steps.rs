use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use toml::{Table, Value};

use super::host;
use crate::wire::rewrite::{steps_off, turn_steps_off};
use crate::wire::steps::on_turned_off;

const FILE: &str = "screen-steps.toml";
const BUILD: &str = "build";
const OFF: &str = "off";

struct Place {
    file: PathBuf,
    build: String,
}

static PLACE: OnceLock<Place> = OnceLock::new();

fn turned_off_in(file: &Path, build: &str) -> Vec<String> {
    let table = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| text.parse::<Table>().ok())
        .unwrap_or_default();

    if table.get(BUILD).and_then(Value::as_str) != Some(build) {
        return Vec::new();
    }

    table
        .get(OFF)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect()
}

fn remember(name: &'static str) {
    host::log(&format!(
        "phoenix: the step \"{name}\" is off for this Discord build until astral updates, because its changes could not be read"
    ));

    let Some(place) = PLACE.get() else {
        return;
    };

    let off = steps_off().into_iter().map(Value::from).collect();
    let table = Table::from_iter([
        (BUILD.to_owned(), Value::from(place.build.as_str())),
        (OFF.to_owned(), Value::Array(off)),
    ]);

    if !crate::support::files::write_atomically(&place.file, table.to_string().as_bytes()) {
        host::log("phoenix: could not save which steps are off");
    }
}

/// Keeps the steps off that broke Discord's screens in an earlier launch of the same builds.
pub fn restore(state: &Path, discord: &str, astral: &str) {
    let place = PLACE.get_or_init(|| Place {
        file: state.join(FILE),
        build: format!("{discord} {astral}"),
    });
    on_turned_off(remember);
    let off = turned_off_in(&place.file, &place.build);

    if !off.is_empty() {
        turn_steps_off(&off);
        host::log(&format!("phoenix: steps that are off: {}", off.join(", ")));
    }
}

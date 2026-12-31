//! What a paired studio asks of the phone while it wears the studio's draft.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use super::state::{App, PackKind, app};
use super::theme;
use crate::plugins::worn_draft;
use crate::support::base64::decode_base64;

const CHECKED_EVERY: Duration = Duration::from_secs(5);

const KINDS: [PackKind; 5] = [
    PackKind::Icons,
    PackKind::Emoji,
    PackKind::Fonts,
    PackKind::Sounds,
    PackKind::Shaders,
];

fn show(current: &App, kinds: &[&str]) {
    current.invalidate_packs();

    for kind in KINDS {
        if kinds.contains(&kind.setting()) {
            super::show_pack(current, kind);
        }
    }

    if kinds.contains(&worn_draft::THEME) {
        theme::apply(current, &theme::active(current));
    }

    super::refresh_settings();
}

/// Takes the draft off, so what its owner had on is back.
pub fn stop(current: &App) {
    let kinds = worn_draft::stop(Path::new(&current.state));
    show(current, &kinds);
}

fn watch() {
    let _ = std::thread::Builder::new().spawn(|| {
        while worn_draft::is_worn() {
            std::thread::sleep(CHECKED_EVERY);

            if worn_draft::is_abandoned()
                && let Some(current) = app()
            {
                stop(current);
            }
        }
    });
}

fn change_file(state: &Path, file: &Value) -> Result<(), String> {
    let name = file["path"].as_str().unwrap_or_default();

    let Some(data) = file["data"].as_str() else {
        return worn_draft::remove(state, name);
    };

    let bytes = decode_base64(data).ok_or_else(|| format!("{name} is not readable"))?;

    worn_draft::write(state, name, file["start"].as_u64().unwrap_or(0), &bytes)
}

fn change_files(state: &Path, body: &Value) -> Result<(), String> {
    worn_draft::hear();

    body["files"]
        .as_array()
        .into_iter()
        .flatten()
        .try_for_each(|file| change_file(state, file))
}

/// Answers `POST /draft`: writes `files`, shows them with `wear`, takes the draft off with `stop`, and otherwise only
/// notes that the studio is still there.
pub fn answer(current: &App, body: &Value) -> Result<Value, String> {
    let state = Path::new(&current.state);

    if body["stop"] == true {
        stop(current);
    } else {
        change_files(state, body)?;
    }

    if let Some(kinds) = body["wear"].as_array() {
        let kinds: Vec<&str> = kinds.iter().filter_map(Value::as_str).collect();
        let watched = worn_draft::is_worn();
        show(current, &worn_draft::wear(state, &kinds)?);

        if !watched {
            watch();
        }
    }

    Ok(json!({ "worn": worn_draft::is_worn() }))
}

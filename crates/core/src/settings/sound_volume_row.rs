use serde_json::Value;

use super::model::Row;
use super::pages::{ROW_NUMBER, row};
use crate::lua::host::sound_volume;
use crate::support::translations::tr;

const KEY: &str = "sound-volume";
const PERMISSION: &str = "audio";
const STEPS: i64 = 20;
const PERCENT_PER_STEP: i64 = 100 / STEPS;

/// The slider for how loud an addon may be, for one that may play sounds.
pub fn volume_row(identifier: &str, permissions: &[Value]) -> Option<Row> {
    if !permissions
        .iter()
        .any(|permission| permission == PERMISSION)
    {
        return None;
    }

    let position = (sound_volume::get(identifier) * STEPS as f64).round() as i64;

    Some(
        row(
            KEY,
            tr("ASTRAL_ADDON_VOLUME"),
            "res://ic_mana_voice_normal",
            ROW_NUMBER,
        )
        .detail(format!("{}%", position * PERCENT_PER_STEP))
        .stepper(STEPS, position),
    )
}

/// Takes a position from the slider, and tells whether the key was the slider's.
pub fn slid(identifier: &str, key: &str) -> bool {
    let Some(position) = key
        .strip_prefix(KEY)
        .and_then(|rest| rest.strip_prefix('='))
        .and_then(|position| position.parse::<i64>().ok())
    else {
        return false;
    };

    sound_volume::set(identifier, position.clamp(0, STEPS) as f64 / STEPS as f64);

    true
}

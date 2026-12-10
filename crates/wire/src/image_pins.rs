use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::host_names;
use super::host_send::{self, HostValue};
use super::out::Out;

const PIN: &str = "ImageLoads.pin";
const EVICT: &str = "ImageLoads.evict";
const URIS: &str = "uris";
const HEADER: usize = 16;
const MAX_ASTRAL_PINS: usize = 512;

#[derive(Default)]
struct Pins {
    discord: Vec<String>,
    astral: BTreeSet<String>,
}

static PINS: Mutex<Option<Pins>> = Mutex::new(None);

fn pins() -> MutexGuard<'static, Option<Pins>> {
    PINS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_pins<T>(work: impl FnOnce(&mut Pins) -> T) -> T {
    work(pins().get_or_insert_with(Pins::default))
}

fn is_pin_call(frame: &[u8]) -> bool {
    if frame.len() < HEADER {
        return false;
    }

    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u16::from_le_bytes([frame[4], frame[5]]);
    host_names::number("ImageLoads") == Some(module) && host_names::number(PIN) == Some(method)
}

fn uris_of(frame: &[u8]) -> Option<Vec<String>> {
    let length = u32::from_le_bytes(frame[12..HEADER].try_into().ok()?) as usize;
    let arguments = frame.get(HEADER..HEADER.checked_add(length)?)?;
    let decoded = super::host_log::decode_answer(arguments);
    let uris = decoded.get(URIS)?.as_array()?;
    Some(
        uris.iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    )
}

fn merged(discord: &[String], astral: &BTreeSet<String>) -> Vec<String> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    discord
        .iter()
        .chain(astral.iter())
        .filter(|uri| seen.insert(uri.as_str()))
        .cloned()
        .collect()
}

fn uri_list(uris: Vec<String>) -> Vec<(String, HostValue)> {
    vec![(
        URIS.to_owned(),
        HostValue::List(uris.into_iter().map(HostValue::Text).collect()),
    )]
}

pub fn rewrite_discord_pins(frame: &[u8]) -> Option<Out> {
    if !is_pin_call(frame) {
        return None;
    }

    let discord = uris_of(frame)?;
    let uris = with_pins(|pins| {
        pins.discord = discord;
        (!pins.astral.is_empty()).then(|| merged(&pins.discord, &pins.astral))
    })?;
    let rewritten = host_send::frame(PIN, uri_list(uris)).ok()?;
    let mut out = Out::default();
    out.put(&rewritten);
    Some(out)
}

pub fn pin(uris: &[String]) {
    let all = with_pins(|pins| {
        let before = pins.astral.len();

        for uri in uris {
            if pins.astral.len() >= MAX_ASTRAL_PINS {
                break;
            }

            pins.astral.insert(uri.clone());
        }

        (pins.astral.len() != before).then(|| merged(&pins.discord, &pins.astral))
    });

    if let Some(all) = all
        && let Err(error) = host_send::call(PIN, uri_list(all))
    {
        astral_base::log::log(
            astral_base::log::WARNING,
            "images",
            &format!("Failed to pin {} images in Phoenix: {error}", uris.len()),
        );
    }
}

pub fn unpin(uris: &[String]) {
    let evicted: Vec<String> = with_pins(|pins| {
        uris.iter()
            .filter(|uri| pins.astral.remove(uri.as_str()) && !pins.discord.contains(uri))
            .cloned()
            .collect()
    });

    if evicted.is_empty() {
        return;
    }

    if let Err(error) = host_send::call(EVICT, uri_list(evicted)) {
        astral_base::log::log(
            astral_base::log::WARNING,
            "images",
            &format!(
                "Failed to evict {} images from Phoenix: {error}",
                uris.len()
            ),
        );
    }
}

pub fn pinned_by_astral() -> Vec<String> {
    with_pins(|pins| pins.astral.iter().cloned().collect())
}

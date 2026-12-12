use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use super::host_names;
use super::host_send::{self, HostValue};

const SET: &str = "ClientSwitch.set";
const CLIENT: &str = "client";
const PHOENIX: &str = "phoenix";
const HEADER: usize = 16;

static KEPT: AtomicBool = AtomicBool::new(false);
static ON_REFUSED: OnceLock<fn()> = OnceLock::new();

fn is_set_call(frame: &[u8]) -> bool {
    if frame.len() < HEADER || frame[0] != 1 {
        return false;
    }

    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u16::from_le_bytes([frame[4], frame[5]]);
    host_names::number("ClientSwitch") == Some(module) && host_names::number(SET) == Some(method)
}

fn requested_client(frame: &[u8]) -> Option<String> {
    let length = u32::from_le_bytes(frame[12..HEADER].try_into().ok()?) as usize;
    let arguments = frame.get(HEADER..HEADER.checked_add(length)?)?;
    let decoded = super::host_log::decode_answer(arguments);
    decoded
        .get(CLIENT)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

pub fn leaves_phoenix(frame: &[u8]) -> bool {
    is_set_call(frame) && requested_client(frame).is_some_and(|client| client != PHOENIX)
}

pub fn on_refused(handler: fn()) {
    let _ = ON_REFUSED.set(handler);
}

pub fn refused() {
    if let Some(handler) = ON_REFUSED.get() {
        handler();
    }
}

pub fn kept() -> bool {
    KEPT.load(Ordering::Acquire)
}

pub fn keep_phoenix() {
    if KEPT.load(Ordering::Acquire) || !host_names::loaded() || !host_send::sends_calls() {
        return;
    }

    match host_send::call(
        SET,
        vec![(CLIENT.to_owned(), HostValue::Text(PHOENIX.to_owned()))],
    ) {
        Ok(()) => KEPT.store(true, Ordering::Release),
        Err(error) => astral_base::log::log(
            astral_base::log::WARNING,
            "phoenix",
            &format!("Failed to keep {PHOENIX} as Discord's launch client: {error}"),
        ),
    }
}

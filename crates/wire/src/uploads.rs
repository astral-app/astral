use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::json;

use super::{host_log, host_names, host_send, media_save};

pub type Answered = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;

pub const MAX_READ_BYTES: u64 = 1 << 20;
const CALL_HEADER: usize = 16;
const CALL_KIND: u8 = 1;
const STARTS: [&str; 2] = ["Networking.upload", "BackgroundUploads.start"];
const READ: &str = "MediaPicker.read";
const READ_EVENT: &str = "@read";
const EVENT_FRAME: u8 = 3;
const REMEMBERED_UPLOADS: usize = 64;
const MAX_WAITING_READS: usize = 64;
const PATIENCE: Duration = Duration::from_secs(60);
const FIRST_REQUEST: i32 = 0x4153_0000;
const LAST_REQUEST: i32 = 0x4153_FFFF;
const GAVE_UP: &str = "the file did not start uploading in time";
const TOO_MANY: &str = "too many reads of outgoing files are waiting";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub offset: u64,
    pub length: u64,
}

struct Upload {
    path: String,
    handle: String,
}

struct Reading {
    name: String,
    range: Range,
    sent: bool,
    answered: Answered,
}

struct State {
    uploads: VecDeque<Upload>,
    readings: BTreeMap<i32, Reading>,
    next: i32,
}

static STATE: Mutex<State> = Mutex::new(State {
    uploads: VecDeque::new(),
    readings: BTreeMap::new(),
    next: FIRST_REQUEST,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Upload {
    fn is(&self, name: &str) -> bool {
        self.path
            .strip_suffix(name)
            .is_some_and(|before| before.is_empty() || before.ends_with('/'))
    }
}

impl State {
    fn handle_of(&self, name: &str) -> Option<String> {
        self.uploads
            .iter()
            .rev()
            .find(|upload| upload.is(name))
            .map(|upload| upload.handle.clone())
    }

    fn free_request(&mut self) -> i32 {
        loop {
            let request = self.next;

            self.next = if request == LAST_REQUEST {
                FIRST_REQUEST
            } else {
                request + 1
            };

            if !self.readings.contains_key(&request) {
                return request;
            }
        }
    }

    fn ready(&mut self, upload: &Upload) -> Vec<(i32, Range)> {
        self.readings
            .iter_mut()
            .filter(|(_, reading)| !reading.sent && upload.is(&reading.name))
            .map(|(request, reading)| {
                reading.sent = true;
                (*request, reading.range)
            })
            .collect()
    }
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;

    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());

        plain.push(escaped.unwrap_or(bytes[at]));
        at += if escaped.is_some() { 3 } else { 1 };
    }

    String::from_utf8_lossy(&plain).into_owned()
}

fn path_in(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let (_, path) = rest.split_once('/')?;
    let end = path.find(['?', '#']).unwrap_or(path.len());

    (end > 0).then(|| decoded(&path[..end]))
}

fn starts_upload(frame: &[u8]) -> bool {
    if frame.len() < CALL_HEADER || frame[0] != CALL_KIND {
        return false;
    }

    let method = u16::from_le_bytes([frame[4], frame[5]]);

    STARTS
        .iter()
        .any(|name| host_names::number(name) == Some(method))
}

fn started(frame: &[u8]) -> Option<Upload> {
    if !starts_upload(frame) {
        return None;
    }

    let (url, file) = (host_names::number("url")?, host_names::number("file")?);
    let mut fields = media_save::text_fields(frame)?;

    let mut take = |key: u16| {
        let at = fields.iter().position(|(field, _)| *field == key)?;
        Some(fields.swap_remove(at).1)
    };

    Some(Upload {
        path: path_in(&take(url)?)?,
        handle: take(file)?,
    })
}

pub fn observe(frame: &[u8]) {
    let Some(upload) = started(frame) else {
        return;
    };

    let mut state = state();
    let ready = state.ready(&upload);
    let handle = upload.handle.clone();

    if state.uploads.len() == REMEMBERED_UPLOADS {
        state.uploads.pop_front();
    }

    state.uploads.push_back(upload);
    drop(state);

    for (request, range) in ready {
        let handle = handle.clone();
        astral_base::executor::spawn(move || ask(request, &handle, range));
    }
}

fn answer(request: i32, bytes: Result<Vec<u8>, String>) -> bool {
    let Some(reading) = state().readings.remove(&request) else {
        return false;
    };

    astral_base::executor::spawn(move || (reading.answered)(bytes));

    true
}

fn ask(request: i32, handle: &str, range: Range) {
    let arguments = json!({
        "id": request,
        "handle": handle,
        "offset": range.offset,
        "maxBytes": range.length,
    });

    if let Err(error) = host_send::call_json(READ, &arguments, &[]) {
        answer(request, Err(error));
    }
}

/// Reads part of a file Discord uploads under `name`, waiting for the upload to start.
pub fn read(name: &str, range: Range, answered: Answered) -> Result<(), String> {
    if !host_send::sends_calls() || host_names::number(READ).is_none() {
        return Err("this build of Discord cannot read outgoing files".to_owned());
    }

    let mut state = state();

    if state.readings.len() >= MAX_WAITING_READS {
        return Err(TOO_MANY.to_owned());
    }

    let handle = state.handle_of(name);
    let request = state.free_request();
    state.readings.insert(
        request,
        Reading {
            name: name.to_owned(),
            range,
            sent: handle.is_some(),
            answered,
        },
    );
    drop(state);
    astral_base::executor::after(PATIENCE, move || answer(request, Err(GAVE_UP.to_owned())));

    if let Some(handle) = handle {
        ask(request, &handle, range);
    }

    Ok(())
}

pub fn waits() -> bool {
    !state().readings.is_empty()
}

fn event_end(frame: &[u8]) -> Option<usize> {
    let length = u32::from_le_bytes(frame.get(12..CALL_HEADER)?.try_into().ok()?) as usize;
    let end = CALL_HEADER.checked_add(length)?;

    (end <= frame.len()).then_some(end)
}

/// Takes the answer to astral's own read, which Phoenix never asked for.
pub fn answers(frame: &[u8]) -> bool {
    if frame.first() != Some(&EVENT_FRAME) || !waits() {
        return false;
    }

    let Some(end) = event_end(frame) else {
        return false;
    };

    if host_names::number(READ_EVENT) != Some(u16::from_le_bytes([frame[4], frame[5]])) {
        return false;
    }

    let Some(heard) = host_log::event_arguments(frame) else {
        return false;
    };

    let Some(request) = heard.arguments["id"]
        .as_i64()
        .and_then(|request| i32::try_from(request).ok())
    else {
        return false;
    };

    let bytes = match heard.arguments["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(frame[end..].to_vec()),
    };

    answer(request, bytes)
}

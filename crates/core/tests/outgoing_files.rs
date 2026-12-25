use std::sync::Mutex;
use std::time::Duration;

use astral_core::app::guest_event::{self, Remaining};
use astral_core::wire::host_send::{self, HostValue, encode_call};
use astral_core::wire::{host_calls, host_names, host_taps};

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const READER: &str = "astral.reader";

const NAMES: [(&str, u16); 13] = [
    ("Networking", 43),
    ("Networking.upload", 169),
    ("MediaPicker", 41),
    ("MediaPicker.read", 159),
    ("@read", 338),
    ("id", 417),
    ("url", 422),
    ("headers", 423),
    ("file", 427),
    ("handle", 400),
    ("offset", 429),
    ("maxBytes", 513),
    ("error", 403),
];

const HEADER: usize = 16;

static ASKED: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

unsafe fn keep(frame: *const u8, length: usize) -> core::ffi::c_int {
    let frame = unsafe { core::slice::from_raw_parts(frame, length) };
    ASKED.lock().unwrap().push(frame.to_vec());

    1
}

fn eventually(what: &str, mut happened: impl FnMut() -> bool) {
    for _ in 0..500 {
        if happened() {
            return;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    panic!("{what} never happened");
}

fn start(name: &str) {
    let root = support::work(name);
    let folder = root.join("plugins").join(READER);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{READER}'\nname = 'Reader'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['files.read']\n"
        ),
    );
    write(
        &folder.join("main.lua"),
        "read = {} fn ask(name, options) return tostring(astral.files.read_upload(name, fn(data, reason) read[#read + 1] = tostring(data) .. '|' .. tostring(reason) end, options)) end",
    );
    start_host(&root, developer_settings(&root), None);
    host_names::install(NAMES.map(|(name, number)| (name.to_owned(), number)));
}

fn upload(url: &str, handle: &str) {
    let arguments = HostValue::Fields(vec![
        (417, HostValue::Int(3)),
        (422, HostValue::Text(url.to_owned())),
        (423, HostValue::List(Vec::new())),
        (427, HostValue::Text(handle.to_owned())),
    ]);
    host_calls::claimed(&encode_call(43, 169, &arguments, &[]));
}

fn asked(at: usize) -> serde_json::Value {
    eventually("the read", || ASKED.lock().unwrap().len() > at);
    let frame = ASKED.lock().unwrap()[at].clone();
    assert_eq!(u16::from_le_bytes([frame[4], frame[5]]), 159);

    astral_core::wire::host_log::event_arguments(&frame)
        .expect("arguments")
        .arguments
}

fn answer(id: i64, error: Option<&str>, body: &[u8]) -> Vec<u8> {
    let mut fields = vec![(417, HostValue::Int(i32::try_from(id).unwrap()))];
    fields.extend(error.map(|error| (403, HostValue::Text(error.to_owned()))));
    let mut frame = encode_call(0, 338, &HostValue::Fields(fields), body);
    frame[0] = 3;
    assert!(frame.len() >= HEADER);

    frame
}

#[test]
fn addons_read_the_files_discord_uploads() {
    start("outgoing-files");
    assert_eq!(eval(READER, "return ask('u1/a b.mp3')"), "false");
    host_send::astral_host_calls_set_invoker(Some(keep));

    assert_eq!(
        eval(
            READER,
            "return ask('u1/a b.mp3', { offset = 4, length = 8 })"
        ),
        "true"
    );
    assert!(host_taps::watches_events());
    assert!(ASKED.lock().unwrap().is_empty());
    upload(
        "https://uploads.example/other/a%20b.mp3?upload_id=1",
        "picked://p1",
    );
    upload(
        "https://uploads.example/u1/a%20b.mp3?upload_id=2",
        "picked://p2",
    );
    let first = asked(0);
    assert_eq!(first["handle"], "picked://p2");
    assert_eq!(first["offset"], 4);
    assert_eq!(first["maxBytes"], 8);

    let id = first["id"].as_i64().unwrap();
    assert_eq!(
        guest_event::observe(&answer(7, None, b"discord's")),
        Remaining::Everything
    );
    assert_eq!(
        guest_event::observe(&answer(id, None, b"\0head")),
        Remaining::Nothing
    );
    eventually("the bytes", || eval(READER, "return #read") == "1");
    assert_eq!(eval(READER, "return read[1] == '\\0head|nil'"), "true");
    assert!(!host_taps::watches_events());

    assert_eq!(eval(READER, "return ask('u1/a b.mp3')"), "true");
    let second = asked(1);
    assert_eq!(second["maxBytes"], 1 << 20);
    guest_event::observe(&answer(
        second["id"].as_i64().unwrap(),
        Some("no file"),
        &[],
    ));
    eventually("the refusal", || eval(READER, "return #read") == "2");
    assert_eq!(eval(READER, "return read[2]"), "nil|no file");

    for options in [
        "{ length = 0 }",
        "{ length = 2 << 20 }",
        "{ offset = -1 }",
        "{ offset = 'x' }",
    ] {
        assert_eq!(
            eval(
                READER,
                &format!("return tostring(pcall(ask, 'u1/a b.mp3', {options}))")
            ),
            "false",
            "{options}"
        );
    }

    host_send::astral_host_calls_set_invoker(None);
    stop_host();
}

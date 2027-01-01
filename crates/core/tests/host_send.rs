use std::sync::atomic::{AtomicBool, Ordering};

use astral_core::wire::client_switch;
use astral_core::wire::host_log;
use astral_core::wire::host_names;
use astral_core::wire::host_send::{self, HostValue};
use astral_core::wire::image_pins;
use astral_core::wire::out::{AstralWireBuffer, PropertyOut};

#[test]
fn encodes_a_call_frame_like_phoenix_guest() {
    let frame = host_send::encode_call(
        40,
        154,
        &HostValue::Fields(vec![
            (7, HostValue::Text("hi".into())),
            (9, HostValue::Bool(true)),
        ]),
        &[],
    );
    assert_eq!(&frame[..12], &[1, 0, 40, 0, 154, 0, 0, 0, 0, 0, 0, 0]);
    let arguments_length = u32::from_le_bytes(frame[12..16].try_into().unwrap()) as usize;
    assert_eq!(arguments_length, frame.len() - 16);
    assert_eq!(&frame[16..21], &[8, 2, 0, 0, 0]);
    assert_eq!(&frame[21..23], &7u16.to_le_bytes());
    assert_eq!(&frame[23..30], &[6, 2, 0, 0, 0, b'h', b'i']);
    assert_eq!(&frame[30..], &[9, 0, 2]);
}

#[test]
fn resolves_names_and_drops_conflicts() {
    let count = host_names::install(vec![
        ("Clipboard".to_owned(), 12),
        ("Clipboard.setString".to_owned(), 70),
        ("text".to_owned(), 5),
        ("doubled".to_owned(), 1),
        ("doubled".to_owned(), 2),
        ("same".to_owned(), 3),
        ("same".to_owned(), 3),
    ]);
    assert_eq!(count, 4);
    assert_eq!(host_names::number("doubled"), None);
    assert_eq!(host_names::number("same"), Some(3));
    let frame = host_send::frame(
        "Clipboard.setString",
        vec![("text".into(), HostValue::Text("x".into()))],
    )
    .unwrap();
    assert_eq!(&frame[..6], &[1, 0, 12, 0, 70, 0]);
    assert!(
        host_send::frame("Clipboard.nothing", Vec::new())
            .unwrap_err()
            .contains("Clipboard.nothing")
    );
    assert!(
        host_send::call_json("Clipboard.setString", &serde_json::Value::Null, b"x")
            .unwrap_err()
            .contains("bridge")
    );
    host_send::astral_host_calls_set_answering_invoker(Some(answer_with_a_count));
    let (sender, receiver) = std::sync::mpsc::channel();
    host_send::call_json_answered(
        "Clipboard.setString",
        &serde_json::Value::Null,
        &[],
        Box::new(move |answer| sender.send(answer).unwrap()),
    )
    .unwrap();
    host_send::astral_host_calls_set_answering_invoker(None);
    assert_eq!(receiver.recv().unwrap(), serde_json::json!({ "text": 7 }));
    merges_plugin_pins_into_discords_pin_call();
    hides_logins_from_the_recorder();
}

fn hides_logins_from_the_recorder() {
    host_names::install(vec![
        ("Networking".to_owned(), 43),
        ("Networking.request".to_owned(), 168),
        ("Haptics".to_owned(), 44),
        ("Haptics.play".to_owned(), 169),
        ("method".to_owned(), 421),
        ("url".to_owned(), 422),
        ("headers".to_owned(), 423),
        ("style".to_owned(), 424),
    ]);
    let text = |text: &str| HostValue::Text(text.into());
    let request = host_send::frame(
        "Networking.request",
        vec![
            ("method".into(), text("POST")),
            (
                "url".into(),
                text(&format!(
                    "https://discord.com/api/webhooks/1/{}?wait=1",
                    "w".repeat(68)
                )),
            ),
            (
                "headers".into(),
                HostValue::List(vec![HostValue::List(vec![
                    text("authorization"),
                    text("a made-up login"),
                ])]),
            ),
        ],
    )
    .unwrap();
    assert_eq!(
        host_log::describe(&request).unwrap()["arguments"],
        serde_json::json!({
            "421 method": "POST",
            "422 url": "https://discord.com/api/webhooks/1/<hidden>",
            "423 headers": [["<hidden>", "<hidden>"]],
        })
    );

    let haptics = host_send::frame("Haptics.play", vec![("style".into(), text("soft"))]).unwrap();
    assert_eq!(
        host_log::describe(&haptics).unwrap()["arguments"],
        serde_json::json!({ "424 style": "soft" })
    );
}

fn pinned_uris(frame: &[u8]) -> serde_json::Value {
    let length = u32::from_le_bytes(frame[12..16].try_into().unwrap()) as usize;
    astral_core::wire::host_log::decode_answer(&frame[16..16 + length])["uris"].clone()
}

fn merges_plugin_pins_into_discords_pin_call() {
    host_names::install(vec![
        ("ImageLoads".to_owned(), 32),
        ("ImageLoads.pin".to_owned(), 1876),
        ("ImageLoads.evict".to_owned(), 1435),
        ("uris".to_owned(), 1436),
    ]);

    let discord = |uris: &[&str]| {
        host_send::frame(
            "ImageLoads.pin",
            vec![(
                "uris".into(),
                HostValue::List(
                    uris.iter()
                        .map(|uri| HostValue::Text((*uri).into()))
                        .collect(),
                ),
            )],
        )
        .unwrap()
    };

    assert!(image_pins::rewrite_discord_pins(&discord(&["https://a"])).is_none());
    image_pins::pin(&["https://b".to_owned(), "https://a".to_owned()]);

    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    assert!(
        image_pins::rewrite_discord_pins(&discord(&["https://a", "https://c"]))
            .unwrap()
            .finish(&mut buffer)
    );
    let rewritten = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { libc::free(buffer.bytes.cast()) };
    assert_eq!(
        pinned_uris(&rewritten),
        serde_json::json!(["https://a", "https://c", "https://b"])
    );
    image_pins::unpin(&["https://a".to_owned(), "https://b".to_owned()]);
    assert!(image_pins::pinned_by_astral().is_empty());
    claims_switches_away_from_phoenix();
}

fn claims_switches_away_from_phoenix() {
    host_names::install(vec![
        ("ClientSwitch".to_owned(), 16),
        ("ClientSwitch.set".to_owned(), 103),
        ("client".to_owned(), 792),
    ]);

    let switch = |client: &str| {
        host_send::frame(
            "ClientSwitch.set",
            vec![("client".into(), HostValue::Text(client.into()))],
        )
        .unwrap()
    };

    assert!(client_switch::leaves_phoenix(&switch("react_native")));
    assert!(!client_switch::leaves_phoenix(&switch("phoenix")));
    client_switch::on_refused(note_refusal);
    assert!(!REFUSALS.load(Ordering::Acquire));
    assert!(astral_core::wire::host_calls::claimed(&switch(
        "react_native"
    )));
    assert!(REFUSALS.load(Ordering::Acquire));
}

static REFUSALS: AtomicBool = AtomicBool::new(false);

fn note_refusal() {
    REFUSALS.store(true, Ordering::Release);
}

#[test]
fn reads_host_names_from_a_phoenix_binary() {
    let Some(path) = std::env::var_os("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let image = std::fs::read(path).unwrap();

    let view = astral_core::diagnostics::locate::AstralImageView {
        image: image.as_ptr(),
        length: image.len(),
        slide: 0,
        file: 1,
    };

    let names = astral_core::diagnostics::locate::host_names(&view);

    let find = |wanted: &str| {
        names
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, number)| *number)
    };

    println!("{} entries", names.len());

    for wanted in [
        "Media",
        "Media.save",
        "Images.crop",
        "Diagnostics",
        "Diagnostics.setFpsMonitor",
        "Linking",
        "Linking.openURL",
        "Clipboard",
        "Clipboard.setString",
        "text",
        "url",
    ] {
        println!("{wanted} {:?}", find(wanted));
    }

    assert_eq!(find("Media.save"), Some(154));
    let vtable = astral_core::diagnostics::locate::host_vtable(&view).expect("host vtable");
    println!("host vtable {vtable:#x}");
    let guest = astral_core::diagnostics::locate::guest_vtable(&view).expect("guest vtable");
    println!("guest vtable {guest:#x}");
}

#[test]
fn an_answer_in_its_own_frame_keeps_its_value_and_its_data_apart() {
    use astral_core::wire::host_log::decode_answer_with_body;
    use serde_json::{Value, json};

    let framed = |value: &[u8], data: &[u8]| {
        let mut frame = vec![2, 0, 26, 0, 123, 0, 0, 0, 0, 0, 0, 0];
        frame.extend_from_slice(&u32::try_from(value.len()).unwrap().to_le_bytes());
        frame.extend_from_slice(value);
        frame.extend_from_slice(data);
        frame
    };

    let seven = [3, 7, 0, 0, 0];
    assert_eq!(
        decode_answer_with_body(&framed(&seven, b"data")),
        (json!(7), b"data".as_slice())
    );
    assert_eq!(
        decode_answer_with_body(&framed(&[], b"data")),
        (Value::Null, b"data".as_slice())
    );
    assert_eq!(
        decode_answer_with_body(&[&seven[..], b"data"].concat()),
        (json!(7), b"data".as_slice())
    );
    assert_eq!(decode_answer_with_body(&[2]), (json!(true), &[][..]));
}

unsafe fn answer_with_a_count(_frame: *const u8, _length: usize, token: u64) -> core::ffi::c_int {
    let mut answer = vec![8, 1, 0, 0, 0];
    answer.extend_from_slice(&5u16.to_le_bytes());
    answer.extend_from_slice(&[3, 7, 0, 0, 0]);
    unsafe { host_send::astral_host_call_answered(token, answer.as_ptr(), answer.len()) };
    1
}

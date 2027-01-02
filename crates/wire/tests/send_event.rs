use std::sync::Mutex;

use astral_wire::children::wire_expand_child_edits;
use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::out::Out;
use astral_wire::properties::{NAMES, current, resolve_names};
use astral_wire::send_event::{Refusal, Wanted, is_supported, send, set_sender};
use serde_json::{Value, json};

const LONG_PRESS: u16 = 1000;
const INDEX: u16 = 1001;

static SENT: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

fn name_properties() {
    let mut names: Vec<Option<String>> = vec![None; usize::from(INDEX) + 1];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names[usize::from(LONG_PRESS)] = Some("longPress".to_owned());
    names[usize::from(INDEX)] = Some("rowIndex".to_owned());
    resolve_names(&names);
}

fn draw(write: impl FnOnce(&mut Out)) {
    let mut out = Out::batch();
    write(&mut out);
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    let mut length = 0;

    unsafe {
        assert_eq!(
            wire_scan(out.bytes, out.length, spans.as_mut_ptr(), &mut count),
            0
        );
        wire_expand_child_edits(
            out.bytes,
            out.length,
            spans.as_mut_ptr(),
            &mut count,
            &mut length,
        );
    }

    out.discard();
}

fn row(out: &mut Out, id: i32, identifier: &str, event: &[u8]) {
    out.create(id, b"view", 2);
    out.prop_string(current().accessibility_id, identifier.as_bytes());
    out.prop_events(current().on, event);
}

fn keep(frame: &[u8]) -> bool {
    SENT.lock().unwrap().push(frame.to_vec());

    true
}

fn long_press(identifier: &str, payload: &Value) -> Result<(), Refusal> {
    let is_prefix = identifier.ends_with('*');

    send(
        &Wanted::Identifier {
            identifier: identifier.trim_end_matches('*').to_owned(),
            is_prefix,
        },
        "longPress",
        payload,
    )
}

#[test]
fn an_event_reaches_only_elements_that_listen_and_are_not_guarded() {
    name_properties();
    draw(|out| {
        row(out, 10, "channel.1", b"longPress");
        row(out, 11, "channel.2", b"longPress");
        row(out, 12, "channel.3", b"press");
        row(out, 13, "composer.gift", b"longPress");
        row(out, 14, "deleteAccountButton", b"longPress");
        row(out, 15, "premium-card", b"press");
        row(out, 16, "card.action", b"longPress");
        out.put_children(15, &[16]);
        row(out, 17, "plain.action", b"longPress");
        out.create(18, b"text", 1);
        out.prop_string(current().text, b"Buy now");
        out.put_children(17, &[18]);
        row(out, 19, "message.5", b"longPress");
        out.create(20, b"text", 1);
        out.prop_string(
            current().text,
            b"I went to buy some milk and bread this morning",
        );
        out.put_children(19, &[20]);
    });

    assert!(!is_supported());
    assert_eq!(
        long_press("channel.1", &Value::Null),
        Err(Refusal::Unsupported)
    );
    set_sender(Some(keep));

    assert_eq!(long_press("channel.*", &Value::Null), Ok(()));
    assert_eq!(long_press("channel.1", &json!({ "rowIndex": 3 })), Ok(()));
    assert_eq!(long_press("message.5", &Value::Null), Ok(()));

    for (identifier, payload, refusal) in [
        ("channel.9", Value::Null, Refusal::Missing),
        ("channel.3", Value::Null, Refusal::NotListened),
        ("composer.gift", Value::Null, Refusal::OffLimits),
        ("deleteAccountButton", Value::Null, Refusal::OffLimits),
        ("card.action", Value::Null, Refusal::OffLimits),
        ("plain.action", Value::Null, Refusal::OffLimits),
        ("channel.1", json!({ "madeUp": 3 }), Refusal::Payload),
        ("channel.1", json!([3]), Refusal::Payload),
    ] {
        assert_eq!(
            long_press(identifier, &payload),
            Err(refusal),
            "{identifier}"
        );
    }

    for (node, answer) in [
        (11, Ok(())),
        (12, Err(Refusal::NotListened)),
        (13, Err(Refusal::OffLimits)),
        (99, Err(Refusal::Missing)),
    ] {
        assert_eq!(
            send(&Wanted::Node(node), "longPress", &Value::Null),
            answer,
            "{node}"
        );
    }

    let sent = SENT.lock().unwrap().clone();
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[3], sent[0], "the same element by its node");
    assert_eq!(sent[0], [1, 1, 11, 0, 0, 0, 0xE8, 0x03]);
    assert_eq!(
        sent[1],
        [
            1, 1, 10, 0, 0, 0, 0xE8, 0x03, 8, 1, 0, 0, 0, 0xE9, 0x03, 3, 3, 0, 0, 0
        ]
    );
    set_sender(None);
}

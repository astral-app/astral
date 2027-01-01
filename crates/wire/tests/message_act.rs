use std::sync::Mutex;

use astral_wire::children::wire_expand_child_edits;
use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::message_menu::wire_track_message_nodes;
use astral_wire::out::Out;
use astral_wire::properties::{NAMES, current, resolve_names};
use astral_wire::send_event::{Refusal, act_on_message, prepared_act, set_act_queue, set_sender};

const LIST: i32 = 1;
const FIRST: i32 = 2;
const NAMED: [&str; 4] = ["rowActionsOmit", "rowAccessibilityAction", "index", "name"];
const FIRST_NAMED: u16 = 1000;
const OWN: u64 = 100_000_000_000_000_007;
const OTHER: u64 = 100_000_000_000_000_008;
const GONE: u64 = 100_000_000_000_000_009;

static SENT: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

fn keep(frame: &[u8]) -> bool {
    SENT.lock().unwrap().push(frame.to_vec());

    true
}

static WAITING: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

fn wait(message: u64, action: &str) -> bool {
    WAITING.lock().unwrap().push((message, action.to_owned()));

    true
}

fn name_properties() {
    let mut names: Vec<Option<String>> = vec![None; usize::from(FIRST_NAMED)];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names.extend(NAMED.map(|name| Some(name.to_owned())));
    resolve_names(&names);
}

fn message(out: &mut Out, id: i32, message: u64, omitted: Option<&[u8]>) {
    out.create(id, b"view", 1 + u16::from(omitted.is_some()));
    out.prop_string(current().accessibility_id, b"message-row");

    if let Some(action) = omitted {
        out.prop_events(FIRST_NAMED, action);
    }

    out.create(id + 1, b"text", 1);
    out.prop_string(
        current().accessibility_id,
        format!("message.content:{message}").as_bytes(),
    );
    out.put_children(id, &[id + 1]);
}

fn draw(first: i32, event: &[u8]) {
    let mut out = Out::batch();
    out.create(LIST, b"list", 2);
    out.prop_int(current().first, first);
    out.prop_events(current().on, event);
    message(&mut out, 10, OWN, None);
    message(&mut out, 20, OTHER, Some(b"edit"));
    out.put_children(LIST, &[10, 20]);
    let mut spans = vec![Span::default(); MAX_SPANS];
    let (mut count, mut length) = (0, 0);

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
        wire_track_message_nodes(out.bytes, spans.as_ptr(), count);
    }

    out.discard();
}

#[test]
fn acts_on_a_message_only_as_discord_offers() {
    name_properties();
    draw(FIRST, b"rowPress");
    assert_eq!(act_on_message(OWN, "edit"), Err(Refusal::NotListened));
    draw(FIRST, b"rowAccessibilityAction");

    assert_eq!(act_on_message(OWN, "edit"), Err(Refusal::Unsupported));
    set_sender(Some(keep));

    assert_eq!(act_on_message(OWN, "edit"), Ok(()));
    assert_eq!(act_on_message(OTHER, "edit"), Err(Refusal::NotOffered));
    assert_eq!(act_on_message(OTHER, "reply"), Ok(()));
    assert_eq!(act_on_message(GONE, "reply"), Err(Refusal::Missing));

    let sent = SENT.lock().unwrap().clone();
    let [edit, reply] = sent.as_slice() else {
        panic!("sent {} frames", sent.len());
    };

    for (frame, index, name) in [(edit, FIRST, "edit"), (reply, FIRST + 1, "reply")] {
        assert_eq!(frame[2..6], LIST.to_le_bytes(), "goes to the list");
        assert!(
            frame.windows(4).any(|part| part == index.to_le_bytes()),
            "names the row"
        );
        assert!(
            frame
                .windows(name.len())
                .any(|part| part == name.as_bytes())
        );
    }

    set_act_queue(Some(wait));
    assert_eq!(act_on_message(OWN, "edit"), Ok(()));
    assert_eq!(act_on_message(GONE, "edit"), Err(Refusal::Missing));
    assert_eq!(*WAITING.lock().unwrap(), [(OWN, "edit".to_owned())]);
    assert_eq!(SENT.lock().unwrap().len(), 2, "waits without a row");

    draw(FIRST + 50, b"rowAccessibilityAction");
    let late = prepared_act(OWN, "edit").expect("the message is still there");
    assert!(
        late.windows(4)
            .any(|part| part == (FIRST + 50).to_le_bytes()),
        "finds the row the message has by then"
    );

    set_act_queue(None);
    set_sender(None);
}

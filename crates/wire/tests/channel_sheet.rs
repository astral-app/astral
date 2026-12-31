use core::ffi::{CStr, c_char, c_int};
use std::sync::Mutex;

use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::ids::{astral_wire_note_pressed_identifier, note_unnamed_press};
use astral_wire::message_menu::{
    AstralMenuEntry, astral_wire_set_popover_menu_provider, wire_channel_sheet,
};
use astral_wire::out::Out;
use astral_wire::properties::current;

const SHEET: i32 = 1;
const CONTENT: i32 = 2;
const CARDS: [i32; 2] = [10, 20];
const READ: i32 = 11;
const LINE: i32 = 12;
const MUTE: i32 = 13;
const COPY: i32 = 21;
const HEADER: i32 = 30;
const HEADER_PIN: i32 = 31;
const PIN: i32 = 41;
const PINNED: i32 = 42;
const RADIUS: i64 = 12;

static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

unsafe fn one_entry(title: *const c_char, entries: *mut AstralMenuEntry, _: usize) -> usize {
    let title = unsafe { CStr::from_ptr(title) };
    ASKED
        .lock()
        .unwrap()
        .push(title.to_string_lossy().into_owned());
    let entry = unsafe { &mut *entries };

    for (index, byte) in b"Added".iter().enumerate() {
        entry.label[index] = *byte as c_char;
        entry.action_id[index] = *byte as c_char;
    }

    1
}

/// One entry that follows the mute row, one that follows a row this sheet lacks and one that asks for nothing.
unsafe fn placed_entries(
    _: *const c_char,
    entries: *mut AstralMenuEntry,
    capacity: usize,
) -> usize {
    let entries = unsafe { core::slice::from_raw_parts_mut(entries, capacity) };
    let after = ["res://ic_mana_bell", "res://ic_mana_pin", ""];

    for (entry, after) in entries.iter_mut().zip(after) {
        entry.label[0] = b'A' as c_char;
        entry.action_id[0] = b'A' as c_char;

        for (slot, byte) in entry.after.iter_mut().zip(after.bytes()) {
            *slot = byte as c_char;
        }
    }

    after.len()
}

fn press(identifier: &str) {
    unsafe { astral_wire_note_pressed_identifier(identifier.as_ptr(), identifier.len()) };
}

fn row(out: &mut Out, id: i32, name: &str, icon: &str, corners: &[u16]) {
    out.create(id, b"view", 1 + corners.len() as u16);
    out.prop_string(current().accessibility_id, name.as_bytes());

    for corner in corners {
        out.prop_long(*corner, RADIUS);
    }

    out.create(id * 10, b"image", 1);
    out.prop_string(current().uri, format!("res://{icon}").as_bytes());
    out.create(id * 10 + 1, b"text", 1);
    out.prop_string(current().text, name.as_bytes());
    out.put_children(id, &[id * 10, id * 10 + 1]);
}

/// The sheet of a held DM: "read" and "mute" share a card, and with developer mode "copy" has its own.
fn sheet(copy: Option<&str>) -> Vec<u8> {
    let properties = current();
    let mut out = Out::batch();
    out.create(SHEET, b"sheet", 0);
    out.create(CONTENT, b"view", 0);
    out.create(CARDS[0], b"view", 0);
    row(&mut out, READ, "Marquer comme lu", "ic_mana_eye", &[]);
    out.create(LINE, b"view", 0);
    row(
        &mut out,
        MUTE,
        "Rendre muet",
        "ic_mana_bell_slash",
        &[
            properties.radius_bottom_left,
            properties.radius_bottom_right,
        ],
    );
    out.put_children(CARDS[0], &[READ, LINE, MUTE]);

    if let Some(name) = copy {
        out.create(CARDS[1], b"view", 0);
        row(&mut out, COPY, name, "ic_mana_id", &[properties.radius]);
        out.put_children(CARDS[1], &[COPY]);
        out.put_children(CONTENT, &CARDS);
    } else {
        out.put_children(CONTENT, &CARDS[..1]);
    }

    out.put_children(SHEET, &[CONTENT]);
    let bytes = out.written().to_vec();
    out.discard();

    bytes
}

fn spans_of(bytes: &[u8]) -> Vec<Span> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    spans
}

/// The children the rewritten sheet gives a card, or nothing when the sheet is left alone.
fn card(bytes: &[u8], card: i32) -> Option<Vec<i32>> {
    let spans = spans_of(bytes);
    let mut out = Out::default();
    let mut changed: c_int = 0;

    unsafe {
        wire_channel_sheet(
            bytes.as_ptr(),
            spans.as_ptr(),
            spans.len(),
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };

    if changed == 0 {
        return None;
    }

    let written = out.written().to_vec();
    out.discard();
    let spans = spans_of(&written);
    let list = spans
        .iter()
        .rev()
        .find(|span| span.id == card && span.child_count > 0)?;

    Some(
        (0..list.child_count as usize)
            .map(|index| {
                let at = list.children + index * 4;
                i32::from_le_bytes(written[at..at + 4].try_into().unwrap())
            })
            .collect(),
    )
}

#[test]
fn the_menu_of_a_held_channel_or_dm_takes_rows() {
    let _alone = ONE_AT_A_TIME.lock();
    astral_wire_set_popover_menu_provider(Some(one_entry));
    let translated = sheet(Some("Copier l’identifiant"));
    let plain = sheet(None);

    assert_eq!(card(&sheet(Some("Copy Channel ID")), CARDS[1]), None);

    press("dm.row:200000000000000001");
    let rows = card(&sheet(Some("Copy Channel ID")), CARDS[1]).expect("a DM's menu takes the row");
    assert_eq!((rows.len(), rows[0]), (3, COPY), "below a line of its own");

    let rows = card(&translated, CARDS[1]).expect("in any language");
    assert_eq!((rows.len(), rows[0]), (3, COPY));

    let rows = card(&plain, CARDS[0]).expect("and without developer mode");
    assert_eq!((rows.len(), &rows[..3]), (5, &[READ, LINE, MUTE][..]));

    press("navigation.channel:300000000000000001");
    assert!(card(&plain, CARDS[0]).is_some());
    assert_eq!(
        *ASKED.lock().unwrap(),
        [
            "channel:200000000000000001",
            "channel:200000000000000001",
            "channel:200000000000000001",
            "channel:300000000000000001"
        ]
    );

    press("notifications");
    assert_eq!(
        card(&plain, CARDS[0]),
        None,
        "a sheet something else opened is not a channel's menu"
    );

    press("dm.row:200000000000000001");
    note_unnamed_press();
    assert_eq!(
        card(&plain, CARDS[0]),
        None,
        "nor one that opened from something without an id"
    );
}

#[test]
fn a_row_follows_the_discord_row_it_names() {
    let _alone = ONE_AT_A_TIME.lock();
    astral_wire_set_popover_menu_provider(Some(placed_entries));
    press("dm.row:200000000000000001");

    let both = sheet(Some("Copier l’identifiant"));
    let muted = card(&both, CARDS[0]).expect("the mute row's card takes the first entry");
    assert_eq!((muted.len(), &muted[..3]), (5, &[READ, LINE, MUTE][..]));
    let last = card(&both, CARDS[1]).expect("the others go to the usual place");
    assert_eq!((last.len(), last[0]), (5, COPY));

    let shared = card(&sheet(None), CARDS[0]).expect("which can be the same row");
    assert_eq!((shared.len(), &shared[..3]), (9, &[READ, LINE, MUTE][..]));
}

/// A sheet whose header has a pin button, and whose card may have a pin row below its unpin row.
fn sheet_with_header(has_pin: bool) -> Vec<u8> {
    let mut out = Out::batch();
    out.create(SHEET, b"sheet", 0);
    out.create(CONTENT, b"view", 0);
    out.create(HEADER, b"view", 0);
    out.create(HEADER_PIN, b"view", 1);
    out.prop_string(current().accessibility_id, b"header.pin");
    out.create(HEADER_PIN * 10, b"image", 1);
    out.prop_string(current().uri, b"res://ic_mana_pin");
    out.put_children(HEADER_PIN, &[HEADER_PIN * 10]);
    out.put_children(HEADER, &[HEADER_PIN]);
    out.create(CARDS[0], b"view", 0);

    if has_pin {
        row(&mut out, PINNED, "Unpin", "ic_mana_pin_upright_slash", &[]);
        out.create(LINE, b"view", 0);
        row(&mut out, PIN, "Pin", "ic_mana_pin", &[]);
        out.put_children(CARDS[0], &[PINNED, LINE, PIN]);
    } else {
        row(&mut out, READ, "Read", "ic_mana_eye", &[]);
        out.put_children(CARDS[0], &[READ]);
    }

    out.create(CARDS[1], b"view", 0);
    row(
        &mut out,
        COPY,
        "Copy Channel ID",
        "ic_mana_id",
        &[current().radius],
    );
    out.put_children(CARDS[1], &[COPY]);
    out.put_children(CONTENT, &[HEADER, CARDS[0], CARDS[1]]);
    out.put_children(SHEET, &[CONTENT]);
    let bytes = out.written().to_vec();
    out.discard();

    bytes
}

#[test]
fn a_row_follows_only_rows_of_the_cards_and_the_exact_icon_first() {
    let _alone = ONE_AT_A_TIME.lock();
    astral_wire_set_popover_menu_provider(Some(placed_entries));
    press("dm.row:200000000000000001");

    let exact = card(&sheet_with_header(true), CARDS[0]).expect("the pin row's card");
    assert_eq!((exact.len(), &exact[..3]), (5, &[PINNED, LINE, PIN][..]));

    let without = sheet_with_header(false);
    assert_eq!(
        card(&without, HEADER),
        Some(vec![HEADER_PIN]),
        "leaves the header alone"
    );
    let usual = card(&without, CARDS[1]).expect("everything goes to the usual place");
    assert_eq!(
        (usual.iter().filter(|id| **id == COPY).count(), usual[0]),
        (1, COPY)
    );
    assert!(usual.len() >= 4, "{usual:?}");
}

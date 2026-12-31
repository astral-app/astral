use astral_wire::abi::AstralPatchTarget;
use astral_wire::capture::decode;

use astral_wire::children::{
    discord_children, discord_parent, identified, node_record, wire_reset_child_lists,
};

use astral_wire::ids::current_channel;
use astral_wire::insert::{
    AstralInsertNode, INSERT_VIEW, astral_wire_set_insert_prefixes, astral_wire_set_node_inserter,
    resolved_from, wire_inserted_children,
};

use astral_wire::out::{AstralWireBuffer, Out};
use astral_wire::properties::{current, resolve_names};
use astral_wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free, bad_pieces};
use astral_wire::tag::Op;
use core::ffi::{CStr, c_int};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

const DM_ROW_NAME: &[u8] = b"Nttext\x1d^";
const MEMBER_NAMES: [&[u8]; 3] = [b">+>", b">>>>+>", b">>>>>+>"];
const TIMELINE_HEADER: &[u8] = b"^^^^^^>>>+>+";
const TIMELINE_DM_NAME: &[u8] = b"^^^^^^>>>+>+>+>";
const TIMELINE_INSERT: &CStr = c"chat.timeline:\x1f^^^^^^>>>+>+>+>";
const NAME_ROW: i32 = 14;
const TIMELINE_HOLDER: i32 = 24;
const TIMELINE: i32 = 25;

static ASKED: Mutex<Vec<(i32, String)>> = Mutex::new(Vec::new());

fn kind_of(node: i32) -> String {
    node_record(node).unwrap_or_default().kind
}

fn first_text(node: i32) -> Option<String> {
    let record = node_record(*discord_children(node).first()?)?;
    (record.kind == "text").then_some(record.text)
}

fn above(node: i32) -> Vec<i32> {
    std::iter::successors(Some(node), |node| discord_parent(*node)).collect()
}

fn closest_header(node: i32) -> Option<i32> {
    let above_node = above(node);

    identified("dm.header", false)
        .into_iter()
        .filter_map(|(header, _)| {
            let above_header = above(header);
            let climb = above_node
                .iter()
                .position(|holder| above_header.contains(holder))?;

            Some((climb, header))
        })
        .min()
        .map(|(_, header)| header)
}

fn captures() -> Vec<PathBuf> {
    let screens = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/public/screens");
    let mut files: Vec<PathBuf> = std::fs::read_dir(screens)
        .expect("screens folder")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect();
    files.sort();

    files
}

fn show(batch: &[u8]) {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_settings_rewrite(batch.as_ptr(), batch.len(), &mut buffer);
        astral_wire_buffer_free(&mut buffer);
    }
}

fn show_out(out: Out) {
    show(unsafe { core::slice::from_raw_parts(out.bytes, out.length) });
    out.discard();
}

fn replay(path: &PathBuf, mut check: impl FnMut(usize)) {
    let screen = decode(&std::fs::read(path).expect("capture")).expect("capture decodes");
    wire_reset_child_lists();
    resolve_names(&screen.properties);

    for (index, batch) in screen.batches.iter().enumerate() {
        show(batch);
        check(index);
    }

    assert_eq!(bad_pieces(), 0);
}

fn rows_lead_to_their_name() {
    let (mut rows, mut members) = (0, 0);

    for path in captures() {
        let name = path.display();

        replay(&path, |index| {
            for (row, _) in identified("dm.row:", true) {
                let named = resolved_from(row, DM_ROW_NAME);
                assert_eq!(kind_of(named), "view", "{name} batch {index} row {row}");
                assert!(
                    first_text(named).is_some(),
                    "{name} batch {index} row {row}"
                );
                assert!(
                    above(named).contains(&row),
                    "{name} batch {index} row {row}"
                );
                rows += 1;
            }

            for (member, _) in identified("channel.details.member:", true) {
                let named: Vec<i32> = MEMBER_NAMES
                    .iter()
                    .map(|steps| resolved_from(member, steps))
                    .filter(|named| *named > 0)
                    .collect();
                assert_eq!(named.len(), 1, "{name} batch {index} member {member}");
                assert_eq!(
                    kind_of(named[0]),
                    "view",
                    "{name} batch {index} member {member}"
                );
                assert!(
                    above(named[0]).contains(&member),
                    "{name} batch {index} member {member}"
                );
                members += 1;
            }
        });
    }

    assert!(rows > 0 && members > 0);
}

fn each_timeline_leads_to_the_header_of_its_own_chat() {
    let mut most_stacked = 0;
    let mut names = Vec::new();

    for path in captures()
        .iter()
        .filter(|path| path.ends_with("more.bin") || path.ends_with("social.bin"))
    {
        replay(path, |index| {
            let mut headers = BTreeSet::new();

            for (node, record) in identified("", true) {
                let header = resolved_from(node, TIMELINE_HEADER);

                if record.kind != "list"
                    || node_record(header).is_none_or(|header| header.identifier != "dm.header")
                {
                    continue;
                }

                assert_eq!(
                    closest_header(node),
                    Some(header),
                    "batch {index} list {node}"
                );
                headers.insert(header);
                let named = resolved_from(node, TIMELINE_DM_NAME);

                if named > 0 {
                    names.push(first_text(named));
                }
            }

            most_stacked = most_stacked.max(headers.len());
        });
    }

    names.dedup();
    assert!(most_stacked >= 2);
    assert_eq!(names, [Some("Juniper".to_owned())]);
}

unsafe fn insert_row(
    target: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    _capacity: usize,
    _at_start: *mut c_int,
) -> c_int {
    let target = unsafe { &*target };
    let identifier = unsafe { CStr::from_ptr(target.identifier) }
        .to_string_lossy()
        .into_owned();
    ASKED.lock().expect("asked").push((target.node, identifier));
    let mut row = AstralInsertNode::empty();
    row.kind = INSERT_VIEW;
    row.parent = -1;
    unsafe { nodes.write(row) };

    1
}

fn dm_chat(timeline: &[u8]) -> Out {
    let mut out = Out::batch();
    let parents: [(i32, &[i32]); 15] = [
        (1, &[2, 20]),
        (2, &[3]),
        (3, &[4, 10]),
        (4, &[]),
        (10, &[11, 12]),
        (11, &[]),
        (12, &[13, 16]),
        (13, &[]),
        (16, &[NAME_ROW]),
        (NAME_ROW, &[15]),
        (20, &[21]),
        (21, &[22]),
        (22, &[23]),
        (23, &[24]),
        (TIMELINE_HOLDER, &[TIMELINE]),
    ];

    for (parent, _) in parents {
        out.create(parent, b"view", 0);
    }

    out.create(15, b"text", 0);
    out.create(TIMELINE, b"list", 1);
    out.prop_string(current().accessibility_id, timeline);

    for (parent, children) in parents {
        out.put_children(parent, children);
    }

    out
}

fn asked() -> Vec<(i32, String)> {
    core::mem::take(&mut *ASKED.lock().expect("asked"))
}

fn icons_in_name_row() -> Vec<i32> {
    let mut icons = [0; 4];

    let count =
        unsafe { wire_inserted_children(NAME_ROW, icons.as_mut_ptr(), 4, core::ptr::null_mut()) };

    icons[..count as usize].to_vec()
}

fn show_dm_chat() {
    wire_reset_child_lists();
    astral_wire_set_node_inserter(Some(insert_row));
    unsafe { astral_wire_set_insert_prefixes([TIMELINE_INSERT.as_ptr()].as_ptr(), 1) };
    show_out(dm_chat(b"chat.timeline:0:101"));
}

fn replace_timeline(old: i32, new: i32, identifier: &[u8]) {
    let mut out = Out::batch();
    out.create(new, b"list", 1);
    out.prop_string(current().accessibility_id, identifier);
    out.put_children(TIMELINE_HOLDER, &[new]);
    out.put_op(Op::Remove);
    out.put32(1);
    out.put(&old.to_le_bytes());
    show_out(out);
}

fn remove(node: i32) {
    let mut out = Out::batch();
    out.put_op(Op::Remove);
    out.put32(1);
    out.put(&node.to_le_bytes());
    show_out(out);
}

fn a_dm_on_screen_is_the_current_channel() {
    const FIRST: u64 = 100_000_000_000_000_101;
    const SECOND: u64 = 100_000_000_000_000_102;
    show_dm_chat();
    replace_timeline(
        TIMELINE,
        TIMELINE + 1,
        format!("chat.timeline:0:{FIRST}").as_bytes(),
    );
    assert_eq!(current_channel(), FIRST);
    replace_timeline(
        TIMELINE + 1,
        TIMELINE + 2,
        format!("chat.timeline:0:{SECOND}").as_bytes(),
    );
    assert_eq!(current_channel(), SECOND);

    remove(TIMELINE + 2);
    assert_eq!(
        current_channel(),
        0,
        "no chat is open once its timeline is gone"
    );
    astral_wire_set_node_inserter(None);
}

fn a_replaced_timeline_asks_again_only_for_another_channel() {
    show_dm_chat();
    asked();
    let first = icons_in_name_row();
    replace_timeline(TIMELINE, TIMELINE + 1, b"chat.timeline:0:102");
    assert_eq!(asked(), [(NAME_ROW, "chat.timeline:0:102".to_owned())]);
    let second = icons_in_name_row();
    assert!(first.len() == 1 && second.len() == 1 && first != second);
    replace_timeline(TIMELINE + 1, TIMELINE + 2, b"chat.timeline:0:102");
    assert_eq!(asked(), []);
    assert_eq!(icons_in_name_row(), second);
    replace_timeline(TIMELINE + 2, TIMELINE + 3, b"chat.timeline:0:101");
    assert_eq!(asked(), [(NAME_ROW, "chat.timeline:0:101".to_owned())]);
    astral_wire_set_node_inserter(None);
}

fn a_chat_switched_in_place_asks_for_its_new_channel() {
    show_dm_chat();

    let mut switched = Out::batch();
    switched.update(TIMELINE, 1);
    switched.prop_string(current().accessibility_id, b"chat.timeline:0:102");
    show_out(switched);

    astral_wire_set_node_inserter(None);
    assert_eq!(
        asked(),
        [
            (NAME_ROW, "chat.timeline:0:101".to_owned()),
            (NAME_ROW, "chat.timeline:0:102".to_owned()),
        ]
    );
}

#[test]
fn platform_icons_find_the_names_in_every_capture() {
    rows_lead_to_their_name();
    each_timeline_leads_to_the_header_of_its_own_chat();
    a_chat_switched_in_place_asks_for_its_new_channel();
    a_replaced_timeline_asks_again_only_for_another_channel();
    a_dm_on_screen_is_the_current_channel();
}

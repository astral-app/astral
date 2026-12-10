use core::ffi::{CStr, c_int};
use std::sync::Mutex;

use astral_core::wire::abi::{AstralNameContext, NAME_AVATAR, NAME_VOTER};
use astral_core::wire::names::astral_wire_set_name_colorizer;
use astral_core::wire::out::{AstralWireBuffer, Out};
use astral_core::wire::properties::current;
use astral_core::wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};

const OWNER: u64 = 224_617_799_434_108_928;
const ROLE_COLOR: u32 = 0xff3b_82f6;

static SEEN: Mutex<Vec<(c_int, u64, String)>> = Mutex::new(Vec::new());

unsafe extern "C" fn colorizer(context: *const AstralNameContext, color: *mut u32) -> c_int {
    let context = unsafe { &*context };

    let within = if context.within.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(context.within) }
            .to_string_lossy()
            .into_owned()
    };

    SEEN.lock()
        .expect("seen")
        .push((context.kind, context.user_id, within));
    unsafe { *color = ROLE_COLOR };
    1
}

fn view(out: &mut Out, node: i32, identifier: Option<&[u8]>) {
    out.create(node, b"view", u16::from(identifier.is_some()));

    if let Some(identifier) = identifier {
        out.prop_string(current().accessibility_id, identifier);
    }
}

fn name(out: &mut Out, node: i32) {
    out.create(node, b"text", 1);
    out.prop_string(current().text, "adri\u{e1}n".as_bytes());
}

fn poll_voter_row() -> Out {
    let mut out = Out::batch();
    view(&mut out, 1090, None);
    view(&mut out, 1091, Some(b"voter"));
    view(&mut out, 1092, None);
    view(&mut out, 1093, None);
    out.create(1094, b"image", 1);
    let avatar =
        format!("https://cdn.discordapp.com/avatars/{OWNER}/0123456789abcdef.webp?size=64");
    out.prop_string(current().uri, avatar.as_bytes());
    view(&mut out, 1095, None);
    name(&mut out, 1096);
    out.create(1097, b"text", 1);
    out.prop_string(current().text, b"dylib.dev");
    out.put_children(1093, &[1094]);
    out.put_children(1095, &[1096, 1097]);
    out.put_children(1092, &[1093, 1095]);
    out.put_children(1091, &[1092]);
    out.put_children(1090, &[1091]);
    out
}

fn voice_tile_pill() -> Out {
    let mut out = Out::batch();
    view(
        &mut out,
        1174,
        Some(format!("tile-clip-{OWNER}").as_bytes()),
    );
    view(
        &mut out,
        1188,
        Some(format!("tile-pill-{OWNER}").as_bytes()),
    );
    name(&mut out, 1190);
    out.put_children(1188, &[1190]);
    out.put_children(1174, &[1188]);
    out
}

fn voice_prejoin_member() -> Out {
    let mut out = Out::batch();
    view(
        &mut out,
        1317,
        Some(format!("prejoin-member-{OWNER}").as_bytes()),
    );
    view(&mut out, 1318, None);
    view(&mut out, 1322, None);
    view(&mut out, 1323, None);
    name(&mut out, 1324);
    out.put_children(1323, &[1324]);
    out.put_children(1322, &[1323]);
    out.put_children(1318, &[1322]);
    out.put_children(1317, &[1318]);
    out
}

fn colored(input: Out) -> bool {
    let mut output = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let rewritten = unsafe { astral_settings_rewrite(input.bytes, input.length, &mut output) };
    input.discard();

    if rewritten != 1 {
        return false;
    }

    let bytes = unsafe { core::slice::from_raw_parts(output.bytes, output.length) };
    let found = bytes
        .windows(8)
        .any(|window| window == i64::from(ROLE_COLOR).to_le_bytes());
    unsafe { astral_wire_buffer_free(&mut output) };
    found
}

#[test]
fn finds_who_owns_poll_voter_and_voice_names() {
    astral_wire_set_name_colorizer(Some(colorizer));
    let voter = colored(poll_voter_row());
    let tile = colored(voice_tile_pill());
    let prejoin = colored(voice_prejoin_member());
    astral_wire_set_name_colorizer(None);
    let seen = SEEN.lock().expect("seen").clone();
    assert!(voter && tile && prejoin);
    assert!(
        seen.iter()
            .any(|(kind, user, _)| *kind == NAME_VOTER && *user == OWNER)
    );
    assert!(seen.iter().any(|(kind, user, within)| *kind == NAME_AVATAR
        && *user == OWNER
        && within.starts_with("tile-")));
    assert!(seen.iter().any(|(kind, user, within)| *kind == NAME_AVATAR
        && *user == OWNER
        && within.starts_with("prejoin-member-")));
}

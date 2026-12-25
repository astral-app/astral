use core::ffi::{CStr, c_char};
use std::time::Duration;

use astral_core::lua::host::{events, hooks, nodes};

use astral_core::wire::abi::{
    AstralLabelContext, AstralNodePatch, AstralPatchTarget, LABEL_AUTHOR,
};

use astral_core::wire::insert::{AstralInsertNode, INSERT_CAPACITY};
use astral_core::wire::message_menu::AstralMenuEntry;

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const CHANNEL: u64 = 100_000_000_000_000_002;
const MESSAGE: u64 = 200_000_000_000_000_001;
const PLUGIN: &str = "astral.handles";

const ADDS: &str = r##"
handles = {
	relabel = astral.ui.relabel(astral.Target.MessageAuthor, fn(node) return "new " .. node.text end),
	insert = astral.ui.insert({ "demo.row", "demo.other" }, fn() return { type = "text", text = "added" } end),
	action = astral.ui.menu_action("Added", fn() end, { menus = { "message", "server" } }),
	rewrite = astral.ui.image_rewrite("https://pictures.example/", fn(url) return url .. "?new" end),
	patch = astral.ui.patch("demo.row", fn() return { opacity = 0.5 } end),
	rule = astral.ui.patch("demo.row", { radius = 4 }),
	transform = astral.messages.transform(fn(text) return text .. "!" end),
}
"##;

fn relabels() -> bool {
    let context = AstralLabelContext {
        kind: LABEL_AUTHOR,
        message_id: MESSAGE,
        channel_id: CHANNEL,
        target_id: 0,
    };

    let mut out = [0 as c_char; 64];

    unsafe {
        hooks::astral_lua_relabel(
            &raw const context,
            c"Sol".as_ptr(),
            3,
            out.as_mut_ptr(),
            out.len(),
        ) > 0
            && CStr::from_ptr(out.as_ptr()) == c"new Sol"
    }
}

fn row() -> AstralPatchTarget {
    AstralPatchTarget {
        identifier: c"demo.row".as_ptr(),
        kind: c"view".as_ptr(),
        key: "demo.row".len(),
        message_id: 0,
        author_id: 0,
        channel_id: CHANNEL,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    }
}

fn inserts() -> bool {
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;
    let row = row();

    unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const row,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        ) > 0
    }
}

fn patches() -> bool {
    let mut patch: AstralNodePatch = unsafe { core::mem::zeroed() };
    let row = row();

    unsafe { nodes::astral_lua_patch_node(&raw const row, &raw mut patch) == 1 }
}

fn adds_a_menu_row() -> bool {
    nodes::set_menu_message(CHANNEL, MESSAGE);
    let mut entries: [AstralMenuEntry; 4] = unsafe { core::mem::zeroed() };

    unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) > 0 }
}

fn swaps_pictures() -> bool {
    let mut out = [0 as c_char; 128];

    unsafe {
        nodes::astral_lua_image_rewrite(
            c"https://pictures.example/a.png".as_ptr(),
            out.as_mut_ptr(),
            out.len(),
        ) > 0
    }
}

fn changes_text() -> bool {
    events::transform_outgoing_message("1", "create", "hi").is_some()
}

fn remove(name: &str) -> String {
    eval(
        PLUGIN,
        &format!("return tostring(handles.{name}:remove()) .. tostring(handles.{name}:remove())"),
    )
}

fn settled() {
    std::thread::sleep(Duration::from_millis(50));
}

#[test]
fn what_an_addon_added_goes_away_on_its_own_and_makes_room() {
    let root = support::work("registration-handles");
    let folder = root.join("plugins/handles");
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Handles'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['ui.insert', 'ui.message_actions', 'ui.images', 'ui.patch', 'discord.messages.send']\n"
        ),
    );
    write(&folder.join("main.lua"), ADDS);
    start_host(&root, developer_settings(&root), None);

    for (name, works) in [
        ("relabel", relabels as fn() -> bool),
        ("insert", inserts),
        ("action", adds_a_menu_row),
        ("rewrite", swaps_pictures),
        ("transform", changes_text),
    ] {
        assert!(works(), "{name}");
        assert_eq!(remove(name), "truefalse", "{name}");
        assert!(!works(), "{name}");
    }

    assert_eq!(remove("rule"), "truefalse");
    assert!(patches());
    assert_eq!(remove("patch"), "truefalse");
    assert!(!patches());
    settled();

    assert_eq!(
        eval(
            PLUGIN,
            "for _ = 1, 40 do astral.ui.image_rewrite('https://pictures.example/', fn(url) return url end):remove() end return 'room'"
        ),
        "room"
    );
    settled();

    eval(
        PLUGIN,
        "calls = 0 once = astral.ui.image_rewrite('https://pictures.example/', fn(url) calls += 1 once:remove() return url .. '?once' end) astral.ui.image_rewrite('https://pictures.example/', fn(url) return url .. '&next' end)",
    );
    assert!(swaps_pictures());
    settled();
    assert!(swaps_pictures());
    assert_eq!(eval(PLUGIN, "return calls"), "1");
    stop_host();
}

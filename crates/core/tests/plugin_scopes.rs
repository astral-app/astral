use core::ffi::{CStr, c_char};

use astral_core::lua::host::scopes::{self, Mode, Scope};
use astral_core::lua::host::{events, hooks, nodes};
use astral_core::wire::abi::{AstralLabelContext, AstralPatchTarget, LABEL_AUTHOR};
use astral_core::wire::decorate::{AstralMessageBackgroundContext, AstralMessageBackgroundStyle};
use astral_core::wire::ids::wire_set_current_channel;
use astral_core::wire::insert::{AstralInsertNode, INSERT_CAPACITY};
use astral_core::wire::message_menu::AstralMenuEntry;
use serde_json::{Value, json};

use super::support::{self, developer_settings, start_host, stop_host, write};

const SERVER: u64 = 100_000_000_000_000_001;
const CHOSEN: u64 = 100_000_000_000_000_002;
const OTHER: u64 = 100_000_000_000_000_003;
const THREAD: u64 = 100_000_000_000_000_004;
const OTHER_THREAD: u64 = 100_000_000_000_000_005;
const NEW_SERVER: u64 = 100_000_000_000_000_006;
const MESSAGE: u64 = 200_000_000_000_000_001;
const PAINTER: &str = "astral.painter";

const PAINTS: &str = r##"
astral.ui.relabel(astral.Target.MessageAuthor, fn(node) return "new " .. node.text end)
astral.ui.insert("demo.row", fn() return { type = "text", text = "added" } end)
astral.ui.message_action("Added", fn() end)
astral.ui.message_background(fn() return { color = "#123456" } end)
astral.ui.image_rewrite("https://pictures.example/", fn(url) return url .. "?new" end)
"##;

fn scope(mode: Mode) -> Scope {
    Scope {
        mode,
        guilds: vec!["10".into()],
        channels: vec!["20".into()],
    }
}

#[test]
fn only_and_except_match_a_server_or_a_channel() {
    let only = scope(Mode::Only);
    assert!(only.allows(Some("10"), Some("99")));
    assert!(only.allows(None, Some("20")));
    assert!(!only.allows(Some("11"), Some("21")));

    let except = scope(Mode::Except);
    assert!(!except.allows(Some("10"), Some("99")));
    assert!(except.allows(Some("11"), Some("21")));
}

#[test]
fn events_with_no_place_and_empty_lists_are_never_limited() {
    assert!(scope(Mode::Only).allows(None, None));

    let empty = Scope {
        mode: Mode::Only,
        ..Scope::default()
    };

    assert!(!empty.limits());
    assert!(Scope::default().allows(Some("1"), Some("2")));
}

#[test]
fn stored_scopes_keep_only_snowflakes() {
    let parsed = Scope::parse(&json!({
        "mode": "except",
        "guilds": ["10", "not-an-id", ""],
        "channels": ["20", 30],
    }));

    assert_eq!(parsed.mode, Mode::Except);
    assert_eq!(parsed.guilds, ["10"]);
    assert_eq!(parsed.channels, ["20"]);
    assert_eq!(Scope::parse(&parsed.to_json()), parsed);
}

fn receive(kind: &str, data: &Value) {
    let frame = json!({ "op": 0, "t": kind, "s": 1, "d": data }).to_string();
    events::process_gateway_message(frame.as_bytes());
}

fn relabels(channel: u64) -> bool {
    let context = AstralLabelContext {
        kind: LABEL_AUTHOR,
        message_id: MESSAGE,
        channel_id: channel,
        target_id: 0,
    };

    let mut out = [0 as c_char; 64];

    let written = unsafe {
        hooks::astral_lua_relabel(
            &raw const context,
            c"Sol".as_ptr(),
            3,
            out.as_mut_ptr(),
            out.len(),
        )
    };

    written > 0 && unsafe { CStr::from_ptr(out.as_ptr()) } == c"new Sol"
}

fn inserts(channel: u64) -> bool {
    let target = AstralPatchTarget {
        identifier: c"demo.row".as_ptr(),
        kind: c"view".as_ptr(),
        key: "demo.row".len(),
        message_id: 0,
        author_id: 0,
        channel_id: channel,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    };

    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    count > 0
}

fn adds_a_menu_row(channel: u64) -> bool {
    nodes::set_menu_message(channel, MESSAGE);
    let mut entries: [AstralMenuEntry; 4] = unsafe { core::mem::zeroed() };

    unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) > 0 }
}

fn colors_the_bubble(channel: u64) -> bool {
    let context = AstralMessageBackgroundContext {
        message_id: MESSAGE,
        user_id: SERVER,
        channel_id: channel,
    };

    let mut style = AstralMessageBackgroundStyle::default();

    unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) == 1 }
}

fn swaps_pictures(channel: u64) -> bool {
    wire_set_current_channel(channel);
    let mut out = [0 as c_char; 128];

    unsafe {
        nodes::astral_lua_image_rewrite(
            c"https://pictures.example/a.png".as_ptr(),
            out.as_mut_ptr(),
            out.len(),
        ) > 0
    }
}

fn drawn(channel: u64) -> [bool; 5] {
    [
        relabels(channel),
        inserts(channel),
        adds_a_menu_row(channel),
        colors_the_bubble(channel),
        swaps_pictures(channel),
    ]
}

fn limit(mode: Mode, guilds: &[u64], channels: &[u64]) {
    let ids = |ids: &[u64]| ids.iter().map(u64::to_string).collect();

    scopes::set(
        PAINTER,
        Scope {
            mode,
            guilds: ids(guilds),
            channels: ids(channels),
        },
    );
}

#[test]
fn a_plugin_draws_only_where_it_runs_and_a_channel_includes_its_threads() {
    let root = support::work("drawing-scope");
    let folder = root.join("plugins/painter");
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PAINTER}'\nname = 'Painter'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['ui.insert', 'ui.message_actions', 'ui.message_background', 'ui.images']\n"
        ),
    );
    write(&folder.join("main.lua"), PAINTS);
    start_host(&root, developer_settings(&root), None);
    assert_eq!(drawn(OTHER), [true; 5]);

    let thread = |id: u64, parent: u64| json!({ "id": id.to_string(), "parent_id": parent.to_string(), "guild_id": NEW_SERVER.to_string(), "type": 11 });
    receive("THREAD_CREATE", &thread(THREAD, CHOSEN));
    receive("THREAD_CREATE", &thread(OTHER_THREAD, OTHER));

    limit(Mode::Only, &[], &[CHOSEN]);
    assert_eq!(drawn(CHOSEN), [true; 5]);
    assert_eq!(drawn(THREAD), [true; 5]);
    assert_eq!(drawn(OTHER), [false; 5]);
    assert_eq!(drawn(OTHER_THREAD), [false; 5]);

    limit(Mode::Except, &[], &[CHOSEN]);
    assert_eq!(drawn(CHOSEN), [false; 5]);
    assert_eq!(drawn(THREAD), [false; 5]);
    assert_eq!(drawn(OTHER), [true; 5]);
    assert_eq!(drawn(OTHER_THREAD), [true; 5]);

    limit(Mode::Only, &[NEW_SERVER], &[]);
    assert_eq!(drawn(THREAD), [true; 5]);
    assert_eq!(drawn(OTHER), [false; 5]);
    stop_host();
}

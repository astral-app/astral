use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use astral_core::lua::host::{self as lua_host, nodes};
use astral_core::wire::abi::AstralPatchTarget;
use astral_core::wire::decorate::{AstralDecorationContext, AstralTag};
use astral_core::wire::insert::{AstralInsertNode, INSERT_CAPACITY, INSERT_NATIVE};
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const BADGES: usize = 8;

static SERIAL: Mutex<()> = Mutex::new(());

fn plugin(root: &Path, identifier: &str, permissions: &str, main: &str) {
    let folder = root.join("plugins").join(identifier);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{identifier}'\nname = '{identifier}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = [{permissions}]\n"
        ),
    );
    write(&folder.join("main.lua"), main);
}

fn answer(plugin: &str, body: &str) {
    let request = eval(
        plugin,
        "return astral.net.request({ url = 'https://example.com/' }, fn(response) heard = response end)",
    );
    lua_host::complete_network_request(
        request.parse().expect("a request"),
        &json!({ "status": 200, "ok": true, "body": body }),
    );
}

#[test]
fn answers_of_any_size_are_ready_to_use() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let root = support::work("whole-answers");
    let name = "astral.reader";
    plugin(&root, name, "'network'", "");
    on("networkRequest", |_| json!(true));
    start_host(&root, developer_settings(&root), None);

    let large: Vec<Value> = (0..20_000).map(|id| json!({ "id": id })).collect();
    answer(name, &json!(large).to_string());
    assert_eq!(
        eval(
            name,
            "local count = 0 for _, entry in ipairs(heard.json) do count += entry.id >= 0 and 1 or 0 end return count .. ' ' .. #heard.json .. ' ' .. tostring(heard.json == heard.json)"
        ),
        "20000 20000 true"
    );

    answer(name, "{\"a\":1}");
    assert_eq!(
        eval(
            name,
            "local fields = {} for field, value in pairs(heard) do fields[field] = value end return fields.json.a .. astral.json.encode(heard.json)"
        ),
        "1{\"a\":1}"
    );
    answer(name, "{\"a\":1}");
    assert_eq!(
        eval(
            name,
            "return astral.json.decode(astral.json.encode(heard)).json.a"
        ),
        "1"
    );

    for body in ["not json", "", "null"] {
        answer(name, body);
        assert_eq!(
            eval(name, "return tostring(heard.json) .. tostring(heard.other)"),
            "nilnil",
            "{body}"
        );
    }

    stop_host();
}

fn inserted(identifier: &core::ffi::CStr) -> Vec<AstralInsertNode> {
    let target = AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: c"view".as_ptr(),
        key: identifier.count_bytes(),
        message_id: 0,
        author_id: 0,
        channel_id: 0,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    };

    let mut nodes = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            nodes.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    nodes.truncate(usize::try_from(count).unwrap_or(0));
    nodes
}

#[test]
fn a_long_drawing_keeps_its_details() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let root = support::work("long-drawing");
    plugin(
        &root,
        "astral.drawing",
        "'ui.insert'",
        "astral.ui.insert('demo.canvas', fn() local points = {} for index = 1, count do points[index] = index end return { type = 'native', kind = 'markup', props = { src = 'https://example.com/a.png', ops = { { points = points, note = note } } } } end) count = 1000",
    );
    start_host(&root, developer_settings(&root), None);

    let nodes = inserted(c"demo.canvas");
    assert_eq!((nodes.len(), nodes[0].kind), (1, INSERT_NATIVE));
    let props: Value =
        serde_json::from_str(nodes[0].native_props.as_ref().expect("props").text()).expect("json");
    assert_eq!(
        props["ops"][0]["points"].as_array().map(Vec::len),
        Some(1000)
    );

    eval("astral.drawing", "note = string.rep('x', 70000)");
    assert!(inserted(c"demo.canvas")[0].native_props.is_none());
    stop_host();
}

#[test]
fn a_name_shows_the_badges_of_eight_addons() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let root = support::work("badges");

    for index in 0..=BADGES {
        plugin(
            &root,
            &format!("astral.badge{index}"),
            "",
            "astral.ui.decorate(astral.Target.MessageAuthor, fn() return { { text = 'new', color = 0xFF112233 } } end)",
        );
    }

    start_host(&root, developer_settings(&root), None);

    let context = AstralDecorationContext {
        prefix: c"message.author:".as_ptr(),
        message_id: 200_000_000_000_000_001,
        user_id: 300_000_000_000_000_001,
        channel_id: 100_000_000_000_000_001,
    };

    let mut tags = [AstralTag::zeroed(); BADGES];
    let mut count = 0;

    for _ in 0..200 {
        count =
            unsafe { nodes::astral_lua_decorate(&raw const context, tags.as_mut_ptr(), BADGES) };

        if count > 0 {
            break;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(count, BADGES);
    stop_host();
}

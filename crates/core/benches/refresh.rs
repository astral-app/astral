use std::path::Path;
use std::sync::Once;

use astral_core::lua::host::{events, nodes};
use astral_core::wire::out::AstralWireBuffer;
use serde_json::{Value, json};

#[path = "../tests/support/mod.rs"]
mod support;

const ROWS: i32 = 60;
const ADDON: &str = "better-status-indicators";
const STATUSES: [&str; 2] = ["idle", "dnd"];

fn main() {
    divan::main();
    support::stop_host();
}

fn install(root: &Path) {
    let source = support::repository()
        .join("packages/addons/plugins")
        .join(ADDON);
    let target = root.join("plugins").join(ADDON);

    for file in ["manifest.toml", "main.lua", "i18n/en-US.toml"] {
        let text = std::fs::read_to_string(source.join(file)).expect("addon file");
        support::write(&target.join(file), &text);
    }
}

fn draw() {
    let batch = support::batch::Batch::chat(ROWS);

    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            batch.0.as_ptr(),
            batch.0.len(),
            &raw mut buffer,
        );
        astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer);
    }
}

fn set_up() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let root = support::work("refresh-bench");
        install(&root);
        support::on("refreshDecorations", |_| {
            astral_core::app::refresh_decorations();
            Value::Null
        });
        support::on("refreshParts", |_| {
            astral_core::app::refresh_parts();
            Value::Null
        });
        support::start_host(&root, support::developer_settings(&root), None);
        astral_core::wire::patch::astral_wire_set_node_patcher(Some(nodes::astral_lua_patch_node));
        draw();
    });
}

fn presences() -> [String; 2] {
    STATUSES.map(|status| {
        json!({
            "op": 0,
            "t": "PRESENCE_UPDATE",
            "d": {
                "user": { "id": support::batch::FIRST_AVATAR.to_string() },
                "status": status,
                "activities": [],
            },
        })
        .to_string()
    })
}

fn presence_updates(bencher: divan::Bencher, whole_screen: bool) {
    set_up();
    let presences = presences();
    let mut turn = 0;

    bencher.bench_local(|| {
        turn += 1;
        events::process_gateway_message(presences[turn % presences.len()].as_bytes());

        if whole_screen {
            astral_core::app::refresh_decorations();
        }

        let update = astral_core::app::pending_updates();
        assert!(!update.is_empty());
        update
    });
}

#[divan::bench]
fn presence_redraws_the_screen(bencher: divan::Bencher) {
    presence_updates(bencher, true);
}

#[divan::bench]
fn presence_redraws_one_user(bencher: divan::Bencher) {
    presence_updates(bencher, false);
}

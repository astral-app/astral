use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use astral_core::wire::ids::wire_set_current_channel;
use astral_core::wire::out::AstralWireBuffer;
use astral_core::wire::properties;
use astral_core::wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};
use serde_json::{Value, json};

use super::support::batch::Batch;

use super::support::{
    self, developer_settings, eval, on, recorded, recorder, start_host, stop_host, write,
};

const WRITER: &str = "astral.writer";
const PERMISSIONS: &str = "'ui.composer', 'ui.notifications'";
const COMPOSER: i32 = 7000;
const REMOVE: u8 = 4;
const CHANNEL: u64 = 200_000_000_000_000_001;

static SERIAL: Mutex<()> = Mutex::new(());

fn push(record: &Arc<Mutex<Vec<Value>>>, value: Value) {
    record
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(value);
}

fn start(root: &Path) {
    let folder = root.join("plugins").join(WRITER);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{WRITER}'\nname = 'Writer'\nversion = '1.0'\nmain = 'main.lua'\npermissions = [{PERMISSIONS}]\n"
        ),
    );
    write(&folder.join("main.lua"), "");
    start_host(root, developer_settings(root), None);
}

fn draw(batch: &Batch) {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_settings_rewrite(batch.0.as_ptr(), batch.0.len(), &raw mut buffer);
        astral_wire_buffer_free(&raw mut buffer);
    }
}

fn composer_with(text: &str) -> Batch {
    let mut batch = Batch::default();
    batch.byte(1);
    batch.create(COMPOSER, "input", 2);
    batch.string(properties::current().accessibility_id, "composer");
    batch.string(properties::current().value, text);

    batch
}

fn without_composer() -> Batch {
    let mut batch = Batch::default();
    batch.byte(1);
    batch.byte(REMOVE);
    batch.int(1);
    batch.int(COMPOSER);

    batch
}

#[test]
fn the_chat_input_takes_and_gives_long_messages_in_any_script() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let typed = recorder::<Value>();
    let seen = typed.clone();
    on("insertComposerText", move |arguments| {
        push(&seen, arguments.clone());
        json!(true)
    });
    start(&support::work("composer-text"));

    let insert = |character: &str, count: usize| {
        eval(
            WRITER,
            &format!(
                "return tostring(pcall(astral.ui.insert_text, string.rep('{character}', {count})))"
            ),
        )
    };

    assert_eq!(insert("猫", 10_000), "true");
    assert_eq!(
        recorded(&typed)[0][0]
            .as_str()
            .map(|text| text.chars().count()),
        Some(10_000)
    );
    assert_eq!(insert("猫", 10_001), "false");
    assert_eq!(insert("😀", 5_000), "true");
    assert_eq!(insert("😀", 5_001), "false", "an emoji counts as two");
    assert_eq!(insert("", 1), "false");

    let long = "猫".repeat(4000);
    draw(&composer_with(&long));
    assert_eq!(eval(WRITER, "return astral.ui.composer_text()"), long);
    draw(&without_composer());
    stop_host();
}

#[test]
fn the_chat_inputs_channel_is_known_while_it_is_on_screen() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    start(&support::work("composer-channel"));
    let channel = || eval(WRITER, "return tostring(astral.ui.composer_channel())");

    wire_set_current_channel(CHANNEL);
    assert_eq!(channel(), "nil");
    draw(&composer_with(""));
    assert_eq!(channel(), CHANNEL.to_string());
    draw(&without_composer());
    assert_eq!(channel(), "nil");
    wire_set_current_channel(0);
    stop_host();
}

#[test]
fn long_notifications_are_shortened_between_characters() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let posted = recorder::<Value>();
    let seen = posted.clone();
    on("notify", move |arguments| {
        push(&seen, arguments.clone());
        json!(true)
    });
    start(&support::work("long-notifications"));

    eval(WRITER, "astral.ui.notify(string.rep('猫', 100), 'hi')");
    eval(
        WRITER,
        "astral.ui.notify(string.rep('é', 200), string.rep('猫', 3000))",
    );

    let posted = recorded(&posted);
    assert_eq!(posted[0][1], json!("猫".repeat(100)));
    assert_eq!(posted[1][1], json!(format!("{}…", "é".repeat(119))));
    assert_eq!(posted[1][2], json!(format!("{}…", "猫".repeat(2047))));
    stop_host();
}

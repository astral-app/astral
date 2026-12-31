use std::path::Path;
use std::time::Duration;

use astral_core::lua::host::exceptions::{
    self, Exception, Hours, Situation, State, target, target_name, winner,
};

use astral_core::lua::host::{events, ui};
use astral_core::settings::pages;
use astral_core::settings::store::AstralSettingsHandle;
use astral_core::wire::ids::wire_set_current_channel;
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const PLUGIN: &str = "astral.bubbles";
const SERVER: u64 = 100_000_000_000_000_001;
const OTHER_SERVER: u64 = 100_000_000_000_000_002;
const CHANNEL: u64 = 100_000_000_000_000_011;
const SECOND_CHANNEL: u64 = 100_000_000_000_000_012;
const OTHER_CHANNEL: u64 = 100_000_000_000_000_013;
const ATTEMPTS: usize = 300;
const POLL: Duration = Duration::from_millis(10);

const MAIN: &str = r##"
heard = {}
astral.settings.color("color", "Color", "#000000")
astral.settings.switch("shown", "Shown", true)
astral.settings.on_change("color", |value| -> table.insert(heard, value))
fn reads()
	return astral.settings.values.color .. " " .. astral.settings.get("color", "none")
end
"##;

fn placed(guilds: &[&str], channels: &[&str]) -> Exception {
    Exception::read(&json!({ "value": 1, "guilds": guilds, "channels": channels }))
}

#[test]
fn the_closest_place_wins_and_then_the_earlier_one() {
    let mut night = Exception::new(json!(2));
    night.state = Some(State::Dark);
    let list = [
        night,
        placed(&["1"], &[]),
        placed(&["1"], &[]),
        placed(&[], &["7"]),
    ];

    let at = |guild: &str, channel: &str, dark: bool| Situation {
        guild: Some(guild.to_owned()),
        channels: vec![channel.to_owned()],
        dark: Some(dark),
        ..Situation::default()
    };

    assert_eq!(winner(&list, &at("1", "7", true)), Some(3));
    assert_eq!(winner(&list, &at("1", "8", true)), Some(1));
    assert_eq!(winner(&list, &at("2", "8", true)), Some(0));
    assert_eq!(winner(&list, &at("2", "8", false)), None);
    assert_eq!(
        winner(&[Exception::new(json!(1))], &Situation::default()),
        None
    );
}

#[test]
fn every_condition_has_to_hold_and_hours_run_over_midnight() {
    let mut exception = placed(&["1"], &[]);
    exception.state = Some(State::SavingPower);
    exception.hours = Some(Hours {
        from: 22 * 60,
        to: 7 * 60,
    });

    let now = |minute: u32, saving_power: bool| Situation {
        guild: Some("1".to_owned()),
        saving_power,
        minute,
        ..Situation::default()
    };

    let list = [exception.clone()];
    assert_eq!(winner(&list, &now(23 * 60, true)), Some(0));
    assert_eq!(winner(&list, &now(6 * 60 + 59, true)), Some(0));
    assert_eq!(winner(&list, &now(7 * 60, true)), None);
    assert_eq!(winner(&list, &now(23 * 60, false)), None);
    assert_eq!(Exception::read(&exception.to_json()), exception);
    let broken = Exception::read(
        &json!({ "value": 1, "from": 5000, "to": 1, "state": "hungry", "guilds": ["x"] }),
    );
    assert_eq!(broken, Exception::new(json!(1)));
}

fn start(root: &Path) {
    start_with(root, developer_settings(root));
}

fn start_with(root: &Path, settings: *const AstralSettingsHandle) {
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Bubbles'\nversion = '1.0'\nmin_api_version = '0.2.0'\nmain = 'main.lua'\npermissions = ['ui.patch']\n"
        ),
    );
    write(&folder.join("main.lua"), MAIN);
    start_host(root, settings, None);
}

fn receive(kind: &str, data: &Value) {
    let frame = json!({ "op": 0, "t": kind, "s": 1, "d": data }).to_string();
    events::process_gateway_message(frame.as_bytes());
}

fn learn_channels() {
    for (channel, guild) in [
        (CHANNEL, SERVER),
        (SECOND_CHANNEL, SERVER),
        (OTHER_CHANNEL, OTHER_SERVER),
    ] {
        receive(
            "THREAD_CREATE",
            &json!({ "id": channel.to_string(), "parent_id": "9", "guild_id": guild.to_string(), "type": 11 }),
        );
    }
}

fn expect(code: &str, wanted: &str) {
    let mut found = String::new();

    for _ in 0..ATTEMPTS {
        found = eval(PLUGIN, code);

        if found == wanted {
            return;
        }

        std::thread::sleep(POLL);
    }

    panic!("{code} gave '{found}' instead of '{wanted}'");
}

fn listed() -> Value {
    astral_core::lua::host::plugins_json()[0].clone()
}

#[test]
fn a_color_for_one_server_follows_the_open_channel_without_the_addon_knowing() {
    let root = support::work("setting-exceptions");
    start(&root);
    learn_channels();
    ui::set_text(PLUGIN, "color", "#111111");
    let index = exceptions::add(PLUGIN, "color", json!("#111111")).expect("room for one");
    let name = target_name(index, "color");
    exceptions::change(PLUGIN, target(&name).expect("a target"), |exception| {
        exception.guilds = vec![SERVER.to_string()];
    });
    ui::set_text(PLUGIN, &name, "#222222");
    expect("return reads()", "#111111 #111111");

    wire_set_current_channel(CHANNEL);
    expect("return reads()", "#222222 #222222");
    assert_eq!(listed()["textSettings"][0]["applying"], json!(name));
    assert_eq!(listed()["textSettings"][0]["value"], json!("#111111"));
    assert_eq!(listed()["exceptions"][0]["value"], json!("#222222"));

    wire_set_current_channel(SECOND_CHANNEL);
    ui::set_text(PLUGIN, "color", "#333333");
    eval(PLUGIN, "astral.settings.set('color', '#444444')");
    expect("return reads()", "#222222 #222222");

    wire_set_current_channel(OTHER_CHANNEL);
    expect("return reads()", "#444444 #444444");
    expect("return table.concat(heard, ' ')", "#111111 #222222 #444444");
    assert!(!listed()["textSettings"][0]["applying"].is_string());

    wire_set_current_channel(CHANNEL);
    expect("return reads()", "#222222 #222222");
    exceptions::remove(PLUGIN, target(&name).expect("a target"));
    expect("return reads()", "#444444 #444444");
    assert_eq!(listed()["exceptions"], json!([]));
    wire_set_current_channel(0);
    stop_host();
}

#[test]
fn an_exception_for_dark_mode_holds_from_the_start_and_a_reset_removes_it() {
    let root = support::work("setting-exceptions-state");
    start(&root);
    exceptions::appearance_changed(false);
    let index = exceptions::add(PLUGIN, "shown", json!(false)).expect("room for one");
    let name = target_name(index, "shown");
    exceptions::change(PLUGIN, target(&name).expect("a target"), |exception| {
        exception.state = Some(State::Dark);
    });
    let shown = "return tostring(astral.settings.values.shown)";
    expect(shown, "true");
    exceptions::appearance_changed(true);
    expect(shown, "false");

    let refused = eval(
        PLUGIN,
        "return tostring(pcall(astral.settings.set, '@exceptions.shown', 'x'))",
    );
    assert!(refused.starts_with("false"), "{refused}");
    astral_core::lua::host::reset_settings(PLUGIN);
    expect(shown, "true");
    exceptions::appearance_changed(false);
    stop_host();
}

fn rows(route: &str) -> Vec<Value> {
    let page = serde_json::to_value(pages::model(route)).expect("a page");

    page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|section| section["rows"].as_array().cloned().unwrap_or_default())
        .collect()
}

fn row(route: &str, key: &str) -> Value {
    rows(route)
        .into_iter()
        .find(|row| row["key"] == key)
        .unwrap_or_else(|| panic!("no row {key} on {route}"))
}

fn press(route: &str, key: &str) -> Option<String> {
    pages::action(route, key, support::changed())
}

#[test]
fn the_settings_pages_make_change_name_and_remove_an_exception() {
    let root = support::work("setting-exceptions-pages");
    let handle = developer_settings(&root);
    start_with(&root, handle);
    on("plugins", |_| astral_core::lua::host::plugins_json());
    on("setSwitch", |arguments| {
        ui::set_switch(
            arguments[0].as_str().expect("a plugin"),
            arguments[1].as_str().expect("a key"),
            arguments[2] == json!(true),
        );
        Value::Null
    });
    on("setText", |arguments| {
        ui::set_text(
            arguments[0].as_str().expect("a plugin"),
            arguments[1].as_str().expect("a key"),
            arguments[2].as_str().expect("a text"),
        );
        Value::Null
    });
    support::configure_pages(handle, "0.0.1");
    exceptions::appearance_changed(true);

    let settings = format!("plugin-settings:{PLUGIN}");
    let list = press(&settings, "exceptions").expect("the exceptions");
    let switch = press(&list, "add.shown").expect("a new exception");
    assert_eq!(row(&switch, "setting.@0@shown")["on"], json!(false));
    assert_eq!(
        row(&list, "exception.@0@shown")["subtitle"],
        "Choose when it applies"
    );

    press(&switch, "state.dark");
    expect("return tostring(astral.settings.values.shown)", "false");
    assert_eq!(row(&settings, "setting.shown")["on"], json!(true));
    assert_eq!(press(&settings, "exception.@0@shown"), Some(switch.clone()));
    assert_eq!(
        row(&list, "exception.@0@shown")["subtitle"],
        "Applies now: In dark mode"
    );
    press(&switch, "switch.setting.@0@shown");
    expect("return tostring(astral.settings.values.shown)", "true");

    press(&switch, "switch.hours");
    press(&switch, "number.from=4");
    assert_eq!(row(&switch, "number.from")["detail"], "01:00");
    assert_eq!(row(&switch, "number.to")["detail"], "07:00");
    let picker = press(&switch, "guilds").expect("a picker");
    press(&picker, &format!("add.{SERVER}"));
    assert_eq!(rows(&picker).len(), 2, "the search and the server");
    let stored = exceptions::of(PLUGIN, "shown");
    assert_eq!(stored[0].guilds, [SERVER.to_string()]);
    assert_eq!(
        stored[0].hours,
        Some(Hours {
            from: 60,
            to: 7 * 60
        })
    );

    let color = press(&list, "add.color").expect("a new exception");
    let swatches = press(&color, "color.@0@color").expect("the colors");
    press(&swatches, "swatch.5865F2");
    assert_eq!(row(&color, "color.@0@color")["detail"], "#5865F2");
    assert_eq!(row(&settings, "color.color")["detail"], "#000000");

    assert_eq!(press(&switch, "remove").as_deref(), Some(".."));
    assert_eq!(exceptions::of(PLUGIN, "shown"), []);
    exceptions::appearance_changed(false);
    stop_host();
}

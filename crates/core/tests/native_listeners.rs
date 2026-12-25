use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::json;

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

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

fn eventually(plugin: &str, code: &str, wanted: &str) {
    let mut seen = String::new();

    for _ in 0..200 {
        seen = eval(plugin, code);

        if seen == wanted {
            return;
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(seen, wanted);
}

const NATIVE_NAMES: [(&str, u16); 12] = [
    ("Networking", 44),
    ("Networking.request", 160),
    ("Storage", 60),
    ("WebSocket", 70),
    ("Voice", 71),
    ("Database", 72),
    ("Linking", 37),
    ("Linking.openURL", 150),
    ("Browser", 13),
    ("Browser.openAuthSession", 151),
    ("@upload", 200),
    ("@http", 201),
];

const LISTENER: &str = "astral.listener";

fn call(module: u16, method: u16, text: &str) {
    use astral_core::wire::host_send::{HostValue, encode_call};

    let arguments = HostValue::List(vec![HostValue::Text(text.to_owned())]);
    astral_core::wire::host_calls::claimed(&encode_call(module, method, &arguments, &[]));
}

fn start_listener(name: &str, permissions: &str, main: &str) {
    let root = support::work(name);
    plugin(&root, LISTENER, permissions, main);
    start_host(&root, developer_settings(&root), None);
    astral_core::wire::host_names::install(
        NATIVE_NAMES
            .iter()
            .map(|(name, number)| ((*name).to_owned(), *number)),
    );
}

#[test]
fn private_native_modules_cannot_be_heard() {
    let _serial = serial();
    start_listener("private-modules", "'events.gateway'", "");

    for name in [
        "Networking",
        "Storage",
        "WebSocket",
        "Voice",
        "Database",
        "@http",
    ] {
        assert!(
            eval(
                LISTENER,
                &format!(
                    "return tostring(select(2, pcall(astral.events.tap, '{name}', fn() end)))"
                )
            )
            .contains("is withheld"),
            "{name}"
        );
    }

    for name in ["Networking.request", "networking", "@@upload"] {
        assert_eq!(
            eval(
                LISTENER,
                &format!("return tostring(pcall(astral.events.tap, '{name}', fn() end))")
            ),
            "false",
            "{name}"
        );
    }

    stop_host();
}

#[test]
fn open_native_modules_are_heard_without_logins() {
    let _serial = serial();
    start_listener("open-modules", "'events.gateway'", "");
    eval(
        LISTENER,
        "heard = {} for _, name in ipairs({ 'Linking', 'Browser' }) do astral.events.tap(name, fn(call) table.insert(heard, call) end) end",
    );
    call(13, 151, "https://a.test/?state=1");
    call(37, 150, "https://a.test/?size=5&access_token=abc");
    eventually(LISTENER, "return #heard", "1");
    assert_eq!(
        eval(
            LISTENER,
            "return heard[1].method .. ' ' .. heard[1].arguments[1]"
        ),
        "openURL https://a.test/?size=5&access_token=•••"
    );
    stop_host();
}

#[test]
fn heard_texts_say_when_they_were_shortened() {
    let _serial = serial();
    start_listener("shortened-texts", "'events.gateway'", "");
    eval(
        LISTENER,
        "heard = {} astral.events.tap('Linking', fn(call) heard = call end)",
    );
    call(37, 150, &format!("https://a.test/{}", "x".repeat(2000)));
    eventually(
        LISTENER,
        "return #(heard.arguments?[1] ?? '') .. tostring(heard.shortened)",
        "2015nil",
    );
    call(37, 150, &format!("a{}", "é".repeat(40_000)));
    eventually(
        LISTENER,
        "return #heard.arguments[1] .. tostring(heard.shortened) .. tostring(utf8.len(heard.arguments[1]))",
        "65535true32768",
    );
    stop_host();
}

#[test]
fn a_new_login_in_the_first_message_stays_with_discord() {
    let _serial = serial();
    start_listener(
        "ready-login",
        "'events.gateway'",
        "astral.events.on('gateway', fn(event) seen = tostring(event.data.auth_token) .. event.data.v event.data.v = 10 return event.data end, { 'READY' })",
    );
    let padding = "x".repeat(70_000);

    for extra in ["", padding.as_str()] {
        let message = json!({
            "op": 0,
            "s": 1,
            "t": "READY",
            "d": { "v": 9, "auth_token": "fresh", "extra": extra, "user": { "id": "1" } },
        });
        let changed =
            astral_core::lua::host::events::process_gateway_message(message.to_string().as_bytes())
                .expect("changed");
        let changed: serde_json::Value = serde_json::from_str(&changed).expect("json");
        assert_eq!(eval(LISTENER, "return seen"), "nil9");
        assert_eq!(changed["d"]["auth_token"], "fresh");
        assert_eq!(changed["d"]["v"], 10);
    }

    stop_host();
}

#[test]
fn typed_keys_are_not_events_for_addons() {
    let _serial = serial();
    start_listener("typed-keys", "'ui.patch'", "");

    for event in ["keyPress", "changeText", "submit"] {
        assert!(
            eval(
                LISTENER,
                &format!(
                    "return tostring(select(2, pcall(astral.ui.on, 'login.', '{event}', fn() end)))"
                )
            )
            .contains("carries typed text"),
            "{event}"
        );
    }

    stop_host();
}

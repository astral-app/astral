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

const GERMAN_SETTINGS: [u8; 8] = [0x62, 6, 0x0A, 4, 0x0A, 2, b'd', b'e'];
const LARGEST_WHOLE_MESSAGE: usize = 8 << 20;

fn first_message(user: &str, servers: usize) -> String {
    use astral_core::lua::host::install::encode_base64;

    format!(
        r#"{{"t": "READY", "s": 1, "op": 0, "d": {{"v": 9, "user": {{"id": "{user}", "username": "someone"}}, "guilds": ["{}"], "user_settings_proto": "{}", "connected_accounts": []}}}}"#,
        "x".repeat(servers),
        encode_base64(&GERMAN_SETTINGS)
    )
}

struct TakenIn {
    passed_on: String,
    user: String,
    locale: Option<String>,
    setting: Option<u64>,
}

fn take_in(name: &str, code: &str, user: &str, servers: usize) -> TakenIn {
    use astral_core::discord::settings_override;
    use astral_core::support::discord_locale;

    const SETTING: [u32; 3] = [6, 11, 1];

    discord_locale::remember("");
    start_listener(name, "'events.gateway', 'discord.users'", code);
    settings_override::set("astral.test", SETTING.to_vec(), 1).expect("override");
    let passed_on = astral_core::lua::host::events::process_gateway_message(
        first_message(user, servers).as_bytes(),
    )
    .expect("a changed setting");

    let taken = TakenIn {
        passed_on,
        user: astral_core::lua::host::host().current_user_id.clone(),
        locale: discord_locale::current(),
        setting: settings_override::current_varint(&SETTING),
    };

    settings_override::clear_plugin("astral.test");
    stop_host();

    taken
}

#[test]
fn the_first_message_is_changed_in_place_when_no_addon_reads_it() {
    let _serial = serial();
    let listening = "astral.events.on('gateway', fn() end, { 'READY' })";
    let user = "123456789012345678";
    let whole = take_in("ready-whole", listening, user, 1);

    for (name, servers) in [
        ("ready-in-place", 1),
        ("ready-in-place-oversized", LARGEST_WHOLE_MESSAGE),
    ] {
        let taken = take_in(name, "", user, servers);
        let parsed = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("json");
        let changed = parsed(&taken.passed_on)["d"]["user_settings_proto"].to_string();
        let original = first_message(user, servers);
        let settings = parsed(&original)["d"]["user_settings_proto"].to_string();

        assert_ne!(changed, settings);
        assert!(taken.passed_on == original.replace(&settings, &changed));
        assert_eq!(
            changed,
            parsed(&whole.passed_on)["d"]["user_settings_proto"].to_string()
        );
        assert_eq!(taken.user, user);
        assert_eq!(taken.user, whole.user);
        assert_eq!(taken.locale.as_deref(), Some("de"));
        assert_eq!(taken.locale, whole.locale);
        assert_eq!(taken.setting, Some(1));
        assert_eq!(taken.setting, whole.setting);
    }
}

#[test]
fn messages_of_the_open_chat_reach_a_shader_that_listens() {
    use astral_core::wire::backdrop::set_living;
    use astral_core::wire::ids::wire_set_current_channel;
    use astral_core::wire::shader::{Clock, Painting};

    const LIVELINESS: usize = 20;
    const TYPING: usize = 22;

    let _serial = serial();
    start_listener("chat-pulse", "'events.gateway'", "");

    let painting = Painting {
        source: String::new(),
        inputs: vec![0.0; 24],
        speed: 1.0,
        listens: true,
        wakes: true,
    };

    set_living(Vec::new(), Some(painting.clone()), 1.0);
    wire_set_current_channel(709_062_739_581_992_968);
    let mut clock = Clock::new(&painting);
    assert_eq!(clock.step(1000.0)[LIVELINESS..=TYPING], [0.0, 3600.0, 0.0]);

    for (kind, data) in [
        ("TYPING_START", json!({ "user_id": "123456789012345678" })),
        (
            "MESSAGE_CREATE",
            json!({ "author": { "id": "123456789012345679" } }),
        ),
    ] {
        let mut data = data;
        data["channel_id"] = json!("709062739581992968");
        let message = json!({ "op": 0, "s": 1, "t": kind, "d": data }).to_string();
        astral_core::lua::host::events::process_gateway_message(message.as_bytes());
    }

    assert!(clock.wait_ms(1010.0).is_some());
    let numbers = clock.step(1040.0);
    assert!(numbers[LIVELINESS] > 0.0);
    assert_eq!(numbers[TYPING], 1.0);

    set_living(Vec::new(), None, 1.0);
    wire_set_current_channel(0);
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

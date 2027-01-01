use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astral_core::lua::host::rooms::{
    Key, MESSAGES_PER_WINDOW, Order, Pace, WINDOW, leave_for_good, listed,
};
use astral_core::lua::host::sockets::{Host, Outgoing, host_event, set_host};
use astral_core::lua::host::{self as lua_host, sheet_event};
use serde_json::{Value, json};

use super::support::{developer_settings, eval, on, start_host, stop_host, work, write};

const PLUGIN: &str = "astral.room-test";

const JOIN: &str =
    "heard = {} room = astral.room.join('board', fn(event) table.insert(heard, event) end";

static SHEETS: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());
static OPENED: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static SENT: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn eventually(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();

    while !ready() {
        assert!(started.elapsed() < Duration::from_secs(5), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start() {
    let root = work("rooms");
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Board'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['rooms', 'discord.users']\nmin_api_version = '0.27.0'\n"
        ),
    );
    write(&folder.join("main.lua"), "heard = {}\n");
    on("openSheet", |arguments| {
        SHEETS
            .lock()
            .unwrap()
            .push((arguments[0].as_u64().unwrap(), arguments[1].clone()));
        json!(true)
    });
    set_host(Host {
        open: |request, url| OPENED.lock().unwrap().push((request, url.to_owned())),
        send: |_, message| {
            if let Outgoing::Text(text) = message {
                SENT.lock().unwrap().push(text);
            }
        },
    });
    start_host(&root, developer_settings(&root), None);
    lua_host::set_enabled(PLUGIN, true);
}

fn heard() -> Value {
    let list = eval(PLUGIN, "return astral.json.encode(heard)");
    serde_json::from_str(&list).unwrap_or(Value::Null)
}

fn asked() -> (u64, Value) {
    eventually("a question", || !SHEETS.lock().unwrap().is_empty());
    SHEETS.lock().unwrap().pop().unwrap()
}

fn from_server(request: u64, event: &Value) {
    let text = event.to_string();
    host_event(request, &json!({ "event": "message", "data": text }), false);
}

#[test]
fn an_invite_opens_the_same_room_only_for_the_same_plugin_and_name() {
    let key = Key::new().unwrap();
    let guest = Key::from_invite(&key.invite()).unwrap();
    let here = key.seal("one", "board");
    let there = guest.seal("one", "board");
    let sealed = here.close("a1", 7, b"hello").unwrap();

    assert_eq!(guest, key);
    assert_eq!(here.room, there.room);
    assert_eq!(here.room.len(), 32);
    assert!(!sealed.contains("hello"));
    assert_eq!(
        there.open("a1", &sealed),
        Some((Some(7), "hello".to_owned()))
    );
    assert_eq!(there.open("b2", &sealed), None);
    assert_ne!(guest.seal("two", "board").room, here.room);
    assert_eq!(guest.seal("one", "chess").open("a1", &sealed), None);
    assert_eq!(Key::from_invite("astral-room:12"), None);
    assert_eq!(Key::from_invite(&"astral-room:".repeat(9)), None);
}

#[test]
fn a_room_opens_only_after_a_yes_and_carries_sealed_messages() {
    start();
    eval(PLUGIN, &format!("{JOIN})"));
    let (sheet, spec) = asked();
    assert!(spec.to_string().contains("board"));
    assert!(OPENED.lock().unwrap().is_empty());
    sheet_event(sheet, "room.deny", "", false);
    eventually("the refusal", || {
        heard() == json!([{ "event": "close", "reason": "declined" }])
    });
    assert!(OPENED.lock().unwrap().is_empty());

    eval(PLUGIN, &format!("{JOIN})"));
    let (sheet, _) = asked();
    sheet_event(sheet, "room.allow", "", false);
    eventually("the connection", || !OPENED.lock().unwrap().is_empty());
    let (request, url) = OPENED.lock().unwrap().pop().unwrap();
    assert!(url.starts_with("wss://api.astral.llc/v1/rooms/"), "{url}");
    assert_eq!(
        eval(PLUGIN, "return astral.room.send(room, 'early')"),
        "false"
    );

    from_server(
        request,
        &json!({ "event": "welcome", "me": "a1", "members": ["b2"] }),
    );
    let opened = heard();
    let invite = opened[0]["invite"].as_str().unwrap().to_owned();
    let guest = Key::from_invite(&invite).unwrap().seal(PLUGIN, "board");
    assert!(url.ends_with(&guest.room));
    assert!(!url.contains(invite.trim_start_matches("astral-room:")));
    assert_eq!(listed(PLUGIN)[0].members, 2);

    let hello = guest.close("b2", now_ms(), b"hi").unwrap();
    from_server(
        request,
        &json!({ "event": "message", "from": "c3", "data": hello }),
    );
    from_server(
        request,
        &json!({ "event": "message", "from": "b2", "data": hello }),
    );
    from_server(request, &json!({ "event": "left", "member": "b2" }));
    assert_eq!(
        heard().as_array().unwrap()[1..],
        [
            json!({ "event": "message", "from": "b2", "data": "hi" }),
            json!({ "event": "left", "member": "b2" }),
        ]
    );
    assert_eq!(eval(PLUGIN, "return #astral.room.members(room)"), "1");

    assert_eq!(
        eval(PLUGIN, "return astral.room.send(room, 'move')"),
        "true"
    );
    let sent = SENT.lock().unwrap().pop().unwrap();
    assert_eq!(
        guest.open("a1", &sent).map(|(_, text)| text).as_deref(),
        Some("move")
    );

    host_event(
        request,
        &json!({ "event": "error", "data": "HTTP error: 409 Conflict" }),
        true,
    );
    assert_eq!(
        heard().as_array().unwrap().last(),
        Some(&json!({ "event": "close", "reason": "full" }))
    );
    assert!(listed(PLUGIN).is_empty());

    let rejoin = format!("{JOIN}, '{invite}')");
    eval(PLUGIN, &rejoin);
    eventually("the way back without a question", || {
        !OPENED.lock().unwrap().is_empty()
    });
    assert!(SHEETS.lock().unwrap().is_empty());
    let (request, _) = OPENED.lock().unwrap().pop().unwrap();
    from_server(
        request,
        &json!({ "event": "welcome", "me": "a1", "members": [] }),
    );

    leave_for_good(request);
    host_event(request, &json!({ "event": "close" }), true);
    eval(PLUGIN, &rejoin);
    asked();
    assert!(OPENED.lock().unwrap().is_empty());
    stop_host();
}

#[test]
fn a_message_passed_on_twice_late_or_out_of_order_is_refused() {
    const DAY_MS: u64 = 24 * 60 * 60 * 1000;
    let now = 10 * DAY_MS;
    let mut order = Order::default();

    assert!(order.accepts("a1", Some(now), now));
    assert!(!order.accepts("a1", Some(now), now));
    assert!(order.accepts("a1", Some(now + 2), now));
    assert!(!order.accepts("a1", Some(now + 1), now));
    assert!(!order.accepts("a1", None, now));
    assert!(!order.accepts("b2", Some(now - 2 * DAY_MS), now));
    assert!(order.accepts("an older astral", None, now));
    assert!(order.accepts("an older astral", None, now));
}

#[test]
fn a_phone_never_sends_more_than_the_limit_in_any_ten_seconds() {
    let start = Instant::now();
    let mut pace = Pace::default();
    let late = WINDOW - Duration::from_millis(1);

    for _ in 0..MESSAGES_PER_WINDOW {
        assert!(pace.may_send(start + late));
    }

    assert!(!pace.may_send(start + WINDOW));
    assert!(pace.may_send(start + late + WINDOW));
}

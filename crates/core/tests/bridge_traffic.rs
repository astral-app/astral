use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use astral_core::app::bridge_traffic::{self, Carrier, DISPATCH_HEAD, Delivery, Outgoing};
use astral_core::app::guest_event::{Remaining, observe_of};
use astral_core::network::host_requests::parse;
use astral_core::wire::{host_log, host_names};
use serde_json::{Value, json};

use crate::support::{developer_settings, eval, on, start_host, stop_host, work, write};

const GUEST: u64 = 7;
const OTHER_GUEST: u64 = 8;
const PLUGIN: &str = "astral.traffic";
const PROFILE: &str = "https://discord.com/api/v9/users/1/profile";
const GATEWAY: &str = "wss://gateway.discord.gg/?v=9&encoding=json";
const PATIENCE: Duration = Duration::from_secs(10);
const NETWORKING: u16 = 40;
const SOCKETS: u16 = 41;
const REQUEST: u16 = 50;
const CANCEL: u16 = 51;
const SOCKET_ADOPT: u16 = 53;
const SEND_TEXT: u16 = 54;
const SOCKET_CLOSE: u16 = 55;
const REPLY: u16 = 56;
const MESSAGE: u16 = 57;

const NAMES: [(&str, u16); 17] = [
    ("id", 1),
    ("method", 2),
    ("url", 3),
    ("headers", 4),
    ("status", 5),
    ("event", 6),
    ("origin", 7),
    ("Networking", NETWORKING),
    ("WebSocket", SOCKETS),
    ("Networking.request", REQUEST),
    ("Networking.cancel", CANCEL),
    ("WebSocket.open", 52),
    ("WebSocket.adopt", SOCKET_ADOPT),
    ("WebSocket.sendText", SEND_TEXT),
    ("WebSocket.close", SOCKET_CLOSE),
    ("@http", REPLY),
    ("@ws", MESSAGE),
];

const MAIN: &str = r#"
runs = 0
astral.net.intercept({
	path = "/profile$",
	request = fn(request)
		runs += 1
		login = tostring(request.headers.authorization) .. tostring(request.headers.cookie)
		if answer then return answer end
		return { headers = { ["x-astral"] = "1" } }
	end,
	response = fn(request, response)
		replies = (replies or 0) + 1
		return { status = 201, body = response.body .. "+" }
	end,
})
"#;

const LISTENING: &str = r#"
heard = 0
astral.events.on("gateway", fn(event)
	heard += 1
	event.data.tagged = event.data.number
	return event.data
end, { "TYPING_START" })
astral.events.on("gateway.send", fn(frame)
	if frame.data.status == "secret" then return false end
	return { status = "idle" }
end, { "3" })
return ""
"#;

static CALLS: Mutex<Vec<(u64, Vec<u8>)>> = Mutex::new(Vec::new());
static EVENTS: Mutex<Vec<Delivery>> = Mutex::new(Vec::new());
static TURN: Mutex<()> = Mutex::new(());

fn held<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn eventually<T>(mut look: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();

    loop {
        if let Some(found) = look() {
            return found;
        }

        assert!(started.elapsed() < PATIENCE, "nothing came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn next_call() -> Vec<u8> {
    eventually(|| {
        let mut calls = held(&CALLS);
        (!calls.is_empty()).then(|| calls.remove(0).1)
    })
}

fn next_event() -> Vec<u8> {
    eventually(|| {
        let mut events = held(&EVENTS);
        (!events.is_empty()).then(|| events.remove(0).frame.clone())
    })
}

fn start(name: &str, code: &str) -> MutexGuard<'static, ()> {
    let turn = held(&TURN);
    let root = work(name);
    let folder = root.join("plugins").join("traffic");
    write(
        &folder.join("manifest.toml"),
        "id = 'astral.traffic'\nname = 'traffic'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['net.discord', 'events.gateway', 'gateway.send', 'discord.api']\n",
    );
    write(&folder.join("main.lua"), code);
    install_names(&NAMES);
    held(&CALLS).clear();
    held(&EVENTS).clear();
    start_host(&root, developer_settings(&root), None);
    bridge_traffic::guest_gone(GUEST);
    bridge_traffic::guest_gone(OTHER_GUEST);
    bridge_traffic::set_carrier(Carrier {
        call: |guest, frame| {
            held(&CALLS).push((guest, frame.to_vec()));
            true
        },
        event: |delivery| {
            held(&EVENTS).push(delivery);
            true
        },
    });

    turn
}

fn install_names(names: &[(&str, u16)]) {
    host_names::install(
        names
            .iter()
            .map(|(name, number)| ((*name).to_owned(), *number)),
    );
}

fn int(value: i32) -> Vec<u8> {
    [vec![3], value.to_le_bytes().to_vec()].concat()
}

fn bare_text(value: &str) -> Vec<u8> {
    [
        (value.len() as u32).to_le_bytes().to_vec(),
        value.as_bytes().to_vec(),
    ]
    .concat()
}

fn text(value: &str) -> Vec<u8> {
    [vec![6], bare_text(value)].concat()
}

fn pairs(headers: &[(&str, &str)]) -> Vec<u8> {
    let mut out = [vec![7], (headers.len() as u32).to_le_bytes().to_vec()].concat();

    for (name, value) in headers {
        out.extend([vec![7, 2, 0, 0, 0], text(name), text(value)].concat());
    }

    out
}

fn named_headers(headers: &[(&str, &str)]) -> Vec<u8> {
    let mut out = [vec![10], (headers.len() as u32).to_le_bytes().to_vec()].concat();

    for (name, value) in headers {
        out.extend([bare_text(name), text(value)].concat());
    }

    out
}

fn frame(kind: u8, module: u16, number: u16, fields: &[(u16, Vec<u8>)], body: &[u8]) -> Vec<u8> {
    let mut arguments = [vec![8], (fields.len() as u32).to_le_bytes().to_vec()].concat();

    for (key, value) in fields {
        arguments.extend_from_slice(&key.to_le_bytes());
        arguments.extend_from_slice(value);
    }

    [
        vec![kind, 0],
        module.to_le_bytes().to_vec(),
        number.to_le_bytes().to_vec(),
        vec![0; 6],
        (arguments.len() as u32).to_le_bytes().to_vec(),
        arguments,
        body.to_vec(),
    ]
    .concat()
}

fn request(id: i32, method: &str, url: &str, body: &[u8]) -> Vec<u8> {
    frame(
        1,
        NETWORKING,
        REQUEST,
        &[
            (1, int(id)),
            (2, text(method)),
            (3, text(url)),
            (
                4,
                pairs(&[
                    ("Authorization", "login"),
                    ("cookie", "crumb"),
                    ("content-type", "application/json"),
                    ("x-super-properties", "kept"),
                ]),
            ),
        ],
        body,
    )
}

fn reply(id: i32, status: i32, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    frame(
        3,
        0,
        REPLY,
        &[
            (1, int(id)),
            (5, int(status)),
            (4, named_headers(headers)),
            (90, text("kept")),
        ],
        body,
    )
}

fn socket_call(number: u16, id: i32, url: Option<&str>, body: &str) -> Vec<u8> {
    let mut fields = vec![(1, int(id))];
    fields.extend(url.map(|url| (3, text(url))));

    frame(1, SOCKETS, number, &fields, body.as_bytes())
}

fn message(id: i32, kind: &str, body: &str) -> Vec<u8> {
    frame(
        3,
        0,
        MESSAGE,
        &[(1, int(id)), (6, text(kind)), (91, int(12))],
        body.as_bytes(),
    )
}

fn batched(frames: &[&[u8]]) -> Vec<u8> {
    let mut out = [vec![4], vec![0; 15]].concat();

    for frame in frames {
        out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
        out.extend_from_slice(frame);
    }

    out
}

fn typing(number: i64) -> String {
    json!({"t": "TYPING_START", "s": number, "op": 0, "d": {"number": number}}).to_string()
}

fn body_of(frame: &[u8]) -> &[u8] {
    let length = u32::from_le_bytes(frame[12..16].try_into().unwrap()) as usize;

    &frame[16 + length..]
}

fn json_of(frame: &[u8]) -> Value {
    serde_json::from_slice(body_of(frame)).expect("a message")
}

fn arguments(frame: &[u8]) -> Value {
    host_log::event_arguments(frame)
        .expect("an event")
        .arguments
}

fn seen(code: &str) -> String {
    eval(PLUGIN, &format!("return tostring({code})"))
}

#[test]
fn a_request_and_its_reply_are_changed_once() {
    let _turn = start("bridge-request", MAIN);
    let sent = request(1, "GET", PROFILE, b"");
    assert_eq!(bridge_traffic::outgoing(GUEST, &sent), Outgoing::Taken);

    let forwarded = parse(&next_call()).expect("a request");
    let header = |wanted: &str| {
        forwarded
            .headers
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(header("x-astral"), Some("1"));
    assert_eq!(header("authorization"), Some("login"));
    assert_eq!(header("cookie"), Some("crumb"));
    assert_eq!(seen("login"), "nilnil");

    assert!(bridge_traffic::already_handled("GET", PROFILE));
    assert!(!bridge_traffic::already_handled("GET", PROFILE));

    let answer = reply(
        1,
        200,
        &[("content-length", "3"), ("content-type", "text/plain")],
        b"old",
    );
    assert_eq!(observe_of(OTHER_GUEST, &answer), Remaining::Everything);
    assert_eq!(observe_of(GUEST, &answer), Remaining::Nothing);

    let changed = next_event();
    assert_eq!(body_of(&changed), b"old+");
    let described = arguments(&changed).to_string();
    assert!(described.contains("201"));
    assert!(described.contains("text/plain"));
    assert!(described.contains("kept"));
    assert!(!described.contains("content-length"));

    assert_eq!(observe_of(GUEST, &answer), Remaining::Everything);
    assert_eq!(seen("runs .. replies"), "11");
    stop_host();
}

#[test]
fn an_addon_answers_without_discord() {
    let _turn = start("bridge-answer", MAIN);
    eval(
        PLUGIN,
        "answer = { status = 418, body = 'tea', headers = { ['X-Pot'] = 'yes' } } return ''",
    );
    let sent = request(2, "GET", PROFILE, b"");
    assert_eq!(bridge_traffic::outgoing(GUEST, &sent), Outgoing::Taken);

    let answer = next_event();
    assert_eq!(body_of(&answer), b"tea");
    assert!(arguments(&answer).to_string().contains("418"));
    assert!(arguments(&answer).to_string().contains("x-pot"));
    assert!(held(&CALLS).is_empty());
    stop_host();
}

#[test]
fn telemetry_is_answered_with_nothing() {
    let _turn = start("bridge-telemetry", "");
    let sent = request(3, "POST", "https://discord.com/api/v9/science", b"{}");
    assert_eq!(bridge_traffic::outgoing(GUEST, &sent), Outgoing::Taken);

    let answer = next_event();
    assert!(arguments(&answer).to_string().contains("204"));
    assert!(body_of(&answer).is_empty());
    assert!(held(&CALLS).is_empty());
    stop_host();
}

#[test]
fn what_nobody_needs_or_astral_cannot_read_passes() {
    let _turn = start("bridge-unread", MAIN);
    let elsewhere = request(4, "GET", "https://discord.com/api/v9/gateway", b"");
    assert_eq!(bridge_traffic::outgoing(GUEST, &elsewhere), Outgoing::Pass);

    let sent = request(4, "GET", PROFILE, b"");

    for length in 0..sent.len() {
        assert_eq!(
            bridge_traffic::outgoing(GUEST, &sent[..length]),
            Outgoing::Pass
        );
    }

    let other_method = frame(1, NETWORKING, 99, &[(1, int(4)), (2, text("GET"))], b"");
    assert_eq!(
        bridge_traffic::outgoing(GUEST, &other_method),
        Outgoing::Pass
    );
    assert!(!bridge_traffic::wants_dispatch(
        &reply(4, 200, &[], b"")[..DISPATCH_HEAD]
    ));

    bridge_traffic::outgoing(GUEST, &sent);
    next_call();
    let answer = reply(4, 200, &[], b"");
    assert!(bridge_traffic::wants_dispatch(&answer[..DISPATCH_HEAD]));
    assert!(!bridge_traffic::wants_dispatch(&[0, 0, 0, 0, 1, 1]));

    for length in 0..answer.len() {
        assert_eq!(
            observe_of(GUEST, &answer[..length]),
            Remaining::Everything,
            "{length}"
        );
    }

    stop_host();
}

#[test]
fn a_cancelled_request_is_forgotten() {
    let _turn = start("bridge-cancel", MAIN);
    let sent = request(5, "GET", PROFILE, b"");
    bridge_traffic::outgoing(GUEST, &sent);
    next_call();
    let cancel = frame(1, NETWORKING, CANCEL, &[(1, int(5))], b"");
    assert_eq!(bridge_traffic::outgoing(GUEST, &cancel), Outgoing::Pass);
    assert_eq!(
        observe_of(GUEST, &reply(5, 200, &[], b"")),
        Remaining::Everything
    );
    stop_host();
}

#[test]
fn gateway_messages_stay_in_order_and_are_heard_once() {
    let _turn = start("bridge-gateway", LISTENING);
    let adopt = socket_call(SOCKET_ADOPT, 9, Some(GATEWAY), "");
    assert_eq!(bridge_traffic::outgoing(GUEST, &adopt), Outgoing::Pass);

    let several: Vec<Vec<u8>> = (0..20)
        .map(|number| message(9, "text", &typing(number)))
        .collect();
    let view = vec![0, 0, 0, 0, 1, 1, 0, 0];
    let mut frames: Vec<&[u8]> = several.iter().map(Vec::as_slice).collect();
    frames.insert(3, &view);
    let Remaining::Only(left) = observe_of(GUEST, &batched(&frames)) else {
        panic!("only the messages are taken");
    };
    assert_eq!(left, batched(&[&view]));
    assert_eq!(
        observe_of(GUEST, &message(9, "close", "")),
        Remaining::Nothing
    );

    for number in 0..20 {
        let delivered = next_event();
        assert_eq!(json_of(&delivered)["d"]["tagged"], number);
        assert!(arguments(&delivered).to_string().contains("12"));
    }

    assert!(arguments(&next_event()).to_string().contains("close"));
    assert_eq!(seen("heard"), "20");
    assert!(!bridge_traffic::dispatch_gateway(&typing(1)));
    stop_host();
}

#[test]
fn an_addon_changes_drops_and_sends_gateway_messages() {
    let _turn = start("bridge-gateway-send", LISTENING);
    let adopt = socket_call(SOCKET_ADOPT, 10, Some(GATEWAY), "");
    bridge_traffic::outgoing(GUEST, &adopt);

    let presence = |status: &str| {
        let sent = json!({"op": 3, "d": {"status": status, "afk": false}}).to_string();
        bridge_traffic::outgoing(GUEST, &socket_call(SEND_TEXT, 10, None, &sent))
    };

    let Outgoing::Changed(changed) = presence("online") else {
        panic!("the presence was not changed");
    };
    assert_eq!(json_of(&changed)["d"]["status"], "idle");
    assert_eq!(presence("secret"), Outgoing::Taken);

    assert!(bridge_traffic::send_gateway(r#"{"op":1,"d":4}"#));
    let sent = next_call();
    assert_eq!(json_of(&sent), json!({"op": 1, "d": 4}));
    assert_eq!(sent[..6], changed[..6]);

    assert!(bridge_traffic::dispatch_gateway(&typing(5)));
    let local = next_event();
    assert_eq!(json_of(&local)["d"]["tagged"], 5);
    assert!(arguments(&local).to_string().contains("text"));
    assert_eq!(seen("heard"), "1");

    let close = socket_call(SOCKET_CLOSE, 10, None, "");
    assert_eq!(bridge_traffic::outgoing(GUEST, &close), Outgoing::Pass);
    assert!(!bridge_traffic::send_gateway(r#"{"op":1,"d":4}"#));
    stop_host();
}

#[test]
fn a_gateway_nobody_listens_to_is_not_read() {
    let _turn = start("bridge-gateway-idle", "");
    let adopt = socket_call(SOCKET_ADOPT, 11, Some(GATEWAY), "");
    bridge_traffic::outgoing(GUEST, &adopt);
    let heard = message(11, "text", &typing(1));
    assert!(!bridge_traffic::wants_dispatch(&heard[..DISPATCH_HEAD]));
    assert_eq!(observe_of(GUEST, &heard), Remaining::Everything);
    stop_host();
}

#[test]
fn a_voice_call_is_left_alone_until_an_addon_reads_it() {
    let voice = "wss://frankfurt.discord.media/?v=9";
    let speaking = r#"{"op":5,"d":{"speaking":1}}"#;
    let heard = message(11, "text", speaking);

    let turn = start("bridge-voice-idle", "");
    bridge_traffic::outgoing(GUEST, &socket_call(SOCKET_ADOPT, 11, Some(voice), ""));
    assert!(!bridge_traffic::wants_dispatch(&heard[..DISPATCH_HEAD]));
    assert_eq!(observe_of(GUEST, &heard), Remaining::Everything);
    stop_host();
    drop(turn);

    let _turn = start(
        "bridge-voice",
        r#"astral.events.on("voice_gateway.receive", fn(frame)
	return { speaking = 7 }
end)"#,
    );
    bridge_traffic::outgoing(GUEST, &socket_call(SOCKET_ADOPT, 11, Some(voice), ""));
    assert_eq!(observe_of(GUEST, &heard), Remaining::Nothing);
    assert_eq!(json_of(&next_event())["d"]["speaking"], 7);
    stop_host();
}

#[test]
fn an_addons_own_request_is_signed_and_never_reaches_phoenix() {
    let _turn = start("bridge-own", MAIN);
    let completed = crate::support::recorder::<u64>();
    let record = completed.clone();
    on("discordRequest", move |arguments| {
        record
            .lock()
            .unwrap()
            .push(arguments[0].as_u64().unwrap_or_default());
        Value::Null
    });
    bridge_traffic::outgoing(
        GUEST,
        &request(12, "GET", "https://discord.com/api/v9/gateway", b""),
    );
    eval(
        PLUGIN,
        "astral.discord.request({ method = 'POST', path = '/users/1/note', body = { a = 1 } }, fn(response) done = response.status .. response.body end) return ''",
    );
    let asked = crate::support::recorded(&completed)[0];
    bridge_traffic::send_discord_request(asked, "POST", "/users/1/note", r#"{"a":1}"#);

    let sent = next_call();
    let read = parse(&sent).expect("a request");
    assert_eq!(read.url, "https://discord.com/api/v9/users/1/note");
    assert_eq!(read.method, "POST");
    assert_eq!(read.body, br#"{"a":1}"#);
    assert_eq!(
        read.headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        [
            ("authorization", "login"),
            ("cookie", "crumb"),
            ("x-super-properties", "kept"),
            ("content-type", "application/json"),
        ]
    );

    let id = i32::from_le_bytes(sent[24..28].try_into().unwrap());
    assert_ne!(id, 12);
    assert_eq!(
        observe_of(GUEST, &reply(id, 200, &[], b"yes")),
        Remaining::Nothing
    );
    eventually(|| (seen("done") == "200yes").then_some(()));
    assert!(held(&EVENTS).is_empty());
    stop_host();
}

#[test]
fn traffic_is_known_by_its_looks_before_the_names_are_read() {
    let _turn = start("bridge-nameless", MAIN);
    let without_adopt: Vec<(&str, u16)> = NAMES
        .into_iter()
        .filter(|(name, _)| *name != "WebSocket.adopt")
        .collect();
    install_names(&without_adopt);
    let sent = request(13, "GET", PROFILE, b"");
    assert_eq!(bridge_traffic::outgoing(GUEST, &sent), Outgoing::Taken);
    next_call();
    assert_eq!(
        observe_of(GUEST, &reply(13, 200, &[], b"old")),
        Remaining::Nothing
    );
    assert_eq!(body_of(&next_event()), b"old+");

    eval(PLUGIN, LISTENING);
    let open = socket_call(SOCKET_ADOPT, 14, Some(GATEWAY), "");
    assert_eq!(bridge_traffic::outgoing(GUEST, &open), Outgoing::Pass);
    assert_eq!(
        observe_of(GUEST, &message(14, "text", &typing(2))),
        Remaining::Nothing
    );
    assert_eq!(json_of(&next_event())["d"]["tagged"], 2);
    stop_host();
}

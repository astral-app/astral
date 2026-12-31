use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::lua::host::http::{self, HttpRequest};
use astral_core::lua::host::{self as lua_host};
use serde_json::{Value, json};

use super::support::{
    self, developer_settings, eval, on, recorded, recorder, start_host, stop_host, write,
};

const PLUGIN: &str = "astral.waiting";
const POLL: Duration = Duration::from_millis(10);
const ATTEMPTS: usize = 300;
const HOLD_LIMIT: Duration = Duration::from_secs(600);
const CHANNEL: &str = "100000000000000002";

static ONE_HOST: Mutex<()> = Mutex::new(());

const MAIN: &str = "
answer, previews, late = nil, 0, 0
local fn wait_for_answer()
	astral.await(fn(done) answer = done end)
end
astral.messages.hook({ required = REQUIRED, send = fn(message, context)
	if message.content == 'plain' then return nil end
	if message.content == 'broken' then error('broken at once') end
	if context.preview then previews += 1 end
	local verdict = astral.await(fn(done) answer = done end)
	if context.preview then previews += 100 end
	late += 1
	if verdict == 'fail' then error('secret broke') end
	if verdict == 'cancel' then context:cancel() return nil end
	if verdict == 'again' then
		astral.sleep(1)
		verdict = true
	end
	message.content ..= '!'
	return verdict and message
end })
astral.net.intercept({ path = '/expiring$', request = fn(request)
	wait_for_answer()
	return { body = 'first' }
end, expired = fn(request)
	expiries = (expiries or 0) + 1
	return expiries == 1 and astral.net.HOLD or { body = 'expired' }
end })
astral.net.intercept({ path = '/expiring$', request = fn(request)
	return { body = request.body .. ' second' }
end })
";

fn start(name: &str, required: bool) -> MutexGuard<'static, ()> {
    let turn = ONE_HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let root = support::work(name);
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Waiting'\nversion = '1.0'\nmin_api_version = '0.36.0'\nmain = 'main.lua'\npermissions = ['net.discord', 'messages.local']\n"
        ),
    );
    write(
        &folder.join("main.lua"),
        &MAIN.replace("REQUIRED", &required.to_string()),
    );
    start_from(&root);

    turn
}

fn start_from(root: &Path) {
    start_host(root, developer_settings(root), None);
}

fn eventually(what: &str, is_true: impl Fn() -> bool) {
    for _ in 0..ATTEMPTS {
        if is_true() {
            return;
        }

        std::thread::sleep(POLL);
    }

    panic!("{what} did not happen");
}

fn request(path: &str, body: &str) -> (Option<i64>, String) {
    let mut request = HttpRequest {
        method: "POST".into(),
        url: format!("https://discord.com{path}"),
        path: path.into(),
        body: body.as_bytes().to_vec(),
        ..HttpRequest::default()
    };

    let response = http::intercept_request(&mut request).response;

    (
        response.map(|response| response.status),
        String::from_utf8(request.body).expect("text"),
    )
}

fn send(content: &str) -> (Option<i64>, Value) {
    let (status, body) = request(
        &format!("/api/v9/channels/{CHANNEL}/messages"),
        &json!({ "content": content, "nonce": "7" }).to_string(),
    );
    let sent: Value = serde_json::from_str(&body).expect("a message");

    (status, sent["content"].clone())
}

fn is_waiting() -> bool {
    eval(PLUGIN, "return tostring(answer != nil)") == "true"
}

fn send_while(content: &str, act: impl FnOnce() + Send + 'static) -> (Option<i64>, Value) {
    let acting = std::thread::spawn(move || {
        eventually("the hook waits", is_waiting);
        act();
    });
    let sent = send(content);
    acting.join().expect("the answer");

    sent
}

fn answer(verdict: &'static str) -> impl FnOnce() + Send + 'static {
    move || {
        eval(
            PLUGIN,
            &format!("local done = answer answer = nil done({verdict}) done({verdict})"),
        );
    }
}

#[test]
fn a_message_waits_for_what_its_hook_returns() {
    let _turn = start("waiting-answers", false);

    assert_eq!(send("plain"), (None, json!("plain")));
    assert_eq!(send_while("hi", answer("true")), (None, json!("hi!")));
    assert_eq!(send_while("hi", answer("'again'")), (None, json!("hi!")));
    assert_eq!(send_while("hi", answer("false")).0, Some(200));
    assert_eq!(send_while("hi", answer("'cancel'")).0, Some(200));
    assert_eq!(eval(PLUGIN, "return tostring(late)"), "4");
    assert_eq!(http::requests_in_hand(), 0);
    stop_host();
}

#[test]
fn a_preview_never_waits() {
    let _turn = start("waiting-preview", false);

    let preview = |text: &str| {
        eval(
            PLUGIN,
            &format!("return tostring(astral.messages.preview('{text}', '{CHANNEL}'))"),
        )
    };

    assert_eq!(preview("hi"), "hi");
    assert_eq!(preview("hi"), "hi");
    assert_eq!(
        eval(PLUGIN, "return previews .. ' ' .. tostring(answer)"),
        "2 nil"
    );
    stop_host();
}

#[test]
fn a_message_leaves_when_its_addon_is_switched_off() {
    let _turn = start("waiting-off", true);

    assert_eq!(
        send_while("hi", || {
            lua_host::set_enabled(PLUGIN, false);
        }),
        (None, json!("hi"))
    );
    assert_eq!(http::requests_in_hand(), 0);
    stop_host();
}

#[test]
fn a_hook_that_fails_after_waiting_ends_the_wait() {
    let _turn = start("waiting-failure", false);

    assert_eq!(send_while("hi", answer("'fail'")), (None, json!("hi")));
    assert_eq!(http::requests_in_hand(), 0);
    assert_eq!(send("hi"), (None, json!("hi")), "the addon was stopped");
    stop_host();
}

#[test]
fn a_required_hook_that_fails_after_waiting_keeps_the_message() {
    let sheets = recorder::<u64>();
    let opened = sheets.clone();
    let turn = start("waiting-required", true);
    on("openSheet", move |arguments| {
        opened
            .lock()
            .expect("sheets")
            .push(arguments[0].as_u64().unwrap_or(0));
        json!(true)
    });

    let (status, _) = send_while("hi", move || {
        answer("'fail'")();
        eventually("the question opens", || !recorded(&sheets).is_empty());
        lua_host::sheet_event(recorded(&sheets)[0], "required.keep", "", false);
    });

    assert_eq!(status, Some(400));
    stop_host();
    drop(turn);
}

#[test]
fn an_unanswered_wait_ends_once() {
    let _turn = start("waiting-limit", false);
    http::set_hold_limit(POLL);
    let sent = send("hi");
    let expired = request("/api/v9/expiring", "asked");
    http::set_hold_limit(HOLD_LIMIT);

    assert_eq!(sent, (None, json!("hi")));
    assert_eq!(expired, (None, "expired second".to_owned()));
    assert_eq!(http::requests_in_hand(), 0);
    answer("true")();
    assert_eq!(http::requests_in_hand(), 0);
    assert_eq!(send("plain"), (None, json!("plain")));
    stop_host();
}

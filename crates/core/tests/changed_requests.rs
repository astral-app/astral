use crate::host_requests::frame;
use crate::support;

use astral_core::app::exchange::{Decision, EVERY_STAGE, begin_request, finish_response};
use astral_core::app::intercept_host_request;
use astral_core::lua::host::http::{HttpRequest, HttpResponse, MAXIMUM_HTTP_BODY};
use astral_core::lua::host::outgoing::process_outgoing_gateway;
use astral_core::network::host_requests::parse;
use serde_json::{Value, json};
use support::{developer_settings, eval, start_host, stop_host, write};

const SENT_TO: &str = "https://discord.com/api/v9/users/1/profile";

const MAIN: &str = r#"
local answer = {}
local seen = {}

function change(changes) answer = changes return true end
function saw_login() return seen.authorization ~= nil end

astral.net.intercept({
	path = "/profile$",
	request = fn(request)
		seen = request.headers
		asked = request.id
		return answer
	end,
	response = fn(request)
		answered = request.id
	end,
})

astral.net.intercept({
	path = "/profile$",
	response = fn(request)
		watched = request.id
	end,
})
"#;

fn request() -> HttpRequest {
    HttpRequest {
        method: "GET".to_owned(),
        url: SENT_TO.to_owned(),
        path: "/api/v9/users/1/profile".to_owned(),
        headers: [
            ("Authorization", "login"),
            ("cookie", "crumb"),
            ("x-kept", "yes"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .to_vec(),
        body: Vec::new(),
        ..HttpRequest::default()
    }
}

fn changed(changes: &str) -> HttpRequest {
    eval("astral.changes", &format!("return change({changes})"));

    match begin_request(request(), EVERY_STAGE) {
        Decision::Forward {
            request: Some(request),
            ..
        } => request,
        _ => panic!("{changes} was not forwarded"),
    }
}

fn login(request: &HttpRequest) -> Vec<&str> {
    request
        .headers
        .iter()
        .filter(|(name, _)| {
            ["authorization", "cookie"].contains(&name.to_ascii_lowercase().as_str())
        })
        .map(|(_, value)| value.as_str())
        .collect()
}

fn start(name: &str) {
    let root = support::work(name);
    let folder = root.join("plugins").join("changes");
    write(
        &folder.join("manifest.toml"),
        "id = 'astral.changes'\nname = 'changes'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['net.discord', 'gateway.send']\n",
    );
    write(&folder.join("main.lua"), MAIN);
    start_host(&root, developer_settings(&root), None);
}

#[test]
fn answers_are_only_held_back_when_an_addon_reads_them() {
    start("answers-read");

    eval(
        "astral.changes",
        "astral.net.intercept({ path = '/sent$', request = fn() return { headers = { ['x-kept'] = 'no' } } end }) return true",
    );

    let exchange_of = |path: &str| match begin_request(
        HttpRequest {
            url: format!("https://discord.com{path}"),
            path: path.to_owned(),
            ..request()
        },
        EVERY_STAGE,
    ) {
        Decision::Forward { request, exchange } => (request.is_some(), exchange.is_some()),
        _ => panic!("{path} was not forwarded"),
    };

    assert_eq!(exchange_of("/api/v9/sent"), (true, false));
    assert!(exchange_of("/api/v9/users/1/profile").1);
    assert!(exchange_of("/api/v9/users/@me").1);
    stop_host();
}

#[test]
fn a_changed_address_only_counts_when_its_host_is_certain() {
    start("changed-address");

    for address in [
        "https://name@example.com/profile",
        "https://discord.com:443@example.com/profile",
        "https://discord.com\\\\@example.com/profile",
        "https://discord.com\\t.example.com/profile",
        "https://discord.com%2eexample.com/profile",
        "https://%64iscord.com/profile",
        "https://discord.com.example.com/profile",
        "https://example.com/profile",
        "http://discord.com/profile",
    ] {
        let request = changed(&format!("{{ url = \"{address}\" }}"));
        assert_eq!(request.url, SENT_TO, "{address}");
        assert_eq!(login(&request), ["login", "crumb"], "{address}");
    }

    let request = changed("{ url = 'https://Discord.com./api/v9/users/2/profile?a=B' }");
    assert_eq!(
        request.url,
        "https://discord.com/api/v9/users/2/profile?a=B"
    );
    assert_eq!(request.path, "/api/v9/users/2/profile");
    assert_eq!(login(&request), ["login", "crumb"]);
    assert_eq!(eval("astral.changes", "return saw_login()"), "false");
    stop_host();
}

#[test]
fn the_login_stays_behind_when_a_request_moves_to_another_host() {
    start("changed-host");

    for changes in [
        "{ url = 'https://cdn.discordapp.com/profile' }",
        "{ url = 'https://discord.com:8443/profile' }",
        "{ url = 'https://cdn.discordapp.com/profile', headers = { ['x-kept'] = 'yes' } }",
    ] {
        let request = changed(changes);
        assert_ne!(request.url, SENT_TO, "{changes}");
        assert!(login(&request).is_empty(), "{changes}");
        assert!(
            request.headers.contains(&("x-kept".into(), "yes".into())),
            "{changes}"
        );
    }

    stop_host();
}

#[test]
fn an_answer_carries_the_number_of_its_request() {
    start("request-number");
    let mut numbers = Vec::new();

    for _ in 0..2 {
        let Decision::Forward {
            exchange: Some(exchange),
            ..
        } = begin_request(request(), EVERY_STAGE)
        else {
            panic!("the request was not forwarded");
        };

        finish_response(
            exchange,
            HttpResponse {
                status: 200,
                ..HttpResponse::default()
            },
        );
        assert_eq!(
            eval(
                "astral.changes",
                "return tostring(asked == answered and asked == watched)"
            ),
            "true"
        );
        numbers.push(eval("astral.changes", "return asked"));
    }

    assert_ne!(numbers[0], "0");
    assert_ne!(numbers[0], numbers[1]);
    stop_host();
}

#[test]
fn headers_with_spaces_and_binary_bodies_survive_a_change() {
    start("request-contents");
    let mut upload = request();
    upload.body = vec![0, 159, 146, 150];
    upload.headers.push((
        "content-type".to_owned(),
        "multipart/form-data; boundary=x".to_owned(),
    ));

    let send = |changes: &str| {
        eval("astral.changes", &format!("return change({changes})"));

        match begin_request(upload.clone(), EVERY_STAGE) {
            Decision::Forward {
                request: Some(request),
                ..
            } => request,
            _ => panic!("{changes} was not forwarded"),
        }
    };

    let kept = send(
        "{ headers = { ['content-type'] = 'multipart/form-data; boundary=x', ['x-bad'] = 'a\\nb', ['bad name'] = 'c' } }",
    );
    assert_eq!(kept.body, upload.body);
    assert_eq!(
        kept.headers.last(),
        Some(&(
            "content-type".to_owned(),
            "multipart/form-data; boundary=x".to_owned()
        ))
    );
    assert!(!kept.headers.iter().any(|(name, _)| name.contains("bad")));

    assert_eq!(send("{ body_base64 = '/wCA' }").body, [255, 0, 128]);
    assert_eq!(send("{ body = 'text' }").body, b"text");
    assert_eq!(send("{ body_base64 = 'not base64!' }").body, upload.body);
    assert_eq!(
        send(&format!(
            "{{ body = string.rep('x', {}) }}",
            MAXIMUM_HTTP_BODY + 1
        ))
        .body,
        upload.body
    );
    stop_host();
}

#[test]
fn an_edited_status_keeps_its_empty_values() {
    start("empty-values");
    eval(
        "astral.changes",
        "astral.events.on('gateway.send', fn(frame) return { status = 'idle', activities = {}, afk = frame.data.afk } end, { '3' }) return ''",
    );
    let sent = process_outgoing_gateway(
        json!({
            "op": 3,
            "d": { "status": "online", "since": null, "activities": [], "afk": false, "extra": 1 },
        })
        .to_string()
        .as_bytes(),
    )
    .expect("a changed frame");
    assert_eq!(
        serde_json::from_str::<Value>(&sent).unwrap()["d"],
        json!({ "status": "idle", "since": null, "activities": [], "afk": false })
    );
    stop_host();
}

const COUNTING: &str = r#"
runs = 0
astral.net.intercept({
	path = "/settings$",
	request = fn(request)
		runs += 1
		counted = request.id
		return request.body != "plain" and { body = request.body .. "+" } or nil
	end,
	response = fn(request)
		finished = request.id
	end,
})
return true
"#;

fn send_twice_hooked(body: &str) -> String {
    const URL: &str = "https://discord.com/api/v9/users/@me/badges/settings";
    let sent = frame("PATCH", URL, &[("a", "1")], body.as_bytes());
    let sent = intercept_host_request(&sent).unwrap_or(sent);
    let sent = parse(&sent).expect("a request");
    let forwarded = String::from_utf8(sent.body.clone()).expect("text");

    let Decision::Forward {
        request: None,
        exchange: Some(exchange),
    } = begin_request(
        HttpRequest {
            method: sent.method,
            url: sent.url,
            body: sent.body,
            ..HttpRequest::default()
        },
        EVERY_STAGE,
    )
    else {
        panic!("{body} was changed twice or not forwarded");
    };

    finish_response(
        exchange,
        HttpResponse {
            status: 200,
            ..HttpResponse::default()
        },
    );

    forwarded
}

#[test]
fn a_request_seen_by_both_android_hooks_asks_addons_once() {
    start("request-hooked-twice");
    eval("astral.changes", COUNTING);

    for (index, (body, forwarded)) in [("new", "new+"), ("plain", "plain"), ("new", "new+")]
        .into_iter()
        .enumerate()
    {
        assert_eq!(send_twice_hooked(body), forwarded);
        assert_eq!(
            eval(
                "astral.changes",
                "return tostring(runs) .. tostring(counted == finished)"
            ),
            format!("{}true", index + 1)
        );
    }

    stop_host();
}

use crate::support;

use astral_core::app::exchange::{Decision, EVERY_STAGE, begin_request, finish_response};
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use serde_json::{Value, json};
use support::{developer_settings, eval, start_host, stop_host, write};

const PATH: &str = "/api/v9/channels/1/messages";

const MAIN: &str = r"
astral.messages.hook({
	receive = fn(message)
		return if message.hidden then false else nil end
	end,
})
";

fn start(name: &str, main: &str) {
    let root = support::work(name);
    let folder = root.join("plugins/history");
    write(
        &folder.join("manifest.toml"),
        "id = 'astral.history'\nname = 'History'\nversion = '1.0'\nmain = 'main.lua'\nmin_api_version = '0.21.0'\npermissions = ['net.discord', 'events.gateway']\n",
    );
    write(&folder.join("main.lua"), main);
    start_host(&root, developer_settings(&root), None);
    assert_eq!(eval("astral.history", "return 'runs'"), "runs");
}

fn page(count: usize, hidden: usize) -> String {
    let messages: Vec<Value> = (0..count)
        .map(|index| {
            json!({
                "id": index.to_string(),
                "channel_id": "1",
                "author": { "id": "2", "username": "someone" },
                "content": "hello",
                "hidden": index < hidden,
            })
        })
        .collect();

    json!(messages).to_string()
}

struct Asked {
    limit: usize,
    exchange: u64,
}

fn ask(query: &str) -> Asked {
    let url = format!("https://discord.com{PATH}{query}");

    let Decision::Forward {
        request,
        exchange: Some(exchange),
    } = begin_request(
        HttpRequest {
            method: "GET".to_owned(),
            url: url.clone(),
            path: PATH.to_owned(),
            ..HttpRequest::default()
        },
        EVERY_STAGE,
    )
    else {
        panic!("{query} was not forwarded");
    };

    let sent = request.map_or(url, |request| request.url);
    let limit = sent
        .split(['?', '&'])
        .find_map(|field| field.strip_prefix("limit="))
        .map_or(50, |limit| limit.parse().expect("a limit"));

    Asked { limit, exchange }
}

fn received(exchange: u64, body: String) -> Vec<usize> {
    let response = finish_response(
        exchange,
        HttpResponse {
            status: 200,
            body: body.clone().into_bytes(),
            ..HttpResponse::default()
        },
    );
    let body = response.map_or(body.into_bytes(), |response| response.body);
    let messages: Vec<Value> = serde_json::from_slice(&body).expect("messages");

    messages
        .iter()
        .map(|message| message["id"].as_str().expect("an id").parse().expect("id"))
        .collect()
}

#[test]
fn hidden_messages_do_not_shorten_a_page() {
    start("history-pages", MAIN);

    let first = ask("?limit=50");
    assert_eq!(first.limit, 75);
    assert_eq!(
        received(first.exchange, page(75, 3)),
        (3..53).collect::<Vec<_>>()
    );

    let older = ask("?before=9&limit=50");
    assert_eq!(older.limit, 100);
    assert_eq!(
        received(older.exchange, page(100, 50)),
        (50..100).collect::<Vec<_>>()
    );

    let newer = ask("?limit=10&after=9");
    assert_eq!(newer.limit, 100);
    assert_eq!(
        received(newer.exchange, page(100, 0)),
        (90..100).collect::<Vec<_>>()
    );

    let last = ask("?before=2&limit=50");
    assert_eq!(received(last.exchange, page(4, 1)), [1, 2, 3]);
    assert_eq!(ask("?around=9&limit=50").limit, 50);
    assert_eq!(ask("?limit=100").limit, 100);
    stop_host();
}

#[test]
fn pages_stay_as_asked_when_no_addon_reads_them() {
    start(
        "history-pages-unread",
        "astral.net.intercept({ method = 'GET', path = '/messages$', request = fn() return nil end })",
    );
    let asked = ask("?limit=50");
    assert_eq!(asked.limit, 50);
    assert_eq!(received(asked.exchange, page(50, 1)).len(), 50);
    stop_host();
}

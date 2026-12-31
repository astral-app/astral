use std::path::PathBuf;
use std::sync::Mutex;

use astral_core::network::http;
use astral_phone::Simulator;
use serde_json::{Value, json};

const NOW: f64 = 1_797_310_000_000.0;
const VIDEO: &str = "https://youtu.be/dQw4w9WgXcQ";
const VIDEO_ID: &str = "dQw4w9WgXcQ";
const PAGE: &str = "https://example.com/maze";

static ASKED: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_addon(name: &str, root: &std::path::Path) {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/addons/plugins")
        .join(name);
    let to = root.join("plugins").join(name);
    std::fs::create_dir_all(to.join("i18n")).expect("a folder");

    for part in ["", "i18n"] {
        for entry in std::fs::read_dir(from.join(part))
            .expect("an addon")
            .flatten()
        {
            if entry.path().is_file() {
                std::fs::copy(entry.path(), to.join(part).join(entry.file_name())).expect("a file");
            }
        }
    }
}

fn phone(addon: Option<&str>) -> (Simulator, Folder) {
    let root = std::env::temp_dir().join(format!("astral-previews-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder");

    if let Some(addon) = addon {
        copy_addon(addon, &root);
    }

    http::set_host(http::Host {
        start: |request, options, _| {
            ASKED
                .lock()
                .expect("the requests")
                .push((request, options.clone()));
        },
        cancel: |_| {},
        finish: |_, _| None,
        perform: |_| Value::Null,
    });
    let setup = json!({ "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW });
    let mut simulator = Simulator::start(serde_json::from_value(setup).expect("a setup"), |_| {
        Value::Null
    })
    .expect("a phone");
    simulator.boot();

    (simulator, Folder(root))
}

fn send(simulator: &mut Simulator, content: &str) -> String {
    let path = format!("/channels/{}/messages", simulator.channel());
    let answer = simulator
        .discord_request("POST", &path, &json!({ "content": content }))
        .expect("an answer");
    let message: Value = serde_json::from_slice(&answer.body).expect("a message");

    message["id"].as_str().expect("an id").to_owned()
}

fn cards(simulator: &Simulator, id: &str) -> Value {
    simulator
        .client()
        .message(simulator.channel(), id)
        .expect("a message")["embeds"]
        .clone()
}

#[test]
fn dearrow_renames_the_card_of_a_typed_video_link() {
    let (mut simulator, _folder) = phone(Some("dearrow"));
    let mut now = NOW;

    for _ in 0..50 {
        now += 10.0;
        simulator.tick(now);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let id = send(&mut simulator, VIDEO);
    assert_eq!(cards(&simulator, &id), json!([]));

    for _ in 0..400 {
        now += 10.0;
        simulator.tick(now);
        let asked = std::mem::take(&mut *ASKED.lock().expect("the requests"));

        for (request, options) in asked {
            let url = options["url"].as_str().unwrap_or_default();
            assert!(url.starts_with("https://sponsor.ajay.app/"), "{url}");
            let titles =
                json!({ VIDEO_ID: { "titles": [{ "title": "A calm title", "votes": 3 }] } });
            http::completed(
                request,
                &json!({ "ok": true, "status": 200, "headers": {}, "body": titles.to_string() }),
            );
        }

        if cards(&simulator, &id)[0]["title"] == "A calm title" {
            return;
        }

        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    panic!("{}", cards(&simulator, &id));
}

#[test]
fn the_page_reads_a_link_for_discord_and_the_phone_shows_its_card() {
    let (mut simulator, _folder) = phone(None);
    simulator.tick(NOW);
    let id = send(&mut simulator, PAGE);
    let tick = simulator.tick(NOW + 10.0);
    let lookup = tick
        .effects
        .iter()
        .find(|effect| effect["kind"] == "http")
        .expect("a lookup");
    assert_eq!(lookup["options"]["url"], PAGE);

    let markup = r#"<meta property="og:title" content="A maze">"#;
    let taken = simulator.takes_lookup(&json!({
        "kind": "http",
        "request": lookup["request"],
        "response": { "ok": true, "status": 200, "headers": { "content-type": "text/html" }, "body": markup },
    }));
    assert!(taken);
    assert!(!simulator.takes_lookup(&json!({ "kind": "http", "request": 3 })));

    simulator.tick(NOW + 20.0);
    assert_eq!(cards(&simulator, &id), json!([]));
    simulator.tick(NOW + 1000.0);
    assert_eq!(cards(&simulator, &id)[0]["title"], "A maze");
}

#[test]
fn an_offline_phone_looks_nothing_up_until_it_is_back() {
    let (mut simulator, _folder) = phone(None);
    simulator.tick(NOW);
    simulator
        .act_as(&json!({ "kind": "message", "user": "1300000000020000103", "content": PAGE }))
        .expect("it was said");
    simulator.set_network(astral_phone::Network::Offline);
    let looks_up = |effects: &[Value]| effects.iter().any(|effect| effect["kind"] == "http");
    assert!(!looks_up(&simulator.tick(NOW + 10.0).effects));

    simulator.set_network(astral_phone::Network::Online);
    assert!(looks_up(&simulator.tick(NOW + 20.0).effects));
}

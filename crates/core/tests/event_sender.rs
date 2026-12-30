use std::sync::{Arc, Mutex};

use astral_core::lua::host::{conflicts, events};
use serde_json::json;

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const FIRST: &str = "astral.first";
const SECOND: &str = "astral.second";
const MOST_FRAMES: usize = 200;

const MAIN: &str = r#"
heard = {}
answers = false
astral.events.on("gateway", fn(event)
	heard[#heard + 1] = event.sender or "discord"
	if answers and event.sender != astral.plugin.id then
		astral.gateway.dispatch("TYPING_START", { channel_id = "1", user_id = "2" })
	end
	event.data.seen = (event.data.seen or 0) + 1
	return event.data
end, { "TYPING_START", "MESSAGE_CREATE" })
messages = {}
astral.events.on("message.create", fn(event)
	messages[#messages + 1] = event.sender or "discord"
end)
"#;

fn frame(sequence: &str) -> String {
    format!(
        r#"{{"d":{{"channel_id":"1","user_id":"2"}},"op":0,"s":{sequence},"t":"TYPING_START"}}"#
    )
}

fn heard(plugin: &str, list: &str) -> String {
    eval(
        plugin,
        &format!("local all = table.concat({list}, ' ') {list} = {{}} return all"),
    )
}

/// Hands every sent frame to the addons, as Discord does when it comes back.
fn deliver(sent: &Mutex<Vec<String>>) -> usize {
    let mut delivered = 0;

    while delivered < MOST_FRAMES {
        let next = {
            let mut sent = sent.lock().expect("frames");

            if sent.is_empty() {
                break;
            }

            sent.remove(0)
        };

        events::process_gateway_message(next.as_bytes());
        delivered += 1;
    }

    delivered
}

#[test]
fn an_event_names_the_addon_that_sent_it() {
    let root = support::work("event-sender");

    for name in [FIRST, SECOND] {
        let folder = root.join("plugins").join(name);
        write(
            &folder.join("manifest.toml"),
            &format!(
                "id = '{name}'\nname = '{name}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway', 'events.messages', 'messages.local']\n"
            ),
        );
        write(&folder.join("main.lua"), MAIN);
    }

    let sent = Arc::new(Mutex::new(Vec::<String>::new()));
    let record = sent.clone();
    on("dispatchGateway", move |arguments| {
        let frame = arguments[0].as_str().unwrap_or_default().to_owned();
        record.lock().expect("frames").push(frame);
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    assert_eq!(
        eval(
            FIRST,
            "return tostring(astral.gateway.dispatch('TYPING_START', { channel_id = '1', user_id = '2' }))",
        ),
        "true"
    );
    let own = sent.lock().expect("frames")[0].clone();
    assert_eq!(deliver(&sent), 1);
    events::process_gateway_message(own.as_bytes());
    events::process_gateway_message(frame("4").as_bytes());

    for plugin in [FIRST, SECOND] {
        assert_eq!(
            heard(plugin, "heard"),
            "astral.first discord discord",
            "{plugin}"
        );
    }

    eval(
        SECOND,
        "astral.messages.send_local('100000000000000002', { content = 'hi', author = { id = '100000000000000003' } })",
    );
    deliver(&sent);
    assert_eq!(heard(FIRST, "messages"), "astral.second");
    assert_eq!(heard(FIRST, "heard"), "astral.second");

    for plugin in [FIRST, SECOND] {
        eval(plugin, "answers = true heard = {}");
    }

    events::process_gateway_message(frame("5").as_bytes());
    assert!(deliver(&sent) < MOST_FRAMES, "the two addons stop");
    assert_eq!(
        conflicts::of(FIRST),
        [(
            SECOND.to_owned(),
            vec!["gateway.dispatch TYPING_START".to_owned()]
        )]
    );
    assert_eq!(
        eval(
            FIRST,
            "answers = false return tostring(astral.gateway.dispatch('TYPING_START', { channel_id = '1', user_id = '2' }))"
        ),
        "true",
        "a new event is sent as before"
    );

    stop_host();
}

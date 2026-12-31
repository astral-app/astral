use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use astral_core::lua::host::http::{self, HttpRequest};
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const PLUGIN: &str = "astral.dialogs";
const APPLICATION: &str = "1000000000000000001";
const CHANNEL: &str = "100000000000000002";
const MESSAGE: &str = "100000000000000077";
const PATH: &str = "/api/v9/interactions";
const BUTTON: u64 = 2;
const PERSON_MENU: u64 = 5;
const ONLY_YOU: u64 = 64;
const BUILT: u64 = 1 << 15;

static ONE_HOST: Mutex<()> = Mutex::new(());

const MAIN: &str = r#"
heard = {}
local row = { type = 1, components = {
	{ type = 2, style = 1, label = "Yes", custom_id = "vote:yes" },
	{ type = 2, style = 5, label = "Website", url = "https://astral.llc" },
	{ type = 5, custom_id = "person" },
} }
fn ask(components)
	return astral.messages.send_local("100000000000000002", { content = "Well?", components = components or { row } })
end
astral.messages.on_control("vote", fn(used)
	heard = used
	return { edit = { content = "You said " .. used.argument, components = {} } }
end)
astral.messages.on_control("person", fn(used)
	heard = used
	return "Hello <@" .. used.values[1] .. ">"
end)
astral.messages.on_control("ask", || -> { form = { id = "form", title = "About you", components = {
	{ type = 18, label = "Name", component = { type = 4, style = 1, custom_id = "name" } },
	{ type = 18, label = "Agree", component = { type = 23, custom_id = "agree" } },
} } })
astral.messages.on_control("form", fn(used)
	heard = used
	return nil
end)
astral.messages.on_control("broken", || -> { form = {} })
gone = astral.messages.on_control("gone", || -> "still here")
"#;

struct Phone {
    _turn: MutexGuard<'static, ()>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl Phone {
    fn start(name: &str) -> Self {
        let turn = ONE_HOST.lock().unwrap_or_else(PoisonError::into_inner);
        let root = support::work(name);
        let folder = root.join("plugins").join(PLUGIN);
        write(
            &folder.join("manifest.toml"),
            &format!(
                "id = '{PLUGIN}'\nname = 'Dialogs'\nversion = '1.0'\nmin_api_version = '0.38.0'\nmain = 'main.lua'\npermissions = ['messages.local']\n"
            ),
        );
        write(&folder.join("main.lua"), MAIN);
        let sent = Arc::new(Mutex::new(Vec::<String>::new()));
        let record = sent.clone();
        on("dispatchGateway", move |arguments| {
            let frame = arguments[0].as_str().unwrap_or_default().to_owned();
            record.lock().expect("frames").push(frame);
            json!(true)
        });
        start_host(&root, developer_settings(&root), None);

        Self { _turn: turn, sent }
    }

    fn events(&self) -> Vec<Value> {
        core::mem::take(&mut *self.sent.lock().expect("frames"))
            .iter()
            .map(|frame| serde_json::from_str(frame).expect("an event"))
            .collect()
    }

    fn interact(&self, kind: u64, data: &Value) -> Vec<Value> {
        self.interact_with(APPLICATION, kind, data)
            .expect("astral answers")
    }

    fn interact_with(&self, application: &str, kind: u64, data: &Value) -> Option<Vec<Value>> {
        let body = json!({
            "type": kind, "nonce": "9", "application_id": application, "channel_id": CHANNEL,
            "message_id": MESSAGE, "data": data,
        });

        let mut request = HttpRequest {
            method: "POST".into(),
            url: format!("https://discord.com{PATH}"),
            path: PATH.into(),
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
            ..HttpRequest::default()
        };

        let response = http::intercept_request(&mut request).response?;
        assert_eq!(response.status, 204);

        Some(self.events())
    }

    fn press(&self, control: &str) -> Vec<Value> {
        self.interact(
            3,
            &json!({ "component_type": BUTTON, "custom_id": control }),
        )
    }
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| event["t"].as_str())
        .collect()
}

fn heard(field: &str) -> String {
    eval(PLUGIN, &format!("return tostring(heard.{field})"))
}

#[test]
fn a_local_message_carries_controls_that_come_back() {
    let phone = Phone::start("controls-message");
    assert!(
        http::wants_http("POST", "discord.com", PATH),
        "presses are read though no command is registered"
    );
    eval(PLUGIN, "ask()");
    let events = phone.events();
    let message = &events[0]["d"];
    let parts = &message["components"][0]["components"];
    assert_eq!(message["application_id"], APPLICATION);
    assert_eq!(message["flags"], ONLY_YOU);
    assert_eq!(parts[0]["custom_id"], "astral.dialogs/vote:yes");
    assert!(parts[1]["custom_id"].is_null());
    assert_eq!(
        (&parts[2]["min_values"], &parts[2]["max_values"]),
        (&json!(1), &json!(1))
    );

    eval(
        PLUGIN,
        "ask({ { type = 10, content = 'Built from parts' } })",
    );
    assert_eq!(phone.events()[0]["d"]["flags"], ONLY_YOU | BUILT);

    eval(
        PLUGIN,
        "astral.messages.send_local('100000000000000002', 'plain')",
    );
    assert!(phone.events()[0]["d"]["application_id"].is_null());
    stop_host();
}

#[test]
fn a_press_edits_a_menu_answers_and_a_form_opens() {
    let phone = Phone::start("controls-answers");
    let events = phone.press("astral.dialogs/vote:yes");
    assert_eq!(
        kinds(&events),
        [
            "INTERACTION_CREATE",
            "INTERACTION_SUCCESS",
            "MESSAGE_UPDATE"
        ]
    );
    assert_eq!(events[1]["d"]["nonce"], "9");
    assert_eq!(events[2]["d"]["id"], MESSAGE);
    assert_eq!(events[2]["d"]["content"], "You said yes");
    assert_eq!(events[2]["d"]["components"], json!([]));
    assert_eq!(
        (heard("kind"), heard("id")),
        ("button".into(), "vote:yes".into())
    );

    let events = phone.interact(
        3,
        &json!({ "component_type": PERSON_MENU, "custom_id": "astral.dialogs/person", "values": ["42"] }),
    );
    assert_eq!(events[2]["t"], "MESSAGE_CREATE");
    assert_eq!(events[2]["d"]["content"], "Hello <@42>");
    assert_eq!(heard("kind"), "menu");

    let events = phone.press("astral.dialogs/ask");
    assert_eq!(
        kinds(&events),
        ["INTERACTION_CREATE", "INTERACTION_MODAL_CREATE"]
    );
    let form = &events[1]["d"];
    assert_eq!(
        (&form["title"], &form["nonce"]),
        (&json!("About you"), &json!("9"))
    );
    let events = phone.interact(
        5,
        &json!({ "custom_id": form["custom_id"], "components": [
            { "type": 18, "component": { "type": 4, "custom_id": "name", "value": "Ada" } },
            { "type": 18, "component": { "type": 23, "custom_id": "agree", "value": true } },
        ] }),
    );
    assert_eq!(
        kinds(&events),
        ["INTERACTION_CREATE", "INTERACTION_SUCCESS"]
    );
    assert_eq!(
        (heard("kind"), heard("fields.name"), heard("fields.agree")),
        ("form".into(), "Ada".into(), "true".into())
    );
    stop_host();
}

#[test]
fn a_press_nobody_answers_fails_at_once() {
    let phone = Phone::start("controls-failures");
    let failed = ["INTERACTION_CREATE", "INTERACTION_FAILURE"];
    assert_eq!(kinds(&phone.press("astral.dialogs/unknown")), failed);
    assert_eq!(kinds(&phone.press("astral.other/vote")), failed);
    assert_eq!(kinds(&phone.press("astral.dialogs/broken")), failed);

    assert_eq!(phone.press("astral.dialogs/gone").len(), 3);
    eval(PLUGIN, "gone:remove()");
    assert_eq!(kinds(&phone.press("astral.dialogs/gone")), failed);

    let foreign = phone.interact_with(MESSAGE, 3, &json!({ "custom_id": "vote" }));
    assert!(foreign.is_none(), "other bots hear their own controls");
    stop_host();
}

use std::sync::{Arc, Mutex};

use astral_core::lua::host::events;
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const PLUGIN: &str = "astral.nulls";

const MAIN: &str = r#"
astral.events.on("gateway", fn(event)
	event.data.nick = astral.json.null
	return event.data
end, { "TYPING_START" })
"#;

#[test]
fn null_is_written_wherever_a_value_goes_out() {
    let root = support::work("json-null");
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Nulls'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway', 'messages.local']\n"
        ),
    );
    write(&folder.join("main.lua"), MAIN);
    let dispatched = Arc::new(Mutex::new(Vec::<String>::new()));
    let record = dispatched.clone();
    on("dispatchGateway", move |arguments| {
        let frame = arguments[0].as_str().unwrap_or_default().to_owned();
        record.lock().expect("frames").push(frame);
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    for (code, expected) in [
        (
            "return astral.json.encode({ name = astral.json.null, list = { 1, astral.json.null } })",
            r#"{"name":null,"list":[1,null]}"#,
        ),
        (
            "return astral.json.encode(astral.json.null) .. ' ' .. tostring(astral.json.null)",
            "null null",
        ),
        (
            "return tostring(astral.json.null == astral.json.null) .. tostring(astral.json.null == nil)",
            "truefalse",
        ),
        (
            "return tostring(astral.json.decode('{\"name\":null}').name)",
            "nil",
        ),
        (
            "record Named { name: ?string } return tostring(Named({ name = astral.json.null }) ~= nil)",
            "true",
        ),
        (
            "record Named { name: string } local _, problem = Named({ name = astral.json.null }) return problem",
            "name is null, not a string",
        ),
    ] {
        assert_eq!(eval(PLUGIN, code), expected, "{code}");
    }

    eval(
        PLUGIN,
        "astral.gateway.dispatch('GUILD_MEMBER_UPDATE', { nick = astral.json.null })",
    );
    let sent: Value = serde_json::from_str(&dispatched.lock().expect("frames")[0]).expect("frame");
    assert!(sent["d"].get("nick").is_some_and(Value::is_null), "{sent}");

    let changed = events::process_gateway_message(
        br#"{"op":0,"s":1,"t":"TYPING_START","d":{"user_id":"1","nick":"Ada"}}"#,
    )
    .expect("a changed event");
    let changed: Value = serde_json::from_str(&changed).expect("frame");
    assert!(changed["d"].get("nick").is_some_and(Value::is_null));

    stop_host();
}

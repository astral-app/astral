use astral_core::lua::host::http::{HttpRequest, HttpResponse, intercept_response};
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const OLD: &str = r#"
astral.net.intercept({ path = "/profile$", response = fn(_, response)
	local profile = astral.json.decode(response.body)
	seen = astral.json.encode(profile)
	if not works then return nil end
	profile.old = true
	return { body = astral.json.encode(profile) }
end })
"#;

const NEW: &str = r#"
astral.net.intercept({ path = "/profile$", response = fn(_, response)
	if not works then
		watched = response.json?.user?.id
		return nil
	end
	seen = astral.json.encode(response.json)
	response.json.user.names[2] = "Lovelace"
	response.json.badges = {}
	if works == "partly" then
		error("halfway")
	end
	if works == "returns" then
		return response
	end
end })
"#;

fn plugin(root: &std::path::Path, name: &str, version: &str, main: &str) {
    let folder = root.join("plugins").join(name);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = 'astral.{name}'\nname = '{name}'\nversion = '1.0'\nmain = 'main.lua'\nmin_api_version = '{version}'\npermissions = ['net.discord']\n"
        ),
    );
    write(&folder.join("main.lua"), main);
}

fn profile() -> Value {
    json!({
        "user": { "id": "1", "bio": null, "names": ["Ada", "Byron"], "flags": 1.5 },
        "badges": [{ "id": "nitro" }],
        "guilds": [],
        "bot": false,
    })
}

fn answer(body: &str) -> (bool, String) {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: "https://discord.com/api/v9/users/1/profile".to_owned(),
        path: "/api/v9/users/1/profile".to_owned(),
        ..HttpRequest::default()
    };

    let mut response = HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };

    let changed = intercept_response(&request, &mut response);

    (
        changed,
        String::from_utf8(response.body).expect("the answer is text"),
    )
}

#[test]
fn addons_share_one_reading_of_an_answer() {
    let root = support::work("shared-answer");
    plugin(&root, "first", "0.35.0", NEW);
    plugin(&root, "second", "0.34.0", OLD);
    plugin(&root, "third", "0.35.0", NEW);
    start_host(&root, developer_settings(&root), None);
    let sent = profile().to_string();

    assert_eq!(
        answer(&sent),
        (false, sent.clone()),
        "reading changes nothing"
    );
    assert_eq!(eval("astral.third", "return watched"), "1");
    assert_eq!(answer("not json"), (false, "not json".to_owned()));

    let mut renamed = profile();
    renamed["user"]["names"][1] = json!("Lovelace");
    renamed["badges"] = json!([]);

    for style in ["true", "'returns'"] {
        eval("astral.first", &format!("works = {style}"));
        let (changed, body) = answer(&sent);
        assert!(changed, "{style}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("json"),
            renamed,
            "{style}: nulls and empty lists stay"
        );
    }

    let seen: Value = serde_json::from_str(&eval("astral.second", "return seen")).expect("json");
    assert_eq!(seen["user"]["names"][1], "Lovelace");

    eval("astral.second", "works = true");
    eval("astral.third", "works = true");
    renamed["old"] = json!(true);
    let (_, body) = answer(&sent);
    let mut last: Value = serde_json::from_str(&body).expect("json");
    last["user"]["bio"] = Value::Null;
    assert_eq!(last, renamed);
    let seen: Value = serde_json::from_str(&eval("astral.third", "return seen")).expect("json");
    assert_eq!(seen["old"], true);

    eval("astral.second", "works = false");
    eval("astral.third", "works = false");
    eval("astral.first", "works = 'partly'");
    assert_eq!(
        answer(&sent),
        (false, sent.clone()),
        "a hook that fails halfway leaves the answer alone"
    );
    stop_host();
}

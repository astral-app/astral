use crate::support;

use astral_core::app::exchange::{Decision, EVERY_STAGE, begin_request};
use astral_core::lua::host::http::HttpRequest;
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
		return answer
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
        "id = 'astral.changes'\nname = 'changes'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['net.discord']\n",
    );
    write(&folder.join("main.lua"), MAIN);
    start_host(&root, developer_settings(&root), None);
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

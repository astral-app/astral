use astral_core::lua::host::{events, http};
use serde_json::json;

use super::support::{self, developer_settings, eval, on, start_host, stop_host, write};

const PLUGIN: &str = "astral.while-on";
const TOGGLES: usize = 40;

const MAIN: &str = r#"
astral.settings.switch("mentions", "Mentions", false)
astral.settings.switch("pins", "Pins", false)
starts, cleaned = 0, 0
astral.settings.while_on({ "mentions", "pins" }, fn(group)
	defer cleaned += 1 end
	starts += 1
	group:on("gateway", fn() end, { "TYPING_START" })
	group:own(astral.net.intercept({ path = "/roles$", response = fn() end }))
	group:own(astral.net.intercept({ path = "/stickers$", request = fn() end, required = true }))
	group:own(astral.ui.patch("some-button", fn() end))
	astral.await(fn() end)
end)
"#;

fn follows() -> (bool, bool, bool) {
    let wants = |path: &str| http::wants_http("GET", "discord.com", path);

    (
        events::needs_gateway_events(),
        wants("/api/v9/guilds/1/roles"),
        wants("/api/v9/guilds/1/stickers"),
    )
}

#[test]
fn a_switched_off_feature_leaves_nothing_behind() {
    let root = support::work("while-on");
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'While on'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway', 'net.discord', 'ui.patch']\n"
        ),
    );
    write(&folder.join("main.lua"), MAIN);
    on("dispatchGateway", |_| json!(true));
    start_host(&root, developer_settings(&root), None);

    assert_eq!(follows(), (false, false, false));

    for _ in 0..TOGGLES {
        eval(PLUGIN, "astral.settings.set('mentions', true)");
        assert_eq!(follows(), (true, true, true));
        eval(
            PLUGIN,
            "astral.settings.set('pins', true) astral.settings.set('mentions', false)",
        );
        assert_eq!(follows(), (true, true, true), "one switch is still on");
        eval(PLUGIN, "astral.settings.set('pins', false)");
        assert_eq!(follows(), (false, false, false));
    }

    assert_eq!(
        eval(PLUGIN, "return starts .. ' ' .. cleaned"),
        format!("{TOGGLES} {TOGGLES}")
    );

    stop_host();
}

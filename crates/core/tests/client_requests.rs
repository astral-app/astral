use std::sync::{Arc, Mutex};

use astral_core::app::host::{self, Bridge, Reply, Request};
use astral_core::app::platform;
use astral_core::lua::host as lua_host;

use crate::support::{self, developer_settings, eval};

#[derive(Default)]
struct RecordingBridge {
    requests: Mutex<Vec<String>>,
}

impl Bridge for RecordingBridge {
    fn deliver(&self, _: &[u8]) {}

    fn log(&self, _: &str) {}

    fn request(&self, request: Request) -> Reply {
        let (recorded, reply) = match request {
            Request::AppIcons => (
                "icons".to_owned(),
                Reply::Text(Some(
                    r#"{"supported":true,"current":"AstralMidnightIcon","icons":["AstralIcon"]}"#
                        .to_owned(),
                )),
            ),
            Request::SetAppIcon { name } => (format!("icon {name}"), Reply::Flag(true)),
            Request::SetCutout { visible } => (format!("cutout {visible}"), Reply::Flag(true)),
            _ => return Reply::Unsupported,
        };

        self.requests.lock().expect("requests").push(recorded);

        reply
    }
}

#[test]
fn internal_plugins_reach_the_platform() {
    let root = std::env::temp_dir().join(format!("astral-client-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("plugins")).expect("plugins");
    support::start_host_with(&root, developer_settings(&root), None, true);

    let bridge = Arc::new(RecordingBridge::default());
    host::set_bridge(bridge.clone());
    lua_host::set_platform(Some(platform::platform_call));

    assert_eq!(
        eval(
            "astral.cutout",
            "return astral.client.set_cutout(true) and astral.client.set_cutout(false)"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.app-icons",
            "local state = astral.client.app_icons() return state.current .. ' ' .. state.icons[1]"
        ),
        "AstralMidnightIcon AstralIcon"
    );
    assert_eq!(
        eval(
            "astral.app-icons",
            "return astral.client.set_app_icon('AstralIcon')"
        ),
        "true"
    );
    assert_eq!(
        *bridge.requests.lock().expect("requests"),
        ["cutout true", "cutout false", "icons", "icon AstralIcon"]
    );

    support::stop_host();
    let _ = std::fs::remove_dir_all(root);
}

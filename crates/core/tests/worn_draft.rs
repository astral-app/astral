use std::path::PathBuf;

use astral_core::app::state::{self, App, PackKind, Platform, Setup};
use astral_core::app::{theme, worn_draft};
use astral_core::plugins::worn_draft::{ID, give_way, wears};
use astral_core::support::base64::encode_base64;
use serde_json::{Value, json};

use crate::support::{work, write};

const PACK: &str = "id = \"mine\"\nname = \"Mine\"\n";
const THEME: &str = "id = \"mine\"\nname = \"Mine\"\n[colors]\nFF5865F2 = \"FFF97316\"\n";

const SHADER: &str =
    "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f { return vec4f(at, 0.0, 1.0); }";

struct Phone {
    state: PathBuf,
    app: &'static App,
}

impl Phone {
    fn new(name: &str) -> Phone {
        let root = work(name);
        let state = root.join("state");
        let resources = root.join("resources");
        std::fs::create_dir_all(&state).expect("state");
        std::fs::create_dir_all(&resources).expect("resources");
        let app = state::install(Setup {
            platform: Platform::Ios,
            version: "0.0.1".to_owned(),
            commit: String::new(),
            state: state.to_string_lossy().into_owned(),
            resources: resources.to_string_lossy().into_owned(),
            discord_directory: String::new(),
            discord_version: String::new(),
            languages: Vec::new(),
            recovering: false,
            failed_launches: 0,
            environment: Value::Null,
        });

        Phone { state, app }
    }

    fn asked(&self, body: &Value) -> Result<Value, String> {
        worn_draft::answer(self.app, body)
    }

    fn chosen(&self) -> [String; 4] {
        [
            theme::active(self.app),
            self.app.active_pack(PackKind::Icons),
            self.app.active_pack(PackKind::Shaders),
            self.app.active_pack(PackKind::Emoji),
        ]
    }

    fn folder(&self) -> PathBuf {
        self.state.join("worn-draft")
    }
}

fn file(path: &str, contents: &[u8]) -> Value {
    json!({ "path": path, "start": 0, "data": encode_base64(contents) })
}

#[test]
fn a_draft_is_worn_without_touching_what_was_chosen() {
    let phone = Phone::new("worn-draft");
    let installed = phone.state.join("icon-packs/round");
    write(
        &installed.join("manifest.toml"),
        "id = \"round\"\nname = \"Round\"\n",
    );
    write(
        &installed.join("icons/ic_home@3x.png"),
        "the installed icon",
    );
    assert!(phone.app.select_pack(PackKind::Icons, "round"));
    let before = phone.app.icon_path("ic_home");
    let chosen = phone.chosen();

    let files = [
        file("theme.toml", THEME.as_bytes()),
        file("icon-pack/manifest.toml", PACK.as_bytes()),
        file("icon-pack/icons/ic_home@3x.png", b"an icon"),
        file("shader/manifest.toml", PACK.as_bytes()),
        file("shader/shader.wgsl", SHADER.as_bytes()),
        file("emoji-pack/manifest.toml", PACK.as_bytes()),
        file("emoji-pack/emoji/1f600.png", b"a smile"),
    ];
    let wear = json!(["theme", "icon-pack", "shader", "emoji-pack"]);
    let worn = phone.asked(&json!({ "files": files, "wear": wear }));
    assert_eq!(worn, Ok(json!({ "worn": true })));

    let icon = phone.app.icon_path("ic_home");
    assert_eq!(std::fs::read(&icon).expect("the icon"), b"an icon");
    let shader = phone.app.shader().expect("the shader");
    assert_eq!(
        (&shader["id"], &shader["source"]),
        (&json!(ID), &json!(SHADER))
    );
    assert!(
        phone
            .app
            .emoji_url("1f600")
            .ends_with("emoji-pack/emoji/1f600.png")
    );
    assert_eq!(phone.chosen(), chosen);

    let changed = [file("icon-pack/icons/ic_home@3x.png", b"another icon")];
    phone
        .asked(&json!({ "files": changed, "wear": wear }))
        .expect("the change");
    let icon = phone.app.icon_path("ic_home");
    assert_eq!(std::fs::read(&icon).expect("the icon"), b"another icon");

    let ended = phone.asked(&json!({ "stop": true }));
    assert_eq!(ended, Ok(json!({ "worn": false })));
    assert_eq!(phone.app.icon_path("ic_home"), before);
    assert!(phone.app.shader().is_none());
    assert_eq!(phone.app.emoji_url("1f600"), "");
    assert_eq!(phone.chosen(), chosen);
    assert!(!phone.folder().exists());
}

#[test]
fn choosing_something_on_the_phone_ends_that_part_of_the_draft() {
    let phone = Phone::new("worn-draft-choice");
    let files = [
        file("theme.toml", THEME.as_bytes()),
        file("shader/manifest.toml", PACK.as_bytes()),
        file("shader/shader.wgsl", SHADER.as_bytes()),
    ];
    let body = json!({ "files": files, "wear": ["theme", "shader"] });
    phone.asked(&body).expect("the draft");

    theme::apply(phone.app, "discord");
    assert!(
        wears("theme"),
        "drawing the same theme again keeps the draft"
    );

    assert!(phone.app.select_pack(PackKind::Shaders, "discord"));
    assert!(phone.app.shader().is_none());
    assert!(wears("theme"));

    give_way("theme");
    assert!(!wears("theme"));
    phone.asked(&json!({ "stop": true })).expect("the end");
}

#[test]
fn a_draft_holds_only_its_own_files() {
    let phone = Phone::new("worn-draft-files");
    let sent = |path: &str| phone.asked(&json!({ "files": [file(path, b"x")] }));

    assert!(sent("../settings.toml").is_err());
    assert!(sent("icon-pack/icons/../../../settings.toml").is_err());
    assert!(sent("main.lua").is_err());
    assert!(!phone.folder().exists());

    let half = json!({ "path": "shader/shader.wgsl", "start": 5, "data": "eA==" });
    assert!(phone.asked(&json!({ "files": [half] })).is_err());
    assert!(phone.asked(&json!({ "wear": ["theme"] })).is_err());
    assert!(phone.asked(&json!({ "wear": ["plugin"] })).is_err());
}

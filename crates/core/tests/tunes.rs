use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, recorded, recorder, start_host, write};
use astral_core::settings::pages;

const PLUGIN: &str = "astral.tunes";
const RISE: &str = "{ { pitch = 60 }, { pitch = 67, time = 120, voice = astral.NoteVoice.Glass } }";

fn page() -> Value {
    serde_json::to_value(pages::model(&format!("plugin:{PLUGIN}"))).expect("a page")
}

#[test]
fn a_tune_is_made_once_and_follows_the_addon_s_volume() {
    let root = support::work("tunes");
    let folder = root.join("plugins").join(PLUGIN);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{PLUGIN}'\nname = 'Tunes'\nversion = '1.0'\nmin_api_version = '0.37.0'\nmain = 'main.lua'\npermissions = ['audio']\n"
        ),
    );
    write(&folder.join("main.lua"), "");

    let played = recorder::<Value>();
    let record = played.clone();
    on("playSound", move |arguments| {
        record.lock().expect("played").push(arguments.clone());
        json!(true)
    });
    let settings = developer_settings(&root);
    support::configure_pages(settings, "1.0");
    start_host(&root, settings, None);

    let play = |options: &str| {
        eval(
            PLUGIN,
            &format!("return astral.audio.notes({RISE}, {options})"),
        )
    };

    assert_eq!(play("{ volume = 0.5 }"), "true");
    let path = recorded(&played)[0][0].as_str().expect("a path").to_owned();
    let sound = std::fs::read(&path).expect("the tune");
    assert!(sound.starts_with(b"RIFF"));

    std::fs::write(&path, "kept").expect("a mark");
    play("{ volume = 0.5 }");
    assert_eq!(std::fs::read(&path).expect("the tune"), b"kept");
    play("{ length = 200 }");
    let others = recorded(&played);
    assert_eq!(others[1][0], json!(path));
    assert_ne!(others[2][0], json!(path));

    let problem = eval(
        PLUGIN,
        "return tostring(select(2, pcall(astral.audio.notes, { { pitch = 60 }, { pitch = 200 } })))",
    );
    assert!(
        problem.contains("astral.audio.notes: note 2: pitch is 0 to 127"),
        "{problem}"
    );

    assert!(page().to_string().contains("sound-volume"));
    pages::action(
        &format!("plugin:{PLUGIN}"),
        "sound-volume=10",
        std::sync::Arc::new(|| {}),
    );
    play("{ volume = 0.5 }");
    assert_eq!(recorded(&played)[3][1], json!(0.25));

    pages::action(
        &format!("plugin:{PLUGIN}"),
        "sound-volume=0",
        std::sync::Arc::new(|| {}),
    );
    assert_eq!(play("{ handle = true }"), "nil");
    assert_eq!(recorded(&played).len(), 4, "a silent addon starts nothing");

    support::stop_host();
}

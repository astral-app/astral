use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, recorded, recorder, start_host, write};
use astral_core::lua::host as lua_host;

const FIRST: &str = "astral.first";
const SECOND: &str = "astral.second";

#[test]
fn an_addon_stops_only_its_own_sounds() {
    let root = support::work("sound-owners");

    for name in [FIRST, SECOND] {
        let folder = root.join("plugins").join(name);
        write(
            &folder.join("manifest.toml"),
            &format!(
                "id = '{name}'\nname = '{name}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['audio']\n"
            ),
        );
        write(&folder.join("main.lua"), "");
        write(&folder.join("ding.mp3"), "sound");
    }

    let played = recorder::<Value>();
    let record = played.clone();
    on("playSound", move |arguments| {
        record.lock().expect("played").push(arguments.clone());
        json!(arguments[1] != 0.0)
    });
    let spoken = recorder::<Value>();
    let record = spoken.clone();
    on("speak", move |arguments| {
        record.lock().expect("spoken").push(arguments.clone());
        json!(true)
    });
    let stopped = recorder::<Value>();
    let record = stopped.clone();
    on("stopAudio", move |arguments| {
        record.lock().expect("stopped").push(arguments.clone());
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);

    assert_eq!(
        eval(FIRST, "return astral.audio.play('ding.mp3')"),
        "true",
        "without a handle the answer stays true or false"
    );
    assert_eq!(
        eval(
            FIRST,
            "return astral.audio.play('ding.mp3', { volume = 0, handle = true })"
        ),
        "nil"
    );
    eval(
        SECOND,
        "astral.audio.speak('Hello', { handle = true }):stop() astral.audio.stop()",
    );

    let first = recorded(&played);
    assert_eq!(first[0][2], json!(FIRST));
    assert_ne!(first[0][3], first[1][3], "every sound has its own number");
    let text = recorded(&spoken)[0].clone();
    assert_eq!(text[3], json!(SECOND));
    assert_eq!(
        recorded(&stopped),
        [json!([SECOND, text[4]]), json!([SECOND, null])]
    );

    lua_host::stop();
    assert_eq!(
        recorded(&stopped)[2..],
        [json!([FIRST, null]), json!([SECOND, null])],
        "an addon that stops takes its sounds along"
    );
    support::clear_platform();
}

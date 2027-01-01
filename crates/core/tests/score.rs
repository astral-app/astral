use astral_core::lua::host as lua_host;
use astral_core::lua::host::haptics::HapticEvent;

use astral_core::lua::host::score::{
    CuedSound, MAX_CUES, OutputDelay, Part, Score, Step, heard_delay, show,
};

use astral_core::wire::springs;
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, on, recorded, recorder, start_host, write};

const PLUGIN: &str = "astral.scores";
const PICKY: &str = "astral.scores-picky";
const READY_MS: f64 = 30.0;

fn sound(time: f64) -> CuedSound {
    CuedSound {
        time,
        volume: 1.0,
        path: "/thud.mp3".to_owned(),
    }
}

fn slam() -> Score {
    Score {
        owner: PLUGIN.to_owned(),
        id: 7,
        sounds: vec![sound(0.0), sound(400.0)],
        vibration: vec![HapticEvent {
            intensity: 1.0,
            sharpness: 0.5,
            ..HapticEvent::default()
        }],
        pictures: vec![0.0, 90.0],
    }
}

fn step(at_ms: f64, part: Part) -> Step {
    Step { at_ms, part }
}

#[test]
fn without_delays_every_part_starts_at_its_own_time() {
    assert_eq!(
        slam().plan(&OutputDelay::default(), 0.0),
        [
            step(0.0, Part::Sound(0)),
            step(0.0, Part::Vibration),
            step(0.0, Part::Picture(0)),
            step(90.0, Part::Picture(1)),
            step(400.0, Part::Sound(1)),
        ]
    );
}

#[test]
fn parts_that_come_out_late_start_sooner_and_nothing_starts_before_the_phone_is_ready() {
    let delay = OutputDelay {
        sound_ms: 160.0,
        vibration_ms: 0.0,
        picture_ms: 30.0,
    };

    let plan = slam().plan(&delay, READY_MS);

    assert_eq!(
        plan,
        [
            step(30.0, Part::Sound(0)),
            step(160.0, Part::Picture(0)),
            step(190.0, Part::Vibration),
            step(250.0, Part::Picture(1)),
            step(430.0, Part::Sound(1)),
        ]
    );
}

#[test]
fn a_delay_only_holds_up_the_score_as_far_as_a_part_needs_it() {
    let late = Score {
        sounds: vec![sound(100.0)],
        pictures: vec![0.0],
        vibration: Vec::new(),
        ..slam()
    };

    let speaker = OutputDelay {
        sound_ms: 80.0,
        ..OutputDelay::default()
    };

    let broken = OutputDelay {
        sound_ms: f64::NAN,
        vibration_ms: -20.0,
        picture_ms: 9_000.0,
    };

    assert_eq!(
        late.plan(&speaker, 0.0),
        [step(0.0, Part::Picture(0)), step(20.0, Part::Sound(0))]
    );
    assert_eq!(
        late.plan(&broken, 0.0),
        [step(0.0, Part::Picture(0)), step(600.0, Part::Sound(0))]
    );
}

#[test]
fn the_position_of_a_sound_tells_how_late_it_is_heard() {
    assert_eq!(heard_delay(250.0, 190.0), Some(60.0));
    assert_eq!(heard_delay(250.0, 260.0), Some(0.0));
    assert_eq!(heard_delay(250.0, 0.0), None);
}

fn addon(root: &std::path::Path, name: &str, permissions: &str) {
    let folder = root.join("plugins").join(name);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = '{name}'\nname = '{name}'\nversion = '1.0'\nmin_api_version = '0.40.0'\nmain = 'main.lua'\npermissions = [{permissions}]\n"
        ),
    );
    write(&folder.join("main.lua"), "");
    write(&folder.join("thud.mp3"), "sound");
}

fn problem(plugin: &str, cues: &str) -> String {
    eval(
        plugin,
        &format!("return tostring(select(2, pcall(astral.score.play, {cues})))"),
    )
}

#[test]
fn a_score_reaches_the_phone_in_one_piece_and_ends_with_its_addon() {
    let root = support::work("scores");
    addon(&root, PLUGIN, "'audio', 'ui.haptics', 'ui.patch'");
    addon(&root, PICKY, "'audio'");

    let played = recorder::<Value>();
    let record = played.clone();
    on("playScore", move |arguments| {
        let score = serde_json::from_str(arguments[0].as_str().expect("a score")).expect("json");
        record.lock().expect("played").push(score);
        json!(true)
    });
    let stopped = recorder::<Value>();
    let record = stopped.clone();
    on("stopAudio", move |arguments| {
        record.lock().expect("stopped").push(arguments.clone());
        Value::Null
    });
    let settings = developer_settings(&root);
    support::configure_pages(settings, "1.0");
    start_host(&root, settings, None);

    eval(
        PLUGIN,
        "slam = astral.score.play({
            { time = 300, sound = 'thud.mp3', volume = 0.5 },
            { haptics = { {}, { time = 40, intensity = 0.2 } } },
            { time = 100, notes = { { pitch = 40 } }, voice = 'wood', haptics = { { duration = 50 } } },
        })
        slam:stop()",
    );
    let score = recorded(&played)[0].clone();

    let times = |part: &str| -> Vec<f64> {
        score[part]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|cue| cue["time"].as_f64())
            .collect()
    };

    assert_eq!(times("sounds"), [100.0, 300.0]);
    assert_eq!(times("vibration"), [0.0, 40.0, 100.0]);
    assert_eq!(score["sounds"][1]["volume"], json!(0.5));
    assert_eq!(score["owner"], json!(PLUGIN));
    assert_eq!(recorded(&stopped), [json!([PLUGIN, score["id"]])]);

    for (cues, wanted) in [
        ("{}", "give between 1 and 64 cues"),
        ("{ 4 }", "cue 1: it is not a table"),
        (
            "{ { time = 5 } }",
            "cue 1: it needs a sound, notes, haptics or a node",
        ),
        (
            "{ { sound = 'thud.mp3' }, { time = -1, sound = 'thud.mp3' } }",
            "cue 2: time is 0 to 10000 milliseconds",
        ),
        (
            "{ { sound = 'gone.mp3' } }",
            "cue 1: gone.mp3 is not an mp3",
        ),
        (
            "{ { sound = 'thud.mp3', volume = 2 } }",
            "cue 1: volume is 0 to 1",
        ),
        (
            "{ { sound = 'thud.mp3', notes = { { pitch = 1 } } } }",
            "cue 1: give sound or notes, not both",
        ),
        (
            "{ { notes = { { pitch = 200 } } } }",
            "cue 1: note 1: pitch is 0 to 127",
        ),
        (
            "{ { haptics = 3 } }",
            "cue 1: haptics: haptics is not a table",
        ),
        (
            "{ { time = 9990, haptics = { { duration = 100 } } } }",
            "all haptics together: a pattern lasts at most 10000 ms",
        ),
        (
            "{ { sond = 'thud.mp3' } }",
            "cue 1: sond is not part of a cue",
        ),
        ("{ { to = { scale = 2 } } }", "cue 1: to needs a node"),
        (
            "{ { node = 987654, to = { scale = 2 } } }",
            "cue 1: unknown node 987654",
        ),
        (
            "table.move({ { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' }, { sound = 'thud.mp3' } }, 1, 9, 1)",
            "a score plays at most 8 sounds",
        ),
    ] {
        let said = problem(PLUGIN, cues);
        assert!(
            said.contains(&format!("astral.score.play: {wanted}")),
            "{cues}: {said}"
        );
    }

    let many = format!(
        "(fn() local cues = {{}} for index = 1, {} do cues[index] = {{ haptics = {{ {{}} }} }} end return cues end)()",
        MAX_CUES + 1
    );
    assert!(problem(PLUGIN, &many).contains("give between 1 and 64 cues"));
    assert!(problem(PICKY, "{ { haptics = { {} } } }").contains("permission 'ui.haptics'"));
    assert!(
        problem(PICKY, "{ { node = 1, to = { scale = 2 } } }").contains("permission 'ui.patch'")
    );
    assert_eq!(recorded(&played).len(), 1, "a bad score starts nothing");

    astral_core::settings::pages::action(
        &format!("plugin:{PLUGIN}"),
        "sound-volume=0",
        std::sync::Arc::new(|| {}),
    );
    assert_eq!(
        eval(
            PLUGIN,
            "local score, reason = astral.score.play({ { sound = 'thud.mp3' } }) return tostring(score) .. ': ' .. reason"
        ),
        "nil: the addon's sounds are turned off"
    );
    eval(
        PLUGIN,
        "astral.score.play({ { sound = 'thud.mp3', haptics = { {} } } })",
    );
    let quiet = recorded(&played)[1].clone();
    assert_eq!(quiet["sounds"], json!([]));
    assert_eq!(quiet["vibration"].as_array().map(Vec::len), Some(1));

    let before = recorded(&stopped).len();
    lua_host::stop();
    assert_eq!(
        recorded(&stopped)[before..],
        [json!([PLUGIN, null])],
        "an addon that stops takes its scores along"
    );
    support::clear_platform();
}

const MOVED: i32 = 8801;
const NATIVE: i32 = 8802;
const WORKLET: u16 = 733;

const PROGRAM: [u32; 12] = [
    0x9524_55ed,
    1,
    7,
    0,
    75,
    75,
    75,
    75,
    0,
    0x3f80_0000,
    0x42c8_0000,
    0x4120_0000,
];

fn draw_nodes() {
    use astral_core::wire::children::wire_expand_child_edits;
    use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
    use astral_core::wire::out::{Out, PropertyOut};

    let mut out = Out::batch();
    out.create(NATIVE, b"view", 1);
    out.prop_words(WORKLET, &PROGRAM);
    out.create(MOVED, b"view", 0);
    let bytes = out.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let (mut count, mut length) = (0, 0);

    unsafe {
        assert_eq!(
            wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count),
            0
        );
        let rewritten = wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut length,
        );
        assert!(rewritten.is_null());
    }

    springs::observe(&bytes, &spans[..count], WORKLET);
}

fn moves() -> bool {
    springs::take_batch(WORKLET)
        .map(astral_core::wire::out::Out::discard)
        .is_some()
}

#[test]
fn node_changes_wait_in_the_core_until_their_frame() {
    let root = support::work("score-pictures");
    addon(&root, PLUGIN, "'ui.patch'");
    let played = recorder::<Value>();
    let record = played.clone();
    on("playScore", move |arguments| {
        let score = serde_json::from_str(arguments[0].as_str().expect("a score")).expect("json");
        record.lock().expect("played").push(score);
        json!(true)
    });
    on("stopAudio", |_| Value::Null);
    start_host(&root, developer_settings(&root), None);
    springs::reset();
    draw_nodes();

    let shake = format!(
        "shake = astral.score.play({{ {{ time = 90, node = {MOVED}, to = {{ translate_x = 0 }} }}, {{ node = {MOVED}, to = {{ translate_x = 12 }} }} }})"
    );

    let number = || {
        let scores = recorded(&played);
        let last = scores.last().expect("a score");
        assert_eq!(last["pictures"], json!([0.0, 90.0]));

        last["id"].as_u64().expect("a number")
    };

    eval(PLUGIN, &shake);
    let first = number();
    assert!(!moves(), "nothing moves before its frame");
    assert!(show(first, 0));
    assert!(moves());
    assert!(!show(first, 0), "a change is sent once");
    eval(PLUGIN, "shake:stop()");
    assert!(!show(first, 1), "a stopped score moves nothing");

    eval(PLUGIN, &shake);
    let second = number();
    assert!(show(second, 0));
    lua_host::stop();
    assert!(
        !show(second, 1),
        "a score ends in the middle with its addon"
    );

    start_host(&root, developer_settings(&root), None);

    let refused = |cue: &str| {
        eval(
            PLUGIN,
            &format!("return select(2, astral.score.play({{ {cue} }}))"),
        )
    };

    let before = recorded(&played).len();
    assert_eq!(
        refused(&format!("{{ node = {NATIVE}, to = {{ scale = 2 }} }}")),
        "the node already runs one of Phoenix's own animations"
    );
    assert_eq!(
        refused(&format!("{{ node = {MOVED}, to = {{ width = 20 }} }}")),
        "a colour or size needs a `from` value the first time"
    );
    assert_eq!(recorded(&played).len(), before);
    eval(
        PLUGIN,
        &format!(
            "astral.score.play({{ {{ node = {MOVED}, from = {{ width = 10 }}, to = {{ width = 20 }} }}, {{ time = 50, node = {MOVED}, to = {{ width = 10 }} }} }})"
        ),
    );
    assert_eq!(recorded(&played).len(), before + 1);
    support::stop_host();
    springs::reset();
}

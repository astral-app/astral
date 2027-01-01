use astral_phone::timeline::{Edit, Playing, Track, edited, read};
use astral_phone::web_answers::WebReply;
use astral_phone::web_answers::{Known, find};
use astral_phone::{Heard, Setup, Simulator, write_scenario};
use serde_json::{Value, json};

const NOW_MS: f64 = 1_790_000_000_000.0;
const ADDRESS: &str = "https://api.example.com/people";

const RECORDED: &str = r#"name = "A walk"

[[steps]]
push = "studio.probe"

[[steps]]
receive = "TYPING_START"
data = "{\"user_id\":\"1\"}"
at = 0.5

[[steps]]
press = "nav.back"
at = 1.2

[[steps]]
wait = "id:nav.home"

[[steps]]
pause = 2.0

[[steps]]
answer = "https://api.example.com/people"
status = 200
body = "[[steps]]\n"
at = 4.0
"#;

fn changed_lines(before: &str, after: &str) -> Vec<(String, String)> {
    assert_eq!(before.lines().count(), after.lines().count(), "{after}");

    before
        .lines()
        .zip(after.lines())
        .filter(|(before, after)| before != after)
        .map(|(before, after)| (before.to_owned(), after.to_owned()))
        .collect()
}

fn pair(before: &str, after: &str) -> (String, String) {
    (before.to_owned(), after.to_owned())
}

#[test]
fn a_recording_is_read_as_blocks_on_four_tracks() {
    let timeline = read(RECORDED).expect("a timeline");
    let blocks: Vec<(Track, &str, f64, f64, bool)> = timeline
        .blocks
        .iter()
        .map(|block| {
            (
                block.track,
                block.kind.as_str(),
                block.at,
                block.seconds,
                block.placed,
            )
        })
        .collect();

    assert_eq!(timeline.name, "A walk");
    assert_eq!(
        blocks,
        [
            (Track::Time, "push", 0.0, 0.0, false),
            (Track::Network, "receive", 0.5, 0.0, true),
            (Track::Taps, "press", 1.2, 0.0, true),
            (Track::Time, "wait", 1.2, 0.0, false),
            (Track::Time, "pause", 1.2, 2.0, false),
            (Track::Network, "answer", 4.0, 0.0, true),
        ]
    );
}

#[test]
fn a_moved_block_changes_only_its_time() {
    let behind_the_tap = Edit::Move {
        block: 1,
        at: 1.5,
        later: false,
    };

    let moved = edited(RECORDED, &behind_the_tap).expect("moved");

    let back = Edit::Move {
        block: 1,
        at: 0.5,
        later: false,
    };

    assert_eq!(
        changed_lines(RECORDED, &moved),
        [pair("at = 0.5", "at = 1.5")]
    );
    assert_eq!(edited(&moved, &back).expect("moved back"), RECORDED);
}

#[test]
fn later_blocks_can_come_along() {
    let later = Edit::Move {
        block: 2,
        at: 2.2,
        later: true,
    };

    let moved = edited(RECORDED, &later).expect("moved");

    assert_eq!(
        changed_lines(RECORDED, &moved),
        [pair("at = 1.2", "at = 2.2"), pair("at = 4.0", "at = 5.0")]
    );
}

#[test]
fn a_pause_stretches_and_a_block_is_copied_and_taken_out() {
    let stretched = edited(
        RECORDED,
        &Edit::Stretch {
            block: 4,
            seconds: 3.5,
        },
    )
    .expect("stretched");
    assert_eq!(
        changed_lines(RECORDED, &stretched),
        [pair("pause = 2.0", "pause = 3.5")]
    );
    assert!(
        edited(
            RECORDED,
            &Edit::Stretch {
                block: 2,
                seconds: 1.0
            }
        )
        .is_err()
    );

    let copied = edited(RECORDED, &Edit::Copy { block: 1, at: 6.0 }).expect("copied");
    assert!(copied.starts_with(RECORDED), "{copied}");
    let blocks = read(&copied).expect("a timeline").blocks;
    assert_eq!((blocks[6].kind.as_str(), blocks[6].at), ("receive", 6.0));
    assert_eq!(
        edited(&copied, &Edit::Remove { block: 6 }).expect("taken out"),
        RECORDED
    );
}

fn phone(name: &str) -> (Simulator, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("astral-timeline-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder");
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
    simulator.keep_journal(true);

    let capture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/screens/flow.bin"
    );
    simulator
        .add_screen("flow", &std::fs::read(capture).expect("a capture"))
        .expect("a screen");

    simulator.boot();
    simulator.tick(NOW_MS);

    (simulator, root)
}

#[test]
fn a_recorded_session_keeps_its_times_and_opens_unchanged() {
    let (mut simulator, root) = phone("recorded");
    let typing = |who: &str| json!({ "op": 0, "t": "TYPING_START", "d": { "user_id": who } });
    simulator.gateway(typing("1"));
    simulator.tick(NOW_MS + 100.0);
    simulator.tick(NOW_MS + 1100.0);
    simulator.gateway(typing("2"));
    simulator.tick(NOW_MS + 1600.0);
    simulator.tick(NOW_MS + 61_600.0);
    simulator.gateway(typing("3"));
    simulator.tick(NOW_MS + 61_650.0);

    let heard = Heard {
        reply: WebReply {
            url: ADDRESS.to_owned(),
            status: 200,
            body: "[]".to_owned(),
        },
        at_ms: NOW_MS + 1700.0,
    };

    let written = write_scenario(simulator.journal(), &[heard], "walk", "", 1, u64::MAX);
    let _ = std::fs::remove_dir_all(&root);
    let timeline = read(&written.text).expect("a timeline");
    let placed: Vec<(&str, f64)> = timeline
        .blocks
        .iter()
        .filter(|block| block.placed)
        .map(|block| (block.kind.as_str(), block.at))
        .collect();

    assert_eq!(written.missed, Vec::<String>::new());
    assert_eq!(
        placed,
        [
            ("receive", 0.5),
            ("receive", 2.0),
            ("answer", 2.1),
            ("receive", 5.1)
        ],
        "{}",
        written.text
    );

    let still = Edit::Move {
        block: timeline
            .blocks
            .iter()
            .position(|block| block.kind == "answer")
            .expect("the answer"),
        at: 2.1,
        later: false,
    };

    assert_eq!(
        edited(&written.text, &still).expect("the same"),
        written.text
    );
}

#[test]
fn a_played_timeline_does_each_block_at_its_time() {
    const PLAYED: &str = "name = 'Played'\n\n[[steps]]\nreceive = 'TYPING_START'\ndata = '{}'\nat = 0.4\n\n[[steps]]\nanswer = 'https://api.example.com/people'\nbody = 'later'\nat = 0.8\n\n[[steps]]\npress = 'nothing.has.this.name'\nseconds = 0.5\nat = 1.0\n\n[[steps]]\nback = true\n";
    let (mut simulator, root) = phone("played");
    let asked = json!({ "url": ADDRESS });
    let mut playing = Playing::new(PLAYED, "studio.none").expect("a test");
    let mut seen = Vec::new();

    for step in 0..20 {
        playing.advance(&mut simulator, NOW_MS + f64::from(step) * 100.0);
        let progress = playing.progress();
        seen.push((progress.done.len(), matches!(find(&asked), Known::Now(_))));
    }

    let _ = std::fs::remove_dir_all(&root);
    let progress = playing.progress();

    assert_eq!(seen[3], (0, false));
    assert_eq!(seen[4], (1, false));
    assert_eq!(seen[8], (2, true));
    assert_eq!(seen[14], (2, true));
    assert_eq!(seen[15], (3, true));
    assert!(!progress.playing);
    assert_eq!(progress.done.len(), 3);
    assert!(progress.done[2].problem.is_some());
}

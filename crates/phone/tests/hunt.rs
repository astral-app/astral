use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use astral_core::discord::cache;
use astral_core::lua::fn_keyword::desugar;
use astral_phone::addon_test::{AddonTest, Progress, Rules, Standing};
use astral_phone::hunt::shorten::Shortening;
use astral_phone::hunt::{Attempt, Deed, Hunt};
use astral_phone::judge::trial::{Trial, Trying};
use astral_phone::{Setup, Simulator, step_name, write_hunted_phone_test, write_hunted_test};
use astral_world::World;
use serde_json::{Value, json};

const PLUGIN: &str = "studio.hunted";
const NOW_MS: f64 = 1_790_000_000_000.0;
const SEEDS: [u64; 5] = [1, 7, 42, 99, 12345];
const TRIALS_AT_ONCE: usize = 50;
const MOST_TRIALS: usize = 3000;
const CLEAN_TRIALS: usize = 500;
const MOST_STEPS: usize = 3;
const SOON: usize = 100;
const FEW_TRIALS: usize = 10;

const MANIFEST: &str = r#"schema = 1
id = "studio.hunted"
name = "Hunted"
version = "1.0.0"
description = "Has a bug."
main = "main.lua"
permissions = ["events.gateway", "gateway", "gateway.send", "ui.patch", "events.messages", "discord.messages", "discord.messages.content", "storage", "network"]
network_hosts = ["api.example.com"]

[[authors]]
name = "adrian"
id = "224617799434108928"
"#;

fn hunted(name: &str) -> (Simulator, PathBuf) {
    phone_with(name, |folder| {
        std::fs::create_dir_all(folder).expect("a folder");
        std::fs::write(folder.join("manifest.toml"), MANIFEST).expect("a manifest");
        std::fs::copy(
            format!("{}/tests/hunted/{name}.lua", env!("CARGO_MANIFEST_DIR")),
            folder.join("main.lua"),
        )
        .expect("a plugin");
    })
}

fn phone_with(name: &str, install: impl FnOnce(&Path)) -> (Simulator, PathBuf) {
    phone_at(NOW_MS, |_| Value::Null, name, install)
}

pub fn phone_at(
    now_ms: f64,
    answer: fn(&Value) -> Value,
    name: &str,
    install: impl FnOnce(&Path),
) -> (Simulator, PathBuf) {
    let root = std::env::temp_dir().join(format!("astral-hunt-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let plugins = root.join("plugins");
    std::fs::create_dir_all(&plugins).expect("a folder");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");
    install(&plugins.join(name));
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": now_ms, "scene": "lounge",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, answer).expect("a phone");
    simulator.boot();
    simulator.tick(now_ms);

    (simulator, root)
}

pub fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");

    for entry in std::fs::read_dir(from).expect("a folder").flatten() {
        let name = entry.file_name();

        if name == "signature" || name == "main.luac" {
            continue;
        }

        if entry.path().is_dir() {
            copy_all(&entry.path(), &to.join(name));
        } else {
            std::fs::copy(entry.path(), to.join(name)).expect("a copy");
        }
    }
}

/// `HUNT=folder TRIALS=2000 whizzler test -p astral-phone --test hunt released -- --ignored --nocapture`
#[test]
#[ignore = "hunts a released addon for as long as it is told to"]
fn released() {
    let name = std::env::var("HUNT").expect("HUNT names a plugin folder");
    let trials = std::env::var("TRIALS")
        .ok()
        .and_then(|trials| trials.parse().ok())
        .unwrap_or(CLEAN_TRIALS);
    let source = released_folder(&name);
    let id = id_in(&source);
    let (mut simulator, root) = phone_with(&name, |folder| copy_all(&source, folder));
    add_screens(&mut simulator);
    let begun = Instant::now();

    match Hunt::begin(&mut simulator, &id, SEEDS[0]) {
        Err(problem) => println!("{name}: {problem}"),
        Ok(mut hunt) => {
            hunt.step(&mut simulator, trials);
            let tests: Vec<Value> = hunt
                .crashes()
                .map(|crash| write_hunted_test(&crash.attempt, &crash.failure.message))
                .map(|written| json!(written.missed.is_empty().then_some(written.text)))
                .collect();
            let steps: Vec<Value> = hunt
                .crashes()
                .map(|crash| {
                    json!(
                        crash
                            .attempt
                            .deeds
                            .iter()
                            .map(step_name)
                            .collect::<Vec<_>>()
                    )
                })
                .collect();
            let mut report = json!(hunt.report());

            for (at, (test, steps)) in tests.into_iter().zip(steps).enumerate() {
                report["crashes"][at]["test"] = test;
                report["crashes"][at]["steps"] = steps;
            }

            report["id"] = json!(id);
            report["missed"] = json!(report["missed"].as_array().map_or(0, Vec::len));
            report["name"] = json!(name);
            report["seconds"] = json!(begun.elapsed().as_secs());
            println!("REPORT {report}");
        }
    }

    let _ = std::fs::remove_dir_all(root);
}

/// `ADDON=folder LEFT_OUT=line cargo nextest run -p astral-phone --test phone out_of_date -- --ignored --nocapture`
/// leaves out the refresh in that line of its main.lua.
#[test]
#[ignore = "judges a released addon"]
fn out_of_date() {
    let name = std::env::var("ADDON").expect("ADDON names a plugin folder");
    let left_out = std::env::var("LEFT_OUT")
        .ok()
        .and_then(|line| line.parse::<usize>().ok());
    let source = released_folder(&name);
    let id = id_in(&source);
    let (mut simulator, root) = phone_with(&name, |folder| {
        copy_all(&source, folder);

        if let Some(line) = left_out {
            leave_out(&folder.join("main.lua"), line);
        }
    });
    add_screens(&mut simulator);
    let begun = Instant::now();
    let mut trying = Trying::begin(&mut simulator, &id, &Trial::OldInformation).expect("a trial");

    while !trying.report().is_done() {
        trying.step(&mut simulator);
    }

    println!(
        "REPORT {name} {left_out:?} {} s {}",
        begun.elapsed().as_secs(),
        json!(trying.report())
    );
    let _ = std::fs::remove_dir_all(root);
}

fn leave_out(main: &Path, line: usize) {
    let source = std::fs::read_to_string(main).expect("a source");
    let changed: Vec<String> = source
        .lines()
        .enumerate()
        .map(|(at, text)| {
            if at + 1 == line {
                text.replace("astral.ui.refresh(", "print(")
            } else {
                text.to_owned()
            }
        })
        .collect();

    std::fs::write(main, changed.join("\n")).expect("a changed source");
}

pub fn id_in(addon: &Path) -> String {
    std::fs::read_to_string(addon.join("manifest.toml"))
        .expect("a manifest")
        .lines()
        .find_map(|line| line.strip_prefix("id = "))
        .expect("an id")
        .trim_matches('"')
        .to_owned()
}

pub fn add_screens(simulator: &mut Simulator) {
    for name in astral_phone::hunt::captures() {
        add_screen(simulator, name);
    }
}

fn add_screen(simulator: &mut Simulator, name: &str) {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/web/screens")
            .join(format!("{name}.bin")),
    )
    .expect("a captured screen");
    simulator.add_screen(name, &bytes).expect("a screen");
}

#[test]
fn many_screens_do_not_hold_up_a_good_guess() {
    finds_soon("magic_word");
}

#[test]
fn many_screens_do_not_hold_up_a_plain_event() {
    finds_soon("being_mentioned");
}

/// What the addon says when it fails on a new phone, without line numbers.
fn failure_of(name: &str, files: &BTreeMap<String, String>, attempt: &Attempt) -> String {
    let source = released_folder("message-latency");
    let id = id_in(&source);
    let (mut simulator, root) = phone_with(name, |folder| {
        copy_all(&source, folder);

        for (path, text) in files {
            std::fs::write(folder.join(path), text).expect("a file");
        }
    });
    add_screens(&mut simulator);
    let mut hunt = Hunt::begin(&mut simulator, &id, SEEDS[0]).expect("a hunt");
    let failure = hunt
        .try_out(&mut simulator, attempt)
        .expect("a failure on a new phone");
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);

    failure
        .message
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_ascii_digit())
        .collect()
}

#[test]
fn a_failing_addon_is_cut_down_to_the_lines_that_matter() {
    let source = released_folder("message-latency");
    let id = id_in(&source);
    let broken = std::fs::read_to_string(source.join("main.lua"))
        .expect("the addon")
        .replace("data?.nonce", "data.nonce");
    let whole = BTreeMap::from([("main.lua".to_owned(), broken.clone())]);
    let attempt = Attempt {
        seed: 0,
        deeds: vec![Deed::Unstored],
    };
    let (mut simulator, root) = phone_with("shortened", |folder| {
        copy_all(&source, folder);
        std::fs::write(folder.join("main.lua"), &broken).expect("the broken addon");
    });
    add_screens(&mut simulator);
    let begun = Instant::now();
    let mut shortening =
        Shortening::begin(&mut simulator, &id, attempt.clone()).expect("a failing addon");
    let mut shortened = shortening.step(&mut simulator, 1);

    while !shortened.done {
        shortened = shortening.step(&mut simulator, 50);
    }

    println!(
        "{} of {} lines after {} tries in {:?}:\n{}",
        shortened.lines,
        shortened.lines_before,
        shortened.tries,
        begun.elapsed(),
        shortened.files["main.lua"]
    );
    shortening.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
    assert!(shortened.lines <= 12, "{:#?}", shortened.files);

    let expected = failure_of("whole", &whole, &attempt);
    assert!(expected.contains("index a nil value"), "{expected}");
    assert_eq!(failure_of("short", &shortened.files, &attempt), expected);
}

fn released_folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/addons/plugins")
        .join(name)
}

#[test]
fn nightly_finds_a_message_that_is_not_stored() {
    finds_soon("unstored_message");
}

fn finds_soon(name: &str) {
    let (mut simulator, root) = hunted(name);
    add_screens(&mut simulator);
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");
    let begun = Instant::now();

    for _ in 0..SOON / FEW_TRIALS {
        if hunt.crashes().next().is_some() {
            break;
        }

        hunt.step(&mut simulator, FEW_TRIALS);
    }

    let report = json!(hunt.report());
    println!("found with screens in {:?}", begun.elapsed());
    assert!(hunt.crashes().next().is_some(), "{report:#}");
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_crash_from_an_earlier_hunt_is_tried_first() {
    let (mut simulator, root) = hunted("being_mentioned");
    let mut earlier = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");

    for _ in 0..MOST_TRIALS / TRIALS_AT_ONCE {
        if earlier.crashes().next().is_some() {
            break;
        }

        earlier.step(&mut simulator, TRIALS_AT_ONCE);
    }

    let crash = earlier.crashes().next().expect("a crash").attempt.clone();
    let learned = earlier.learned();
    earlier.end(&mut simulator);
    assert!(!learned.is_empty());

    let mut later = Hunt::begin(&mut simulator, PLUGIN, SEEDS[1]).expect("a hunt");
    later.remember([vec![crash], learned].concat());
    later.step(&mut simulator, 1);

    assert_eq!(later.crashes().count(), 1, "{:#}", json!(later.report()));
    later.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn steps_that_lead_nowhere_new_are_dropped() {
    let (mut simulator, root) = hunted("being_mentioned");
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");
    hunt.step(&mut simulator, 1);
    let first = hunt.learned();
    hunt.remember(first.clone());
    hunt.step(&mut simulator, 1);

    assert_eq!(hunt.learned().len(), first.len());
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

fn finds(name: &str, line: usize, seed: u64) {
    let (mut simulator, root) = hunted(name);
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, seed).expect("a hunt");
    let begun = Instant::now();

    for _ in 0..MOST_TRIALS / TRIALS_AT_ONCE {
        if hunt.crashes().next().is_some() {
            break;
        }

        hunt.step(&mut simulator, TRIALS_AT_ONCE);
    }

    let report = json!(hunt.report());
    let crash = hunt
        .crashes()
        .next()
        .unwrap_or_else(|| panic!("{name} with seed {seed}: {report:#}"));
    let is_loop = crash.failure.message.contains("instruction budget");
    assert!(crash.failure.line == Some(line) || is_loop, "{report:#}");
    assert!(crash.attempt.deeds.len() <= MOST_STEPS, "{report:#}");
    assert_eq!(report["unrepeated"], json!([]), "{report:#}");
    println!("{name}: trial {} in {:?}", crash.trial, begun.elapsed());
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

macro_rules! hunts {
    ($($name:ident $line:literal),* $(,)?) => {
        $(
            mod $name {
                #[test]
                fn seed_1() {
                    super::finds(stringify!($name), $line, super::SEEDS[0]);
                }

                #[test]
                fn nightly_seed_7() {
                    super::finds(stringify!($name), $line, super::SEEDS[1]);
                }

                #[test]
                fn nightly_seed_42() {
                    super::finds(stringify!($name), $line, super::SEEDS[2]);
                }

                #[test]
                fn nightly_seed_99() {
                    super::finds(stringify!($name), $line, super::SEEDS[3]);
                }

                #[test]
                fn nightly_seed_12345() {
                    super::finds(stringify!($name), $line, super::SEEDS[4]);
                }
            }
        )*
    };
}

hunts! {
    video_call 4,
    unseen_dialog 4,
    partial_update 3,
    direct_message 3,
    magic_word 5,
    exact_length 6,
    setting_and_content 6,
    two_in_order 7,
    timer_after_delete 8,
    pattern_from_user 4,
    zero_slowmode 3,
    unicode_emoji 3,
    unseen_message 6,
    endless_loop 5,
    failing_start 1,
    being_mentioned 3,
    unlucky_number 3,
    fresh_unlucky_number 5,
    unlucky_bytes 4,
    unnamed_item 6,
    page_for_data 7,
    secret_answer 6,
    shaped_text 5,
}

/// An addon that never errors, but breaks a rule its author wrote down.
fn breaks_its_rule(name: &str, rule: &str) {
    let source = |file: &str| {
        let path = format!("{}/tests/ruled/{file}.lua", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).expect("a source")
    };

    let (mut simulator, root) = phone_with(name, |folder| {
        std::fs::create_dir_all(folder).expect("a folder");
        std::fs::write(
            folder.join("manifest.toml"),
            MANIFEST.replace("\"ui.patch\"", "\"ui.patch\", \"ui.insert\""),
        )
        .expect("a manifest");
        std::fs::write(folder.join("main.lua"), source(name)).expect("a plugin");
    });

    if name == "two_banners" {
        add_screen(&mut simulator, "flow");
    }

    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");
    hunt.watch(
        &mut simulator,
        "tests/phone/rules.lua",
        &source(&format!("{name}-rules")),
    )
    .expect("a rule");
    let begun = Instant::now();

    for _ in 0..MOST_TRIALS / TRIALS_AT_ONCE {
        if hunt.crashes().next().is_some() {
            break;
        }

        hunt.step(&mut simulator, TRIALS_AT_ONCE);
    }

    let report = json!(hunt.report());
    let crash = hunt
        .crashes()
        .next()
        .unwrap_or_else(|| panic!("{name}: {report:#}"));
    assert_eq!(crash.failure.stage, "rule", "{report:#}");
    assert!(crash.failure.message.ends_with(rule), "{report:#}");
    assert!(crash.attempt.deeds.len() <= MOST_STEPS, "{report:#}");
    println!("{name}: trial {} in {:?}", crash.trial, begun.elapsed());
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn finds_a_count_below_zero() {
    breaks_its_rule("below_zero", "never fewer than no unread messages");
}

#[test]
fn nightly_finds_two_banners_at_once() {
    breaks_its_rule("two_banners", "one banner");
}

#[test]
fn finds_a_deleted_message_that_is_kept() {
    breaks_its_rule("deleted_but_kept", "a deleted message is not kept");
}

#[test]
fn finds_something_that_never_ends() {
    breaks_its_rule("never_done", "it stops being busy");
}

#[test]
fn finds_two_modes_that_exclude_each_other() {
    breaks_its_rule("both_modes", "compact and wide are never both on");
}

#[test]
fn a_rule_that_wants_to_press_something_is_refused() {
    let (mut simulator, root) = hunted("clean");
    let rules = Rules::read(
        &mut simulator,
        PLUGIN,
        "rules.lua",
        "phone.always('pressing', || -> phone.press('x') or true)",
    )
    .expect("a file")
    .as_mut()
    .map(|rules| rules.check(&mut simulator));
    assert_eq!(
        rules,
        Some(Standing::Broken(
            "A rule may only look at the phone".to_owned()
        ))
    );
    let _ = std::fs::remove_dir_all(root);
}

fn event(kind: &str, data: &Value) -> Deed {
    Deed::Gateway {
        event: json!({ "op": 0, "s": 1, "t": kind, "d": data }),
    }
}

#[test]
fn every_try_starts_from_the_same_discord() {
    let (mut simulator, root) = hunted("clean");
    let channel = simulator.channel().to_owned();
    let deleted = simulator.client().channels[&channel].clone();
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");
    let before = kept(&simulator, &channel);
    assert!(before.stored.is_some() && before.messages > 0);

    let nothing = Attempt {
        seed: 0,
        deeds: Vec::new(),
    };

    for deeds in [
        vec![event("CHANNEL_DELETE", &deleted)],
        vec![
            Deed::Say {
                text: "hello".to_owned(),
            },
            Deed::Open {
                route: "settings".to_owned(),
            },
        ],
    ] {
        let attempt = Attempt { seed: 0, deeds };
        hunt.try_out(&mut simulator, &attempt);
        assert_ne!(kept(&simulator, &channel), before, "{attempt:?}");
        hunt.try_out(&mut simulator, &nothing);
        assert_eq!(kept(&simulator, &channel), before, "{attempt:?}");
    }

    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

#[derive(Debug, PartialEq)]
struct Kept {
    stored: Option<Value>,
    known: bool,
    messages: usize,
    sent: usize,
}

fn kept(simulator: &Simulator, channel: &str) -> Kept {
    let count = |world: &World| world.messages.get(channel).map_or(0, BTreeMap::len);

    Kept {
        stored: cache::channel_name(channel).map(Value::from),
        known: simulator.client().channels.contains_key(channel),
        messages: count(simulator.client()),
        sent: count(simulator.server()),
    }
}

mod a_careful_plugin_has_no_crashes {
    #[test]
    fn seed_1() {
        super::finds_nothing(super::SEEDS[0]);
    }

    #[test]
    fn seed_7() {
        super::finds_nothing(super::SEEDS[1]);
    }

    #[test]
    fn seed_42() {
        super::finds_nothing(super::SEEDS[2]);
    }
}

mod a_careful_request_has_no_crashes {
    #[test]
    fn seed_1() {
        super::finds_nothing_in("careful_request", super::SEEDS[0]);
    }

    #[test]
    fn seed_7() {
        super::finds_nothing_in("careful_request", super::SEEDS[1]);
    }
}

fn finds_nothing(seed: u64) {
    finds_nothing_in("clean", seed);
}

fn finds_nothing_in(name: &str, seed: u64) {
    let (mut simulator, root) = hunted(name);
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, seed).expect("a hunt");
    let begun = Instant::now();
    hunt.step(&mut simulator, CLEAN_TRIALS);
    let report = json!(hunt.report());
    println!(
        "{CLEAN_TRIALS} trials in {:?}, {} of {} ways",
        begun.elapsed(),
        report["taken"],
        report["ways"]
    );
    assert_eq!(report["crashes"], json!([]), "{report:#}");
    assert_eq!(report["unrepeated"], json!([]));
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_seed_always_hunts_the_same_way() {
    let (mut simulator, root) = hunted("clean");

    let mut hunt_again = || {
        let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[1]).expect("a hunt");
        hunt.step(&mut simulator, TRIALS_AT_ONCE * 4);
        let report = json!(hunt.report());
        hunt.end(&mut simulator);
        report
    };

    assert_eq!(hunt_again(), hunt_again());
    let _ = std::fs::remove_dir_all(root);
}

fn crash_of(name: &str) -> Attempt {
    let (mut simulator, root) = hunted(name);
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[2]).expect("a hunt");

    for _ in 0..MOST_TRIALS / TRIALS_AT_ONCE {
        if hunt.crashes().next().is_some() {
            break;
        }

        hunt.step(&mut simulator, TRIALS_AT_ONCE);
    }

    let crash = hunt.crashes().next().expect("a crash").clone();
    let again = hunt.try_out(&mut simulator, &crash.attempt);
    assert_eq!(
        again.map(|again| again.message),
        Some(crash.failure.message)
    );
    hunt.end(&mut simulator);
    let _ = std::fs::remove_dir_all(root);

    crash.attempt
}

fn fails_as_a_test(name: &str) {
    let written = write_hunted_test(&crash_of(name), "");
    assert_eq!(written.missed, Vec::<String>::new());
    let folder = env!("CARGO_MANIFEST_DIR");
    let source =
        std::fs::read_to_string(format!("{folder}/tests/hunted/{name}.lua")).expect("a plugin");
    let test = written
        .text
        .replace("dofile(arg[1])", &format!("do\n{source}\nend"));

    for _ in 0..3 {
        let said = astral_pluto_vm::run_to_string(&desugar(test.as_bytes()), "=test");
        assert!(said.contains(": unlucky"), "{said}\n{test}");
    }
}

#[test]
fn an_unlucky_number_fails_as_a_test() {
    fails_as_a_test("unlucky_number");
}

#[test]
fn a_fresh_unlucky_number_fails_as_a_test() {
    fails_as_a_test("fresh_unlucky_number");
}

#[test]
fn released_engines_start_differently() {
    let source = b"print(math.random(0))";
    let mut drawn = [(); 3].map(|()| astral_pluto_vm::run_to_string(source, "=drawn"));
    drawn.sort();

    assert!(drawn.windows(2).all(|pair| pair[0] != pair[1]), "{drawn:?}");
}

#[test]
fn a_made_up_answer_fails_as_a_phone_test() {
    let (mut simulator, root) = hunted("unnamed_item");
    let mut hunt = Hunt::begin(&mut simulator, PLUGIN, SEEDS[0]).expect("a hunt");

    while hunt.crashes().next().is_none() && hunt.report().trials < MOST_TRIALS {
        hunt.step(&mut simulator, TRIALS_AT_ONCE);
    }

    let crash = hunt.crashes().next().expect("a crash").clone();
    hunt.end(&mut simulator);
    let written = write_hunted_phone_test(&crash.attempt, &crash.failure.message);
    assert_eq!(written.missed, Vec::<String>::new());
    let mut test = AddonTest::load(PLUGIN, "found-test.lua", &written.text).expect("a test");
    let mut now_ms = simulator.now_ms();

    let message = loop {
        match test.advance(&mut simulator) {
            Progress::Running { .. } => {
                now_ms += 50.0;
                simulator.tick(now_ms);
            }
            Progress::Passed => panic!("it passed:\n{}", written.text),
            Progress::Failed { message, .. } => break message,
        }
    };

    let failed = crash.failure.message.lines().next().unwrap_or_default();
    assert!(message.contains(failed), "{message}\n{}", written.text);
    let _ = std::fs::remove_dir_all(root);
}

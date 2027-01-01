use std::sync::{Arc, Mutex};
use std::time::Duration;

use astral_core::app::{complete_confirm, host, questions, recovery, visibility};
use astral_core::support::question::Question;
use astral_core::support::translations::tr;

use crate::support::AskingBridge;

#[test]
fn every_question_hears_only_its_own_answer() {
    let bridge = Arc::new(AskingBridge::default());
    host::set_bridge(bridge.clone());
    let heard = Arc::new(Mutex::new(Vec::new()));

    for title in ["Install", "Delete", "Unknown"] {
        let heard = heard.clone();
        let question = Question {
            title: title.to_owned(),
            ..Question::default()
        };
        questions::ask(&question, move |accepted| {
            heard.lock().expect("heard").push((title, accepted));
        });
    }

    let number = |title: &str| bridge.asked(title).expect("shown");

    complete_confirm(number("Install"), true);
    complete_confirm(number("Install"), false);
    complete_confirm(number("Unknown"), true);
    assert_eq!(*heard.lock().expect("heard"), [("Install", true)]);
    assert!(questions::any_open());

    complete_confirm(number("Delete"), false);
    assert_eq!(
        *heard.lock().expect("heard"),
        [("Install", true), ("Delete", false)]
    );
    assert!(!questions::any_open());
}

#[test]
fn a_start_in_the_background_asks_once_discord_is_seen() {
    let bridge = Arc::new(AskingBridge::default());
    host::set_bridge(bridge.clone());
    let title = tr("ASTRAL_RECOVERY_TITLE");

    visibility::set(false);
    recovery::prompt_recovery(3);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(bridge.asked(title), None);

    visibility::set(true);
    let asked = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        bridge.asked(title).is_some()
    });
    assert!(asked);
}

use std::sync::{Arc, Mutex};

use astral_core::app::{complete_confirm, host, questions};
use astral_core::support::question::Question;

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

use std::sync::{Arc, Mutex};

use astral_core::app::host::{self, Bridge, Reply, Request};
use astral_core::app::{complete_confirm, questions};
use serde_json::{Value, json};

#[derive(Default)]
struct AskingBridge {
    shown: Mutex<Vec<(u64, String)>>,
}

impl Bridge for AskingBridge {
    fn deliver(&self, _: &[u8]) {}

    fn request(&self, request: Request) -> Reply {
        let Request::Confirm { request, spec } = request else {
            return Reply::Unsupported;
        };

        let spec: Value = serde_json::from_str(spec).expect("question");
        let title = spec["title"].as_str().unwrap_or_default().to_owned();
        let known = title != "Unknown";
        self.shown.lock().expect("shown").push((request, title));
        Reply::Flag(known)
    }

    fn log(&self, _: &str) {}
}

#[test]
fn every_question_hears_only_its_own_answer() {
    let bridge = Arc::new(AskingBridge::default());
    host::set_bridge(bridge.clone());
    let heard = Arc::new(Mutex::new(Vec::new()));

    for title in ["Install", "Delete", "Unknown"] {
        let heard = heard.clone();
        questions::ask(&json!({ "title": title }), move |accepted| {
            heard.lock().expect("heard").push((title, accepted));
        });
    }

    let number = |title: &str| {
        let shown = bridge.shown.lock().expect("shown");
        shown
            .iter()
            .find(|(_, shown)| shown == title)
            .expect("shown")
            .0
    };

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

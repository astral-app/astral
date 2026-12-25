use std::collections::BTreeMap;

use astral_phone::delivery::{delivered, performed_by_page, pictures};
use astral_phone::{Frame, Tick};
use serde_json::json;

fn frame(tree: serde_json::Value) -> Frame {
    Frame {
        tree,
        page: 1,
        depth: 0,
        route: "flow",
        motion: None,
        taps: Vec::new(),
        holds: Vec::new(),
        spoken: BTreeMap::new(),
        activity: 0,
    }
}

#[test]
fn finds_every_stored_picture_a_frame_draws() {
    let frames = [frame(json!({
        "image": "phone:avatars/1.png",
        "children": [{"image": "phone:avatars/2.png"}, {"image": "https://cdn/x.png"}],
    }))];

    let found: Vec<String> = pictures(&frames).into_iter().collect();

    assert_eq!(found, ["avatars/1.png", "avatars/2.png"]);
}

#[test]
fn hands_requests_to_the_page_and_tells_the_studio_the_rest() {
    let tick = Tick {
        frames: vec![frame(json!({"image": "phone:a.png"}))],
        effects: vec![
            json!({"kind": "http", "request": 1}),
            json!({"kind": "note", "text": "hi"}),
            json!({"kind": "load", "name": "flow"}),
            json!({"kind": "cancelHttp", "request": 1}),
        ],
        next: Some(16.0),
    };

    let delivery = delivered(tick);

    assert_eq!(delivery.requests.len(), 3);
    assert_eq!(delivery.effects, [json!({"kind": "note", "text": "hi"})]);
    assert!(delivery.pictures.contains("a.png"));
    assert_eq!(delivery.next, Some(16.0));
    assert!(!performed_by_page(&json!({"kind": "haptic"})));
}

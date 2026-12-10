use astral_core::wire::capture::{CapturedScreen, Transition, decode, encode};

#[test]
fn captured_screens_round_trip_through_postcard() {
    let screen = CapturedScreen {
        properties: vec![Some("view".into()), None],
        batches: vec![vec![1, 2, 3], Vec::new()],
        flow: vec![Transition {
            label: "message-menu".into(),
            kind: "long".into(),
            x: 200.0,
            y: 620.5,
            from: 10,
            to: 12,
        }],
    };

    let bytes = encode(&screen).expect("encodes");
    assert_eq!(decode(&bytes).expect("decodes"), screen);
}

#[test]
fn truncated_screens_fail_to_decode() {
    let bytes = encode(&CapturedScreen {
        batches: vec![vec![7; 64]],
        ..CapturedScreen::default()
    })
    .expect("encodes");
    assert!(decode(&bytes[..bytes.len() / 2]).is_err());
}

#[test]
fn shipped_playground_captures_decode() {
    let screens =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/site/public/screens");
    let session = decode(&std::fs::read(screens.join("session.bin")).expect("session.bin"))
        .expect("session decodes");
    let flow =
        decode(&std::fs::read(screens.join("flow.bin")).expect("flow.bin")).expect("flow decodes");
    assert!(!session.batches.is_empty() && !session.properties.is_empty());
    assert!(
        flow.flow
            .iter()
            .any(|step| step.label == "message-menu" && step.kind == "long")
    );
}

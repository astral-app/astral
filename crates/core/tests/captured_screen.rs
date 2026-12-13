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
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/public/screens");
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

fn shipped_captures() -> Vec<(String, CapturedScreen)> {
    let screens =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/public/screens");
    let mut captures: Vec<(String, CapturedScreen)> = std::fs::read_dir(&screens)
        .expect("screens folder")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .map(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let screen = decode(&std::fs::read(&path).expect("capture")).expect("capture decodes");
            (name, screen)
        })
        .collect();
    captures.sort_by(|left, right| left.0.cmp(&right.0));
    captures
}

#[test]
fn every_device_captured_batch_summarises_to_its_end() {
    let captures = shipped_captures();
    assert!(captures.len() >= 5);

    for (name, screen) in captures {
        for (index, batch) in screen.batches.iter().enumerate() {
            let (ops, summary) = astral_core::wire::summary::summarise(batch);
            assert!(ops >= 0, "{name} batch {index} failed to summarise");
            assert!(
                summary.ends_with("\"complete\":true,\"overflow\":false}"),
                "{name} batch {index} stopped early"
            );
        }
    }
}

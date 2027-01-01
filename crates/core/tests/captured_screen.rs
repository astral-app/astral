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
fn shipped_studio_captures_decode() {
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

fn app_gradient() -> Vec<u32> {
    let mut colors = [0_u32; 8];
    let mut angle = 0.0;

    let count = unsafe {
        astral_core::wire::backdrop::astral_wire_app_gradient(
            colors.as_mut_ptr(),
            colors.len(),
            &mut angle,
        )
    };

    colors[..count].to_vec()
}

fn show_batch(batch: &[u8]) {
    let mut buffer = astral_core::wire::out::AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            batch.as_ptr(),
            batch.len(),
            &mut buffer,
        );
    }
}

fn show(screen: &CapturedScreen) {
    astral_core::wire::properties::resolve_names(&screen.properties);

    for batch in &screen.batches {
        show_batch(batch);
    }
}

#[test]
fn a_profile_gradient_never_becomes_the_app_theme() {
    use astral_core::wire::backdrop::take_gradient_changed;
    use astral_core::wire::out::{Out, PropertyOut};
    use astral_core::wire::tag::Op;

    const ROOT: i32 = 1;
    const SCREEN: i32 = 2;
    const PROFILE: i32 = 3;
    const THEME: i32 = 4;
    let gradient = astral_core::wire::properties::current().background_gradient;
    let profile_colors = [0xFF7A_4CC8, 0xFFA6_4CB8];
    let theme_colors = [0xFF0D_2B53, 0xFF27_0D53];

    let mut onyx = Out::batch();
    onyx.create(PROFILE, b"stack", 1);
    onyx.prop_gradient(gradient, 90.0, &profile_colors);
    onyx.create(SCREEN, b"stack", 0);
    onyx.put_children(SCREEN, &[PROFILE]);
    onyx.create(ROOT, b"view", 0);
    onyx.put_children(ROOT, &[SCREEN]);
    onyx.put_op(Op::SetRoot);
    onyx.put(&ROOT.to_le_bytes());
    show_batch(&onyx.to_vec());
    assert_eq!(app_gradient(), Vec::<u32>::new());
    take_gradient_changed();

    let mut themed = Out::batch();
    themed.create(THEME, b"stack", 1);
    themed.prop_gradient(gradient, 0.0, &theme_colors);
    themed.put_children(ROOT, &[THEME, SCREEN]);
    show_batch(&themed.to_vec());
    assert!(
        take_gradient_changed(),
        "addons draw again under a new theme"
    );
    assert_eq!(app_gradient(), theme_colors);
    show_batch(&themed.to_vec());
    assert!(!take_gradient_changed(), "the same theme changes nothing");

    let mut back_to_onyx = Out::batch();
    back_to_onyx.put_children(ROOT, &[SCREEN]);
    back_to_onyx.remove(&[THEME]);
    show_batch(&back_to_onyx.to_vec());
    assert_eq!(app_gradient(), Vec::<u32>::new());
}

#[test]
fn a_theme_switch_changes_the_app_theme_at_once() {
    use astral_core::wire::theme::{astral_wire_set_background_gradient, astral_wire_set_palette};

    let captures = shipped_captures();
    let (_, screen) = captures
        .iter()
        .find(|(name, _)| name == "session.bin")
        .expect("capture");

    let switch = |stops: &[u32]| {
        unsafe { astral_wire_set_background_gradient(stops.as_ptr(), stops.len()) };
        astral_core::wire::backdrop::note_recolored();
    };

    unsafe { astral_wire_set_palette(core::ptr::null(), core::ptr::null(), 0) };
    show(screen);
    let discords = app_gradient();
    switch(&[0xFF7A_1505, 0xFF00_6B3F]);
    let red = app_gradient();
    switch(&[0xFF1D_4E89, 0xFF10_2A43]);
    let blue = app_gradient();
    switch(&[]);

    assert_eq!(discords, [0xFF0D_2B53, 0xFF27_0D53]);
    assert_ne!(red, discords);
    assert_ne!(blue, red);
    assert_eq!(app_gradient(), discords);
}

#[test]
fn only_the_gradient_under_the_root_is_the_app_theme() {
    let captures = shipped_captures();

    let named = |wanted: &str| {
        &captures
            .iter()
            .find(|(name, _)| name == wanted)
            .expect("capture")
            .1
    };

    show(named("android.bin"));
    assert_eq!(app_gradient(), Vec::<u32>::new());

    for name in [
        "extras.bin",
        "extras4.bin",
        "extras6.bin",
        "session.bin",
        "sheets.bin",
    ] {
        show(named(name));
        assert_eq!(app_gradient(), [0xFF0D_2B53, 0xFF27_0D53], "{name}");
    }
}

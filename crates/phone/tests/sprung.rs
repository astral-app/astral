use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

const NOW_MS: f64 = 1_790_000_000_000.0;
const ID: &str = "studio.springs";
const MANIFEST: &str = "schema = 1\nid = \"studio.springs\"\nname = \"Springs\"\nversion = \"0.1.0\"\ndescription = \"Moves the message box.\"\nlicense = \"MPL-2.0\"\nmain = \"main.lua\"\npermissions = [\"ui.patch\", \"storage\"]\n\n[[authors]]\nname = \"you\"\n";

fn phone(name: &str) -> (Simulator, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("astral-sprung-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let addon = root.join("plugins").join(ID);
    std::fs::create_dir_all(&addon).expect("a folder");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");
    std::fs::write(addon.join("manifest.toml"), MANIFEST).expect("a manifest");
    std::fs::write(addon.join("main.lua"), "").expect("an addon");
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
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

fn view<'t>(tree: &'t Value, identifier: &str) -> Option<&'t Value> {
    if tree["props"]["accessibilityId"] == identifier {
        return Some(tree);
    }

    tree["children"]
        .as_array()?
        .iter()
        .find_map(|child| view(child, identifier))
}

#[test]
fn a_spring_moves_the_view_a_bit_each_frame_and_ends_on_its_target() {
    let (mut simulator, root) = phone("moves");
    let tree = simulator.phone().tree().expect("a screen");
    let node = view(&tree, "composer.gift").expect("the gift button")["id"]
        .as_i64()
        .expect("a number");
    let moved = astral_core::lua::host::eval(
        ID,
        &format!(
            "return tostring(astral.ui.animate({node}, {{ translate_x = 40, opacity = 1 }}, {{ stiffness = 200, damping = 12 }}, {{ translate_x = -60, opacity = 0 }}))"
        ),
    );
    assert!(moved.contains("true"), "{moved}");

    let mut places = Vec::new();

    for frame in 0..90 {
        simulator.tick(NOW_MS + 16.0 * f64::from(frame));
        let tree = simulator.phone().tree().expect("a screen");
        let props = &view(&tree, "composer.gift").expect("the gift button")["props"];
        places.push((
            props["translateX"].as_f64().unwrap_or_default(),
            props["opacity"].as_f64().unwrap_or(1.0),
        ));
    }

    let _ = std::fs::remove_dir_all(&root);
    let farthest = places.iter().map(|(x, _)| *x).fold(f64::MIN, f64::max);

    assert_eq!(places[0], (-60.0, 0.0));
    assert!(places[4].0 > -60.0 && places[4].0 < 40.0, "{places:?}");
    assert!(farthest > 50.0, "it swings past its end: {farthest}");
    assert_eq!(places[89], (40.0, 1.0));
}

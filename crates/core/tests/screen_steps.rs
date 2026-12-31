use astral_core::app::screen_steps::restore;
use astral_core::wire::rewrite::{steps_off, turn_steps_off};

#[test]
fn a_step_stays_off_only_for_the_same_builds() {
    let state = std::env::temp_dir().join(format!("astral-screen-steps-{}", std::process::id()));
    std::fs::create_dir_all(&state).expect("state folder");
    let saved = "build = \"361 other\"\noff = [\"mentions\"]\n";
    std::fs::write(state.join("screen-steps.toml"), saved).expect("saved steps");

    restore(&state, "361", "abc");
    assert!(steps_off().is_empty());

    let saved = "build = \"361 abc\"\noff = [\"mentions\", \"unknown\"]\n";
    std::fs::write(state.join("screen-steps.toml"), saved).expect("saved steps");
    restore(&state, "361", "abc");
    assert_eq!(steps_off(), ["mentions"]);

    turn_steps_off(&["emoji".to_owned()]);
    assert_eq!(steps_off(), ["emoji", "mentions"]);
    let _ = std::fs::remove_dir_all(&state);
}

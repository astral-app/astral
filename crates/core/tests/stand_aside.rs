use astral_core::app::stand_aside::{may_start, question, try_again};
use astral_core::diagnostics::launch_guard::Build;

const LAUNCHES_BEFORE_STANDING_ASIDE: usize = 5;

#[test]
fn discord_opens_without_astral_until_someone_asks_for_it() {
    let root = std::env::temp_dir().join(format!("astral-stand-aside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state = root.to_string_lossy().into_owned();

    let build = Build {
        astral: "0.60.0 abc".into(),
        discord: "300.0 (1)".into(),
    };

    for _ in 0..LAUNCHES_BEFORE_STANDING_ASIDE {
        assert!(may_start(&state, &build));
    }

    assert!(!may_start(&state, &build));
    assert!(!may_start(&state, &build));
    assert!(try_again(&state));
    assert!(may_start(&state, &build));

    let question = question(&["en-US".to_owned()]);
    assert_eq!(question.confirm, "Try astral Again");
    assert_eq!(question.cancel, "Keep It Off");

    std::fs::remove_dir_all(root).unwrap();
}

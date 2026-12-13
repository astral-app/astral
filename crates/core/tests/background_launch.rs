use astral_core::app::background::{launch_platform_task, set_platform_launch};

fn launched() -> bool {
    true
}

#[test]
fn platform_launch_runs_once_registered() {
    assert_eq!(launch_platform_task(), None);
    set_platform_launch(launched);
    assert_eq!(launch_platform_task(), Some(true));
}

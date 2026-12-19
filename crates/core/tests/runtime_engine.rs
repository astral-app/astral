use astral_core::app::launch::{runtime_engine, runtime_mode};

#[test]
fn the_engine_reads_starting_until_the_readiness_check_answers() {
    assert_eq!(runtime_engine(""), "starting");
    assert_eq!(runtime_engine("ready"), "react-native");
    assert_eq!(runtime_mode()["launchClientKept"], false);
}

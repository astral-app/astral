use std::collections::BTreeMap;

use astral_core::plugins::package::ApiVersion;
use astral_tools_checks::introduced::keep_recorded;

fn version(text: &str) -> ApiVersion {
    ApiVersion::parse(text).expect("valid version")
}

#[test]
fn recorded_versions_survive_pruned_release_history() {
    let found = BTreeMap::from([
        ("astral.ui.motion".to_string(), ApiVersion::default()),
        ("astral.task.yield".to_string(), version("0.8.0")),
        ("astral.new.thing".to_string(), version("0.11.0")),
    ]);
    let recorded = "\"0.8.0\" = [\"astral.task.yield\"]\n\"0.4.0\" = [\"astral.ui.motion\"]\n\"0.2.0\" = [\"astral.gone\"]\n";

    let kept = keep_recorded(found, recorded);

    assert_eq!(kept["astral.ui.motion"], version("0.4.0"));
    assert_eq!(kept["astral.task.yield"], version("0.8.0"));
    assert_eq!(kept["astral.new.thing"], version("0.11.0"));
    assert!(!kept.contains_key("astral.gone"));
}

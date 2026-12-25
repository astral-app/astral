use std::collections::BTreeMap;

use astral_core::plugins::package::ApiVersion;
use astral_tools_checks::introduced::{keep_recorded, no_later_than_recorded, table};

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

#[test]
fn a_pruned_release_never_raises_what_an_addon_needs() {
    let found = BTreeMap::from([
        ("astral.messages.hook".to_string(), version("0.19.0")),
        (":wait".to_string(), version("0.19.0")),
        ("astral.task.yield".to_string(), ApiVersion::default()),
    ]);
    let recorded =
        "\"0.18.0\" = [\":wait\", \"astral.messages.hook\"]\n\"0.8.0\" = [\"astral.task.yield\"]\n";

    let needed = no_later_than_recorded(found, recorded);

    assert_eq!(needed["astral.messages.hook"], version("0.18.0"));
    assert_eq!(needed[":wait"], version("0.18.0"));
    assert_eq!(needed["astral.task.yield"], ApiVersion::default());
}

#[test]
fn methods_are_recorded_next_to_functions() {
    let found = BTreeMap::from([
        (":wait".to_string(), version("0.18.0")),
        ("astral.messages.hook".to_string(), version("0.18.0")),
    ]);

    assert_eq!(
        table(&found),
        "\"0.18.0\" = [\":wait\", \"astral.messages.hook\"]\n"
    );
}

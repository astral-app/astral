use astral_service::role_connection::{matches, metadata, registered};
use astral_service::roles::{Contribution, Standing};
use serde_json::json;

#[test]
fn discord_answers_with_text_for_the_same_values() {
    let sent = metadata(Standing {
        contribution: Contribution::default(),
        sponsor: true,
        answers: 2,
        hours: 312,
    });
    let stored = json!({"addon_developer": "0", "contributor": "0", "sponsor": "1", "answers": "2", "hours": "312"});
    assert!(matches(&json!({ "metadata": stored }), &sent));
}

#[test]
fn someone_can_hold_both_contribution_roles() {
    let sent = metadata(Standing {
        contribution: Contribution {
            addon_developer: true,
            contributor: true,
        },
        ..Standing::default()
    });
    assert_eq!(sent["addon_developer"], 1);
    assert_eq!(sent["contributor"], 1);
}

#[test]
fn a_dropped_or_changed_value_is_not_a_match() {
    let sent = metadata(Standing {
        sponsor: true,
        ..Standing::default()
    });

    for stored in [
        json!({}),
        json!({"addon_developer": "0", "contributor": "0", "sponsor": "0", "answers": "0"}),
        json!({"addon_developer": "0", "contributor": "0", "answers": "0"}),
    ] {
        assert!(!matches(&json!({ "metadata": stored }), &sent));
    }
}

#[test]
fn only_changed_conditions_are_registered_again() {
    let wanted = json!([
        {"key": "sponsor", "name": "Sponsor", "type": 7},
        {"key": "answers", "name": "Answers", "type": 2},
    ]);
    let held = json!([
        {"key": "answers", "name": "Answers", "type": 2, "name_localizations": null},
        {"key": "sponsor", "name": "Sponsor", "type": 7},
    ]);
    assert!(registered(&held, &wanted));
    assert!(!registered(&json!([held[0]]), &wanted));
    assert!(!registered(&json!([]), &wanted));
    assert!(!registered(&json!(null), &wanted));

    let mut renamed = held;
    renamed[1]["name"] = json!("Supporter");
    assert!(!registered(&renamed, &wanted));
}

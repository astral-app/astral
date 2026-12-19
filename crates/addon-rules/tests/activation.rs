use astral_addon_rules::activation_problems;

#[test]
fn every_trigger_kind_passes() {
    let entries = vec![
        "event:TYPING_START".to_owned(),
        "command:/remind-me".to_owned(),
        "command:wake".to_owned(),
        "screen:settings".to_owned(),
    ];
    assert!(activation_problems(&entries, None).is_empty());
}

#[test]
fn malformed_entries_and_start_are_reported() {
    let entries = vec![
        "typing".to_owned(),
        "event:".to_owned(),
        "event:typing_start".to_owned(),
        "command:/Wake".to_owned(),
        "screen:home".to_owned(),
    ];
    assert_eq!(activation_problems(&entries, Some("idle")).len(), 6);
    assert_eq!(activation_problems(&[], None).len(), 1);
}

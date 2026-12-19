use astral_addon_rules::activation_problems;

#[test]
fn gateway_events_pass() {
    let entries = vec![
        "gateway:TYPING_START".to_owned(),
        "gateway:MESSAGE_REACTION_ADD".to_owned(),
    ];
    assert!(activation_problems(&entries, None).is_empty());
}

#[test]
fn malformed_entries_and_start_are_reported() {
    let entries = vec![
        "typing".to_owned(),
        "gateway:".to_owned(),
        "gateway:typing_start".to_owned(),
    ];
    assert_eq!(activation_problems(&entries, Some("idle")).len(), 4);
    assert_eq!(activation_problems(&[], None).len(), 1);
}

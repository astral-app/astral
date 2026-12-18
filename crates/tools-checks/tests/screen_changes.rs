use astral_tools_checks::studio_screens::{changes, committed};

#[test]
fn a_capture_matches_itself_and_differs_from_another() {
    let session = committed("session").expect("the session capture");
    let social = committed("social").expect("the social capture");

    assert!(changes(&session, &session).is_empty());

    let found = changes(&session, &social);
    assert!(found.iter().any(|line| line.starts_with("batches: ")));
    assert!(found.iter().any(|line| line.starts_with("new ids: ")));
}

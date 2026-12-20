use astral_core::settings::pages::console::{spec, transcript_text};

#[test]
fn the_console_transcript_lists_each_run_with_its_result() {
    let entries = vec![
        ("return 1 + 1".to_owned(), "2".to_owned()),
        ("return astral.platform".to_owned(), "ios".to_owned()),
    ];

    assert_eq!(
        transcript_text(&entries),
        "> return 1 + 1\n2\n\n> return astral.platform\nios"
    );
    assert_eq!(transcript_text(&[]), "");
}

#[test]
fn the_console_sheet_ends_in_a_run_input() {
    let sheet = spec();
    let items = sheet["items"].as_array().unwrap();
    let input = items.last().unwrap();

    assert_eq!(input["type"], "input");
    assert_eq!(input["action"], "run");
    assert_eq!(sheet["footer"][0]["buttons"][0]["action"], "clear");
}

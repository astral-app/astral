use astral_service::signal::{code_from, description_fits, valid_code, valid_meeting_code};

#[test]
fn codes_use_the_unambiguous_alphabet() {
    let code = code_from(&[0, 1, 31, 32, 200, 255, 7, 8]);

    assert_eq!(code.len(), 8);
    assert!(valid_code(&code), "{code}");
    assert!(!code.contains(['0', '1', 'I', 'O']));
}

#[test]
fn only_eight_alphabet_characters_are_codes() {
    assert!(valid_code("ABCD2345"));
    assert!(!valid_code("ABCD234"));
    assert!(!valid_code("ABCD23450"));
    assert!(!valid_code("ABCD2340"));
    assert!(!valid_code("abcd2345"));
}

#[test]
fn descriptions_must_be_present_and_small() {
    assert!(description_fits("{\"type\":\"offer\",\"sdp\":\"v=0\"}"));
    assert!(!description_fits(""));
    assert!(!description_fits(&"a".repeat(16 * 1024 + 1)));
}

#[test]
fn a_page_may_only_choose_a_code_nobody_can_guess() {
    let meeting = "ABCD2345".repeat(4)[..26].to_owned();

    assert!(valid_code(&meeting) && valid_meeting_code(&meeting));
    assert!(!valid_meeting_code("ABCD2345"));
    assert!(!valid_meeting_code(&meeting.to_lowercase()));
}

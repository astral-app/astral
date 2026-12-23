const ERRORS: &[u8] = include_bytes!("syntax/errors.pluto");
const EXPECTED: &str = include_str!("syntax/errors.expected");

#[test]
fn syntax_errors_show_the_line_and_what_is_wrong() {
    let actual = astral_pluto_vm::run_to_string(ERRORS, "@errors.pluto");

    for (found, wanted) in actual.lines().zip(EXPECTED.lines()) {
        assert_eq!(found, wanted);
    }

    assert_eq!(actual.lines().count(), EXPECTED.lines().count());
}

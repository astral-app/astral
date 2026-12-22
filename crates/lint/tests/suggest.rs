use astral_lint::suggest::{closest, hint};

#[test]
fn finds_the_name_that_was_meant() {
    let names = ["toast", "sheet", "insert", "message_background"];

    assert_eq!(closest("tosat", names), Some("toast"));
    assert_eq!(closest("inset", names), Some("insert"));
    assert_eq!(closest("Sheet", names), Some("sheet"));
    assert_eq!(
        closest("messageBackground", names),
        Some("message_background")
    );
}

#[test]
fn stays_silent_without_one_clear_answer() {
    assert_eq!(closest("banana", ["toast", "sheet"]), None);
    assert_eq!(closest("cat", ["car", "can"]), None);
    assert_eq!(closest("set", ["get"]), Some("get"));
    assert_eq!(closest("id", ["on_stop", "api"]), None);
    assert_eq!(closest("a", ["b"]), None);
    assert_eq!(closest("toast", ["toast"]), None);
}

#[test]
fn a_hint_is_a_question_or_nothing() {
    assert_eq!(hint("tosat", ["toast"]), "; did you mean 'toast'?");
    assert_eq!(hint("banana", ["toast"]), "");
}

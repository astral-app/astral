use astral_function_finder::{Fit, find};

fn calls(question: &str) -> Vec<String> {
    find(question)
        .expect("the question is readable")
        .into_iter()
        .map(|found| found.call)
        .collect()
}

#[test]
fn an_id_and_a_time_find_the_timestamp_of_a_snowflake() {
    let found = calls(r#""175928847299117063" -> 1462015105796"#);

    assert_eq!(
        found[0],
        r#"astral.snowflake.timestamp("175928847299117063")"#
    );
}

#[test]
fn inputs_may_come_in_another_order_than_the_function_takes_them() {
    let found = calls("\"b\", { \"a\", \"b\" } -> true\n\"c\", { \"a\", \"b\" } -> false");

    assert_eq!(found[0], r#"astral.list.contains({ "a", "b" }, "b")"#);
}

#[test]
fn a_value_that_the_example_leaves_out_is_filled_in() {
    let found = calls("\"a-b\" -> \"a b\"\n\"x-y-z\" -> \"x y z\"");

    assert!(
        found
            .iter()
            .take(3)
            .any(|call| call == r#"string.replace("a-b", "-", " ")"#),
        "{found:?}"
    );
}

#[test]
fn a_table_that_only_holds_the_wanted_fields_is_marked() {
    let found = find(r#""https://discord.com/app?x=1" -> { host = "discord.com", path = "/app" }"#)
        .expect("the question is readable");

    assert_eq!(found[0].path, "url.parse");
    assert_eq!(found[0].fit, Fit::Partial);
}

#[test]
fn unreadable_questions_say_what_to_write() {
    for (question, wanted) in [
        ("", "Write an input, then ->"),
        ("\"a\"", "Write an input, then ->"),
        ("\"a\" ->", "Write the answer you want"),
        ("hello -> \"HELLO\"", "Put text in quotes: \"hello\""),
        ("1 -> 2\n1, 2 -> 3", "the same number of inputs"),
    ] {
        let error = find(question).expect_err(question);
        assert!(error.contains(wanted), "{question}: {error}");
    }
}

#[test]
fn an_arrow_in_a_text_is_part_of_the_text() {
    let found = calls(r#""a -> b" -> 6"#);

    assert!(found.iter().any(|call| call.starts_with("string.len")));
}

#[test]
fn an_example_that_runs_forever_ends() {
    assert!(find("(fn() while true do end end)() -> 1").is_err());
    assert!(find("string.rep(\"x\", 1 << 40) -> 1").is_err());
}

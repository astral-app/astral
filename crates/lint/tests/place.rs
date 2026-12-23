use astral_lint::place::{Refusal, Want, place};

fn number(field: &str, value: f64) -> Want {
    Want::Number {
        field: field.to_owned(),
        value,
    }
}

fn edge(edge: usize, value: f64) -> Want {
    Want::Edge { edge, value }
}

fn edited(source: &str, wants: &[Want]) -> Result<String, Refusal> {
    let offset = source.find('{').expect("a table");

    place(source, offset, wants).map(|placed| placed.source)
}

#[test]
fn only_the_number_changes() {
    assert_eq!(
        edited(
            "return { type = \"view\", width = 40, -- wide\n height = 10 }",
            &[number("width", 52.4)]
        ),
        Ok("return { type = \"view\", width = 52, -- wide\n height = 10 }".to_owned())
    );
}

#[test]
fn a_missing_field_follows_the_style_around_it() {
    assert_eq!(
        edited("return { width = 40 }", &[number("height", 8.0)]),
        Ok("return { width = 40, height = 8 }".to_owned())
    );
    assert_eq!(
        edited("return {\n\twidth = 40,\n}", &[number("height", 8.0)]),
        Ok("return {\n\twidth = 40,\n\theight = 8,\n}".to_owned())
    );
    assert_eq!(
        edited("return {}", &[number("height", 8.0)]),
        Ok("return { height = 8 }".to_owned())
    );
}

#[test]
fn a_constant_changes_where_it_is_written() {
    let source = "local WIDE = 40\nreturn { width = WIDE }";
    let offset = source.find('{').expect("a table");
    let placed = place(source, offset, &[number("width", 160.0)]).expect("placed");
    assert_eq!(placed.source, "local WIDE = 160\nreturn { width = WIDE }");
    assert_eq!(placed.offset, offset + 1);
    assert!(!placed.shared);

    let twice = "local WIDE = 40\nreturn { width = WIDE, height = WIDE }";
    let offset = twice.find('{').expect("a table");
    assert!(
        place(twice, offset, &[number("width", 60.0)])
            .expect("placed")
            .shared
    );
}

#[test]
fn margins_keep_the_edges_that_did_not_move() {
    let moved = [edge(3, 12.0), edge(0, -4.0)];
    assert_eq!(
        edited("return { margin = 6 }", &moved),
        Ok("return { margin = { -4, 6, 6, 12 } }".to_owned())
    );
    assert_eq!(
        edited("return { margin = { 1, -2, 3, 4 } }", &moved),
        Ok("return { margin = { -4, -2, 3, 12 } }".to_owned())
    );
    assert_eq!(
        edited("return { width = 4 }", &moved),
        Ok("return { width = 4, margin = { -4, 0, 0, 12 } }".to_owned())
    );
}

#[test]
fn worked_out_values_are_left_alone() {
    let computed = |line, field: &str| {
        Err(Refusal::Computed {
            line,
            field: field.to_owned(),
        })
    };
    assert_eq!(
        edited("return {\n width = 4 * scale }", &[number("width", 9.0)]),
        computed(2, "width")
    );
    assert_eq!(
        edited(
            "return { margin = first and { 1, 2, 3, 4 } or nil }",
            &[edge(0, 9.0)]
        ),
        computed(1, "margin")
    );
    let changing = "local wide = 4\nwide = 5\nreturn { width = wide }";
    assert_eq!(
        edited(changing, &[number("width", 9.0)]),
        computed(3, "width")
    );
}

#[test]
fn impossible_sizes_are_refused() {
    assert!(matches!(
        edited("return { margin = 6 }", &[edge(0, 65.0)]),
        Err(Refusal::OutOfRange { .. })
    ));
    assert!(matches!(
        edited("return { width = 6 }", &[number("width", -1.0)]),
        Err(Refusal::OutOfRange { .. })
    ));
    assert_eq!(place("return 1", 7, &[]), Err(Refusal::NoTable));
}

#[test]
fn text_before_the_table_may_be_in_any_language() {
    assert_eq!(
        edited(
            "local name = 'é日本'\nreturn { width = 6 }",
            &[number("width", 7.0)]
        ),
        Ok("local name = 'é日本'\nreturn { width = 7 }".to_owned())
    );
}

use astral_lint::consts::{constants, fix};

fn names(source: &str) -> Vec<String> {
    constants(source)
        .into_iter()
        .map(|constant| constant.name)
        .collect()
}

#[test]
fn literal_locals_that_never_change_are_constants() {
    let source = "local LIMIT = 10\nlocal NAME = \"astral\"\nlocal ON = true\nlocal HEX = 0xff\nlocal NEGATIVE = -2.5\nprint(LIMIT, NAME, ON, HEX, NEGATIVE)\n";

    assert_eq!(names(source), ["LIMIT", "NAME", "ON", "HEX", "NEGATIVE"]);
}

#[test]
fn reassigned_or_computed_locals_are_left_alone() {
    let source = concat!(
        "local count = 0\ncount += 1\n",
        "local total = 0\ntotal = total + 1\n",
        "local pair = 1\nlocal other\nother, pair = 2, 3\n",
        "local sum = 1 + 2\n",
        "local text = $\"{sum}\"\n",
        "local joined = \"a\" .. text\n",
        "local list = {}\n",
        "local nothing\n",
        "local a, b = 1, 2\n",
        "local already <const> = 1\n",
    );

    assert!(names(source).is_empty(), "{:?}", names(source));
}

#[test]
fn members_comparisons_and_table_keys_do_not_count_as_assignments() {
    let source = "local SIZE = 4\nlocal t = { size = SIZE }\nt.SIZE = 2\nif SIZE == 4 then print(SIZE) end\n";

    assert_eq!(names(source), ["SIZE"]);
}

#[test]
fn a_table_key_with_the_same_name_is_treated_as_a_possible_assignment() {
    let source = "local size = 4\nlocal t = { size = 2 }\n";

    assert!(names(source).is_empty());
}

#[test]
fn constants_in_comments_and_strings_are_ignored() {
    let source = "-- local X = 1\nlocal s = \"local Y = 2\"\nprint(s)\n";

    assert_eq!(names(source), ["s"]);
}

#[test]
fn fix_adds_the_const_attribute_once() {
    let source = "local LIMIT = 10\nlocal count = 0\ncount = 1\nprint(LIMIT)\n";
    let fixed = fix(source);

    assert_eq!(
        fixed,
        "local LIMIT <const> = 10\nlocal count = 0\ncount = 1\nprint(LIMIT)\n"
    );
    assert_eq!(fix(&fixed), fixed);
}

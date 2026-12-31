use astral_function_finder::twins;

fn calls(source: &str) -> Vec<(String, String)> {
    twins(source)
        .into_iter()
        .map(|twin| (twin.name, twin.call))
        .collect()
}

fn found(name: &str, call: &str) -> Vec<(String, String)> {
    vec![(name.to_owned(), call.to_owned())]
}

#[test]
fn a_helper_that_a_built_in_function_replaces_is_found() {
    let trim = "local fn trimmed(text)\n\treturn text:match(\"^%s*(.-)%s*$\")\nend\n";

    assert_eq!(calls(trim), found("trimmed", "string.strip(text)"));
}

#[test]
fn numbers_that_the_file_names_are_part_of_the_helper() {
    let time = "local EPOCH = 1420070400000\nlocal fn sent_at(id)\n\treturn (math.tointeger(id) >> 22) + EPOCH\nend\n";

    assert_eq!(
        calls(time),
        found("sent_at", "astral.snowflake.timestamp(id)")
    );
}

#[test]
fn inputs_keep_their_names_when_the_order_changes() {
    let contains = "local fn has(wanted, list)\n\tfor _, item in ipairs(list) do\n\t\tif item == wanted then\n\t\t\treturn true\n\t\tend\n\tend\n\treturn false\nend\n";

    assert_eq!(
        calls(contains),
        found("has", "astral.list.contains(list, wanted)")
    );
}

#[test]
fn helpers_that_differ_somewhere_or_reach_out_have_no_twin() {
    for source in [
        "local fn trimmed(text)\n\treturn text:match(\"^ *(.-) *$\")\nend\n",
        "local fn shown(text)\n\tastral.ui.toast(text)\n\treturn text:match(\"^%s*(.-)%s*$\")\nend\n",
        "local fn same(text)\n\treturn text\nend\n",
        "local fn endless(text)\n\twhile true do end\nend\n",
        "local fn trimmed(text)\n\treturn text:strip()\nend\n",
    ] {
        assert_eq!(calls(source), [], "{source}");
    }
}

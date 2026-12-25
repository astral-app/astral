use astral_lint::format::{format, indent_after, indent_of};
use astral_lint::lint::{ApiEntries, LintInput, lint};
use astral_lint::toml_json::{parse, stringify};

#[test]
fn format_indents_blocks_and_rewrites_the_long_keyword() {
    let source = "local function a()\nif x then\nprint(1)\nelseif y then\nprint(2)\nelse\nprint(3)\nend\nend";
    assert_eq!(
        format(source),
        "local fn a()\n\tif x then\n\t\tprint(1)\n\telseif y then\n\t\tprint(2)\n\telse\n\t\tprint(3)\n\tend\nend\n"
    );
}

#[test]
fn format_keeps_long_strings_and_collapses_blank_runs() {
    let source = "local s = [[\n  keep\n]]\n\n\n\nreturn s  \n";
    assert_eq!(format(source), "local s = [[\n  keep\n]]\n\nreturn s\n");
}

#[test]
fn format_indents_continued_expressions() {
    assert_eq!(format("local x = 1 +\n2\n"), "local x = 1 +\n\t2\n");
}

#[test]
fn editor_indents_follow_open_blocks() {
    assert_eq!(indent_after("if x then\n"), "\t");
    assert_eq!(indent_of("if x then\n\tprint(1)", "end"), "");
}

#[test]
fn lint_reports_keyword_whitespace_api_and_script_errors() {
    let entries = ApiEntries::new([
        ("astral.ui".to_owned(), "table".to_owned()),
        ("astral.ui.x".to_owned(), "function".to_owned()),
    ]);
    let warnings = ["main.lua:3: unused local\n  here: local y".to_owned()];
    let source = "local function a()  \nastral.nope.x()\nastral.ui.x()\nend\n";
    let problems = lint(&LintInput {
        source,
        entries: Some(&entries),
        literals: &[],
        warnings: &warnings,
        error: Some("[string \"main.lua\"] main.lua:4: boom"),
    });
    let messages: Vec<(usize, &str)> = problems
        .iter()
        .map(|problem| (problem.line, problem.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        vec![
            (1, "Write fn instead of function"),
            (1, "Trailing whitespace"),
            (2, "astral.nope is not part of the astral API"),
            (2, "Indentation differs from astral format"),
            (3, "unused local: local y"),
            (3, "Indentation differs from astral format"),
            (4, "boom"),
        ]
    );
}

#[test]
fn toml_round_trips_tables_and_table_arrays() {
    let text = "name = \"x\"\n\n[colors]\na = 2.5\n\n[[tabs]]\nk = 1\n";
    assert_eq!(stringify(&parse(text).expect("parsed")), text);
    assert!(parse("x = ").is_err());
}

#[test]
fn lint_reads_enum_literals_from_the_sdk() {
    let sdk = "---@enum astral.DispatchType\nlocal DispatchType = {\n\tMessageCreate = \"MESSAGE_CREATE\",\n}\n";
    let literals = astral_lint::enums::sdk_literals(sdk, astral_lint::enums::LITERAL_ENUMS);
    let problems = lint(&LintInput {
        source: "local types = { \"MESSAGE_CREATE\" }\n",
        entries: None,
        literals: &literals,
        warnings: &[],
        error: None,
    });
    assert_eq!(
        problems[0].message,
        "Use astral.DispatchType.MessageCreate instead of the string \"MESSAGE_CREATE\""
    );
}

#[test]
fn diff_marks_added_removed_and_kept_lines() {
    use astral_lint::diff::{Change, lines};

    let changes: Vec<(Change, String)> = lines("a\nb\nc\nd", "a\nc\nx\nd")
        .into_iter()
        .map(|line| (line.change, line.text))
        .collect();

    assert_eq!(
        changes,
        vec![
            (Change::Same, "a".into()),
            (Change::Removed, "b".into()),
            (Change::Same, "c".into()),
            (Change::Added, "x".into()),
            (Change::Same, "d".into()),
        ]
    );
    assert!(
        lines("same\n", "same\n")
            .iter()
            .all(|line| line.change == Change::Same)
    );
    assert_eq!(lines("", "new").len(), 1);

    let replaced: Vec<Change> = lines("x\nold\ny", "x\nnew\ny")
        .into_iter()
        .map(|line| line.change)
        .collect();
    assert_eq!(
        replaced,
        vec![Change::Same, Change::Removed, Change::Added, Change::Same]
    );
}

#[test]
fn lint_flags_literal_arguments_of_the_wrong_kind() {
    let entries = ApiEntries::new([
        ("astral.settings".to_owned(), "table".to_owned()),
        ("astral.settings.get".to_owned(), "function".to_owned()),
        ("astral.settings.count".to_owned(), "function".to_owned()),
    ])
    .with_signatures(astral_lint::signatures::parse(
        "---@param key string\n---@param fallback? boolean\nfunction astral.settings.get(key, fallback) end\n---@return integer\nfunction astral.settings.count() end\n",
    ));
    let source = "astral.settings.get(5, \"x\")\nastral.settings.get(\"ok\", true)\nastral.settings.get(name, ...)\nastral.settings.get(\"(\", nil)\nastral.settings.get(astral.settings.count())\n";
    let problems = lint(&LintInput {
        source,
        entries: Some(&entries),
        literals: &[],
        warnings: &[],
        error: None,
    });
    let messages: Vec<(usize, &str)> = problems
        .iter()
        .map(|problem| (problem.line, problem.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        vec![
            (
                1,
                "astral.settings.get: argument 1 'key' expects string, got number"
            ),
            (
                1,
                "astral.settings.get: argument 2 'fallback' expects boolean or nil, got string"
            ),
            (
                5,
                "astral.settings.get: argument 1 'key' expects string, got number"
            ),
        ]
    );
}

#[test]
fn toml_keeps_text_of_several_lines_readable() {
    let theme = serde_json::json!({ "living": { "shader": "fn paint() {\n\treturn;\n}\n" } });
    let text = stringify(&theme);

    assert_eq!(
        text,
        "[living]\nshader = '''\nfn paint() {\n\treturn;\n}\n'''\n"
    );
    assert_eq!(parse(&text).expect("the same theme"), theme);
}

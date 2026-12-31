use std::path::{Path, PathBuf};

use astral_lint::flow::model::FieldView;
use astral_lint::flow::{Edit, TextPart, apply, palette, read};
use astral_lint::syntax::{parse, print};

fn uses_platform_constants(path: &Path) -> bool {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    source.contains("ASTRAL_IOS") || source.contains("ASTRAL_ANDROID")
}

fn plugin_sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/plugins");
    let mut found = Vec::new();
    let mut pending = vec![root];

    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("plugin folder") {
            let path = entry.expect("entry").path();
            let tests = path.file_name().is_some_and(|name| name == "tests");

            if path.is_dir() && !tests {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "lua")
                && !uses_platform_constants(&path)
            {
                found.push(path);
            }
        }
    }

    found.sort();
    found
}

fn canonical(source: &str) -> String {
    print(&parse(source).expect("parse"), None)
}

fn identity_edits(field: &FieldView, edits: &mut Vec<Edit>) {
    match field.control {
        "text" => edits.push(Edit::Phrase {
            pointer: field.pointer.clone(),
            parts: field.parts.clone(),
        }),
        "number" | "toggle" | "value" | "choice" | "color" => edits.push(Edit::Set {
            pointer: field.pointer.clone(),
            lua: field.code.clone(),
        }),
        _ => {}
    }

    for child in &field.fields {
        identity_edits(child, edits);
    }
}

fn step_edits(steps: &[astral_lint::flow::model::Step], edits: &mut Vec<Edit>) {
    for step in steps {
        for field in &step.fields {
            identity_edits(field, edits);
        }

        for branch in &step.branches {
            if let Some(condition) = &branch.condition {
                identity_edits(condition, edits);
            }

            step_edits(&branch.steps, edits);
        }
    }
}

#[test]
fn every_plugin_survives_rewriting_every_flow_field_with_its_own_value() {
    let mut failures = Vec::new();

    for path in plugin_sources() {
        let source = std::fs::read_to_string(&path).expect("source");

        let flow = match read(&source) {
            Ok(flow) => flow,
            Err(error) => {
                failures.push(format!("{}: {error}", path.display()));
                continue;
            }
        };

        let mut edits = Vec::new();

        for lane in &flow.lanes {
            for field in &lane.fields {
                identity_edits(field, &mut edits);
            }

            for branch in &lane.branches {
                step_edits(&branch.steps, &mut edits);
            }
        }

        match apply(&source, &edits) {
            Ok(lua) if parse(&lua).is_err() => {
                let error = parse(&lua).err().unwrap_or_default();
                let line: usize = error
                    .rsplit("line ")
                    .next()
                    .and_then(|tail| tail.trim().parse().ok())
                    .unwrap_or(1);
                let near: Vec<&str> = lua.lines().skip(line.saturating_sub(3)).take(5).collect();
                failures.push(format!("{}: {error}\n{}", path.display(), near.join("\n")));
            }
            Ok(lua) if canonical(&lua) == canonical(&source) => {}
            Ok(_) => failures.push(format!("{}: differs", path.display())),
            Err(error) => failures.push(format!("{}: {error}", path.display())),
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_decorator_reads_as_a_trigger_lane_with_plain_steps() {
    let source = "astral.ui.decorate(astral.Target.MessageAuthor, fn(node)\n\tif node.user_id == astral.discord.me() then\n\t\treturn astral.Pill(\"You\"):color(\"#5865F2\")\n\tend\nend)\n";
    let flow = read(source).expect("flow");
    let lane = &flow.lanes[1];
    assert_eq!(lane.title, "When Discord shows a message author");
    assert_eq!(lane.fields[0].control, "choice");
    let check = &lane.branches[0].steps[0];
    assert_eq!(check.kind, "router");
    let condition = check.branches[0].condition.as_ref().expect("condition");
    assert_eq!(condition.text, "node › user ID is my user ID");
    let finish = &check.branches[0].steps[0];
    assert_eq!(finish.fields[0].control, "builder");
    assert!(
        finish.fields[0]
            .fields
            .iter()
            .any(|field| field.label == "Colour" && field.control == "color")
    );
}

#[test]
fn edits_write_plain_lua() {
    let source = "astral.ui.toast(\"Hi\")\nlocal a = 1\n";
    let edited = apply(
        source,
        &[
            Edit::Phrase {
                pointer: "/statements/0/call/arguments/0".into(),
                parts: vec![
                    TextPart::Text {
                        text: "Hello ".into(),
                    },
                    TextPart::Value { code: "a".into() },
                ],
            },
            Edit::Insert {
                block: String::new(),
                index: 2,
                lua: "print(a)".into(),
            },
            Edit::Move {
                pointer: "/statements/1".into(),
                block: String::new(),
                index: 0,
            },
        ],
    )
    .expect("edits");
    assert_eq!(
        edited,
        "local a = 1\nastral.ui.toast($\"Hello {a}\")\nprint(a)\n"
    );
    let removed = apply(
        &edited,
        &[Edit::Remove {
            pointer: "/statements/2".into(),
        }],
    )
    .expect("remove");
    assert_eq!(removed, "local a = 1\nastral.ui.toast($\"Hello {a}\")\n");
}

#[test]
fn pill_modifiers_unwrap_and_checks_grow_an_otherwise() {
    let source = "if a then\n\treturn astral.Pill(\"x\"):color(\"#000000\")\nend\n";
    let edited = apply(
        source,
        &[
            Edit::Unwrap {
                pointer: "/statements/0/branches/0/body/statements/0/values/0".into(),
            },
            Edit::Otherwise {
                pointer: "/statements/0".into(),
            },
            Edit::Insert {
                block: "/statements/0/otherwise".into(),
                index: 0,
                lua: "return nil".into(),
            },
        ],
    )
    .expect("edits");
    assert_eq!(
        edited,
        "if a then\n\treturn astral.Pill(\"x\")\nelse\n\treturn nil\nend\n"
    );
}

#[test]
fn the_palette_covers_every_astral_function() {
    let groups = palette();
    assert_eq!(groups[0].name, "Logic");
    let count: usize = groups.iter().map(|group| group.items.len()).sum();
    assert!(count > 150, "{count}");

    for group in &groups {
        for item in &group.items {
            if !item.custom {
                parse(&item.lua)
                    .unwrap_or_else(|error| panic!("{}: {} {error}", item.title, item.lua));
            }
        }
    }
}

#[test]
fn moving_a_nested_step_out_takes_it_from_where_it_was() {
    let source = "local a = 1\nif a then\n\tprint(a)\nend\n";
    let moved = apply(
        source,
        &[Edit::Move {
            pointer: "/statements/1/branches/0/body/statements/0".into(),
            block: String::new(),
            index: 1,
        }],
    )
    .unwrap();
    assert_eq!(moved, "local a = 1\nprint(a)\nif a then\nend\n");
}

#[test]
fn moving_a_step_into_a_later_block_finds_that_block() {
    let source = "print(1)\nlocal a = 1\nif a then\n\tprint(a)\nend\n";
    let moved = apply(
        source,
        &[Edit::Move {
            pointer: "/statements/0".into(),
            block: "/statements/2/branches/0/body".into(),
            index: 1,
        }],
    )
    .unwrap();
    assert_eq!(
        moved,
        "local a = 1\nif a then\n\tprint(a)\n\tprint(1)\nend\n"
    );
}

#[test]
fn a_step_added_or_moved_after_the_result_goes_before_it() {
    let source = "print(1)\nreturn 2\n";

    let insert = |lua: &str| Edit::Insert {
        block: String::new(),
        index: 2,
        lua: lua.into(),
    };

    let added = apply(source, &[insert("print(3)")]).unwrap();
    assert_eq!(added, "print(1)\nprint(3)\nreturn 2\n");
    parse(&added).unwrap();

    let moved = apply(
        source,
        &[Edit::Move {
            pointer: "/statements/0".into(),
            block: String::new(),
            index: 2,
        }],
    )
    .unwrap();
    assert_eq!(moved, source);

    assert!(
        apply(source, &[insert("return 4")])
            .unwrap_err()
            .contains("already finish")
    );
}

fn rename(source: &str, statement: usize, name: &str) -> Result<String, String> {
    apply(
        source,
        &[Edit::Name {
            pointer: format!("/statements/{statement}/bindings/0/name"),
            name: name.into(),
        }],
    )
}

#[test]
fn renaming_a_value_renames_its_uses() {
    let source = "local name = \"Ada\"\nlocal other = { name = name }\nastral.ui.toast($\"Hi {name}\")\nlocal greet = fn(name) return name end\n";

    assert_eq!(
        rename(source, 0, "who").unwrap(),
        "local who = \"Ada\"\nlocal other = { name = who }\nastral.ui.toast($\"Hi {who}\")\nlocal greet = fn(name) return name end\n"
    );
}

#[test]
fn a_name_that_would_break_the_code_is_refused() {
    let source = "local name = 1\nlocal other = 2\nprint(name, other)\n";

    assert!(
        rename(source, 0, "end")
            .unwrap_err()
            .contains("Lua uses itself")
    );

    for name in ["2nd", "", "a b", "a-b"] {
        assert!(
            rename(source, 0, name)
                .unwrap_err()
                .contains("can't be a name")
        );
    }

    for name in ["other", "print"] {
        assert!(
            rename(source, 0, name)
                .unwrap_err()
                .contains("already used")
        );
    }
}

fn first_text(source: &str) -> FieldView {
    let flow = read(source).expect("flow");
    let step = &flow.lanes[0].branches[0].steps[0];
    let field = step.fields.iter().find(|field| field.control == "text");
    field.cloned().expect("a text field")
}

fn words(text: &str) -> TextPart {
    TextPart::Text { text: text.into() }
}

fn rewritten(source: &str, parts: Vec<TextPart>) -> String {
    let pointer = first_text(source).pointer;
    apply(source, &[Edit::Phrase { pointer, parts }]).unwrap()
}

#[test]
fn brackets_in_a_text_stay_brackets() {
    for text in ["{\"a\":1}", "{}", "smile :} {", "tab\tand\\n"] {
        let edited = rewritten("local text = \"x\"\n", vec![words(text)]);

        assert!(!edited.contains('$'), "{edited}");
        assert_eq!(first_text(&edited).parts, [words(text)], "{edited}");
    }

    assert_eq!(
        rewritten(
            "local text = \"Welcome {name}\"\n",
            vec![words("Hello {name}")]
        ),
        "local text = \"Hello {name}\"\n"
    );
}

#[test]
fn a_value_in_a_text_is_told_from_brackets() {
    let parts = vec![
        words("{\"id\": \""),
        TextPart::Value {
            code: "user.id".into(),
        },
        words("\"}"),
    ];
    let edited = rewritten("local text = \"x\"\n", parts.clone());

    assert_eq!(
        edited,
        "local text = $\"\\{\\\"id\\\": \\\"{user.id}\\\"}\"\n"
    );
    assert_eq!(first_text(&edited).parts, parts);
}

#[test]
fn a_long_text_reads_without_its_brackets() {
    assert_eq!(first_text("local text = [==[\na]]b]==]\n").text, "a]]b");
}

#[test]
fn a_string_of_raw_bytes_stays_code() {
    let flow = read("find(\"[\\xF0-\\xF4]\")\nfind(\"a\\u{2014}b\")\n").expect("flow");
    let [bytes, dash] = [0, 1].map(|step| &flow.lanes[0].branches[0].steps[step].fields[0]);

    assert_eq!(bytes.control, "value");
    assert_eq!(bytes.code, "\"[\\xF0-\\xF4]\"");
    assert_eq!(dash.control, "text");
    assert_eq!(dash.text, "a\u{2014}b");
}

#[test]
fn steps_know_where_they_stand_even_when_several_share_a_line() {
    let flow = read("local a = 1; local b = 2").expect("a flow");
    let steps = &flow.lanes[0].branches[0].steps;

    assert_eq!((steps[0].at, steps[1].at), (0, 13));
    assert_eq!(steps[0].lines, steps[1].lines);
}

#[test]
fn a_step_with_conditions_knows_where_each_one_stands() {
    let source = "if a == 1 then\n\tprint(1)\nelseif a == 2 then\n\tprint(2)\nend";
    let flow = read(source).expect("a flow");
    let step = &flow.lanes[0].branches[0].steps[0];

    assert_eq!(
        step.checks,
        ["a == 1", "a == 2"].map(|text| source.find(text).expect("a condition"))
    );
}

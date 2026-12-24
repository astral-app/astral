use astral_tools_checks::examples::{check_docs, in_page, page_problems, run_folder};

fn problems(code: &str) -> Vec<(usize, String)> {
    let page = format!("text\n\n```lua main.lua\n{code}\n```\n");
    let entries = astral_lsp::lint_entries();

    in_page(&page)
        .iter()
        .flat_map(|example| page_problems(example, &entries))
        .collect()
}

#[test]
fn an_example_must_parse_and_name_real_api() {
    assert_eq!(problems("astral.ui.toast(\"hi\")"), []);
    assert_eq!(problems("local x = 1\nastral.ui.tost(\"hi\")")[0].0, 5);
    assert_eq!(problems("local x =\n").len(), 1);
    assert_eq!(in_page("```ts\nlet x\n```\n"), []);
}

#[test]
fn an_example_that_says_what_it_prints_runs() {
    assert_eq!(problems("print(1 + 1, true) -- 2 true"), []);
    assert_eq!(
        problems("print(1) -- 1\nprint(nil + 1) -- refused: arithmetic on a nil"),
        []
    );

    assert_eq!(
        problems(
            "record P { x: number }\nprint(P { x = 1 }.x) -- 1\nprint(P { x = 1 }.y) -- refused: no field"
        ),
        []
    );

    for (code, wanted) in [
        ("print(1 + 1) -- 3", "printed [\"2\"], not [\"3\"]"),
        ("print(1) -- refused: no", "nothing was refused"),
        ("print(nope.x) -- 1", "nope"),
    ] {
        let found = problems(code);
        assert!(found[0].1.contains(wanted), "{found:?}");
    }
}

#[test]
fn the_examples_in_the_docs_still_work() {
    check_docs().unwrap();
}

#[test]
fn an_example_above_a_function_runs_with_its_file() {
    let folder = std::env::temp_dir().join(format!("astral-examples-{}", std::process::id()));

    let write = |example: &str| {
        std::fs::create_dir_all(folder.join("lib")).unwrap();
        std::fs::write(
            folder.join("lib/sizes.lua"),
            format!("local unit = \"KB\"\n\n--- A size.\n--- ```lua\n--- {example}\n--- ```\nlocal fn readable(bytes)\n\treturn $\"{{bytes / 1024:.1f}} {{unit}}\"\nend\n\nreturn {{ readable = readable }}\n"),
        )
        .unwrap();
        run_folder(&folder, &folder.join("main.lua"))
    };

    assert_eq!(write("print(readable(1536)) -- 1.5 KB"), Ok(1));
    let problem = write("print(readable(1536)) -- 1.5 MB").unwrap_err();
    assert!(problem.starts_with("lib/sizes.lua:5: printed"), "{problem}");
    std::fs::remove_dir_all(&folder).unwrap();
}

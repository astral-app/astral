use astral_tools::workflows::space_workflow;

#[test]
fn separates_jobs_and_steps() {
    let input = "name: ci\n\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n      - name: Build\n        run: |\n          echo one\n          - not a step\n      # a comment\n      - run: echo two\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo three\n";
    let want = "name: ci\n\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n\n      - name: Build\n        run: |\n          echo one\n          - not a step\n\n      # a comment\n      - run: echo two\n\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo three\n";
    assert_eq!(space_workflow(input), want);
    assert_eq!(space_workflow(want), want);
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn lint_workflow(source: &str) -> Vec<String> {
    astral_tools::workflow_lint::lint("w.yml", source, &["avrea-4".to_owned()])
}

#[test]
fn a_clean_workflow_has_no_problems() {
    let source = format!(
        "on: push\njobs:\n  build:\n    runs-on: avrea-4\n    steps:\n      - id: hash\n        uses: actions/checkout@{SHA}\n      - run: echo ${{{{ steps.hash.outputs.value }}}}\n  test:\n    needs: build\n    if: ${{{{ needs.build.result == 'success' && !cancelled() }}}}\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{{{ matrix.os }}}} ${{{{ format('{{0}}', github.sha) }}}}\n"
    );
    assert_eq!(lint_workflow(&source), Vec::<String>::new());
}

#[test]
fn workflow_mistakes_are_reported() {
    let source = "on: push\njobs:\n  a:\n    runs-on: mystery-runner\n    needs: [b, ghost]\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo ${{ steps.missing.outputs.x }} ${{ neeeds.b }}\n      - uses: actions/cache@v1\n        run: echo both\n      - name: nothing\n  b:\n    needs: a\n    steps:\n      - if: unknownfn()\n        run: echo ${{ unclosed\n";
    let problems = lint_workflow(source).join("\n");

    for expected in [
        "unknown runner label `mystery-runner`",
        "needs unknown job `ghost`",
        "pin `actions/checkout@v4` to a full commit SHA",
        "no step with id `missing`",
        "unknown context `neeeds`",
        "has both `uses` and `run`",
        "needs `uses` or `run`",
        "job `b`: needs `runs-on`",
        "its needs form a cycle",
        "unknown function `unknownfn()`",
        "unclosed expression",
    ] {
        assert!(
            problems.contains(expected),
            "missing `{expected}` in:\n{problems}"
        );
    }
}

#[test]
fn needs_references_must_be_declared_needs() {
    let source = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n  b:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{ needs.a.result }}\n";
    assert!(
        lint_workflow(source)
            .join("\n")
            .contains("`needs.a` is not in this job's needs")
    );
}

#[test]
fn yaml_is_formatted_with_single_blank_lines_and_a_final_newline() {
    let formatted = astral_tools::yaml_format::format_yaml("\n\non: push  \r\n\n\n\njobs: {}");
    assert_eq!(formatted, "on: push\n\njobs: {}\n");
    assert!(astral_tools::yaml_format::problems("x.yml", &formatted).is_empty());
    assert!(!astral_tools::yaml_format::problems("x.yml", "a: [1\n").is_empty());
    assert!(!astral_tools::yaml_format::problems("x.yml", "a:\n\t- b\n").is_empty());
}

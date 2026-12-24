use astral_lint::lint::{ApiEntries, Severity};

use astral_tools::lsp::{
    api_entries, completions, diagnostics, path_before, sdk_source, syntax_error,
};

fn lint_entries() -> ApiEntries {
    ApiEntries::new(
        api_entries(sdk_source())
            .into_values()
            .map(|entry| (entry.path, entry.kind.to_owned())),
    )
}

#[test]
fn reads_the_api_from_the_sdk() {
    let entries = api_entries(sdk_source());
    assert_eq!(entries["astral.toasts.success"].kind, "function");
    assert_eq!(entries["astral.toasts"].kind, "table");
    assert!(entries["astral.toasts.success"].detail.starts_with('('));
}

#[test]
fn completes_the_members_after_a_dot() {
    let entries = api_entries(sdk_source());
    let names: Vec<&str> = completions(&entries, "astral.toasts.su")
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert_eq!(names, vec!["astral.toasts.success"]);
    assert_eq!(
        path_before("local x = astral.toasts.su", 26),
        "astral.toasts.su"
    );
}

#[test]
fn reports_pluto_syntax_errors_with_their_line() {
    assert!(syntax_error("local fn a() return $\"{1}\" end\nlocal b = nil ?? 2\n").is_none());
    let error = syntax_error("local x = 1\nif then end\n").expect("syntax error");
    assert!(error.starts_with("main.lua:2:"), "{error}");
}

#[test]
fn every_mistake_is_underlined_at_its_word() {
    let source =
        "local a = = 1\nlocal b = 2\nlocal c = )\nlocal d = 4\nif d goes\n\tprint(d)\nend\n";
    let marked: Vec<(usize, &str)> = diagnostics(source, &lint_entries())
        .iter()
        .filter(|problem| problem.severity == Severity::Error)
        .map(|problem| {
            let line = source.lines().nth(problem.line - 1).unwrap();
            let start = problem.column.unwrap() - 1;
            (problem.line, &line[start..start + problem.length.unwrap()])
        })
        .collect();
    assert_eq!(marked, [(1, "="), (3, ")"), (5, "goes")]);
}

#[test]
fn diagnostics_flag_syntax_and_unknown_api_as_errors() {
    let problems = diagnostics("astral.nope()\nif then end\n", &lint_entries());
    let errors: Vec<(usize, Severity)> = problems
        .iter()
        .map(|problem| (problem.line, problem.severity))
        .collect();
    assert_eq!(errors, vec![(1, Severity::Error), (2, Severity::Error)]);
}

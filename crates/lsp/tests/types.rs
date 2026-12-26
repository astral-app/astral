use astral_lsp::types::type_problems;

fn messages(source: &str) -> Vec<String> {
    type_problems(source, &astral_lsp::infer::alone)
        .into_iter()
        .map(|problem| format!("{}: {}", problem.line, problem.message))
        .collect()
}

#[test]
fn a_hinted_local_must_get_its_declared_type() {
    let found = messages("local stamp: number = astral.time.iso()\nlocal name: string = 5\n");
    assert_eq!(
        found,
        vec![
            "1: 'stamp' is declared number but is given string",
            "2: 'name' is declared string but is given number",
        ]
    );
}

#[test]
fn matching_and_unknown_values_pass() {
    let source = "local ok: string = astral.time.iso()\nlocal count: int = 3\nlocal maybe: ?string = nil\nlocal any = astral.storage.get('x')\nlocal later: number\n";
    assert!(messages(source).is_empty());
}

#[test]
fn hinted_names_passed_to_the_sdk_are_checked_against_its_parameters() {
    let source = "local delay: string = '100'\nastral.time.after(delay, fn() end)\n";
    assert_eq!(
        messages(source),
        vec!["2: astral.time.after: argument 1 'delay_ms' expects number, got string from 'delay'"]
    );
}

#[test]
fn hinted_parameters_flow_into_sdk_calls() {
    let source = "local fn schedule(label: string)\n\tastral.time.after(label, fn() end)\nend\n";
    assert_eq!(
        messages(source),
        vec!["2: astral.time.after: argument 1 'delay_ms' expects number, got string from 'label'"]
    );
}

#[test]
fn calls_to_hinted_local_functions_check_every_argument() {
    let source = "local fn greet(name: string, times: int)\nend\ngreet('hi', 2)\ngreet(3, 'x')\n";
    assert_eq!(
        messages(source),
        vec![
            "4: greet: argument 1 'name' expects string, got number from '3'",
            "4: greet: argument 2 'times' expects number, got string from ''x''",
        ]
    );
}

#[test]
fn sdk_literals_are_left_to_the_linter() {
    assert!(messages("astral.time.after('100', fn() end)\n").is_empty());
}

#[test]
fn unhinted_locals_are_not_judged_by_their_first_value() {
    let source =
        "local timer = nil\ntimer = astral.time.after(5, fn() end)\nastral.time.cancel(timer)\n";
    assert!(messages(source).is_empty());
}

#[test]
fn a_choice_without_its_enum_has_the_type_of_its_enum() {
    let source =
        "local delay: number = .Center\nlocal kind = .Center\nastral.time.after(kind, fn() end)\n";
    let long = source.replace(" .Center", " astral.Align.Center");
    assert_eq!(messages(source), messages(&long));
}

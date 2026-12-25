use astral_tools::lua_casing::findings;

#[test]
fn flags_camel_case_and_allows_classes() {
    let source = "local fooBar = 1\nlocal CONSTANT = 2\nlocal Thing = {}\nThing.__index = Thing\nfunction module.doThing(someArg) end\nfor badName in pairs({}) do end\nlocal text = \"camelCase inside a string\"\n";
    let names: Vec<(String, &str)> = findings(source)
        .into_iter()
        .map(|finding| (finding.name, finding.kind))
        .collect();
    assert_eq!(
        names,
        vec![
            ("fooBar".to_owned(), "local"),
            ("doThing".to_owned(), "function"),
            ("someArg".to_owned(), "parameter"),
            ("badName".to_owned(), "loop variable"),
        ]
    );
}

#[test]
fn checks_the_name_of_a_named_vararg() {
    let names: Vec<String> =
        findings("local a = fn(...received) end\nlocal b = fn(...badArgs) end\n")
            .into_iter()
            .map(|finding| finding.name)
            .collect();

    assert_eq!(names, vec!["badArgs".to_owned()]);
}

#[test]
fn a_loop_with_as_has_no_names_before_the_next_equals_sign() {
    assert_eq!(
        findings("for value as nested do\n\tlocal found = nested\nend\n"),
        vec![]
    );
}

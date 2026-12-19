use astral_addon_rules::apis::{api_name, api_problems, api_satisfies, unmet_uses};

fn table(text: &str) -> toml::Table {
    toml::from_str(text).expect("manifest")
}

#[test]
fn names_parse_with_an_optional_minor() {
    let parsed = api_name("format@1.2").expect("format@1.2");
    assert_eq!((parsed.name, parsed.major, parsed.minor), ("format", 1, 2));
    assert_eq!(api_name("format@3").map(|name| name.minor), Some(0));
    assert!(api_name("Format@1").is_none());
    assert!(api_name("format").is_none());
    assert!(api_name("format@x").is_none());
    assert!(api_name("@1").is_none());
}

#[test]
fn a_provider_satisfies_the_same_major_and_an_equal_or_lower_minor() {
    assert!(api_satisfies("format@1.2", "format@1.1"));
    assert!(api_satisfies("format@1.2", "format@1"));
    assert!(!api_satisfies("format@1.1", "format@1.2"));
    assert!(!api_satisfies("format@2.0", "format@1.0"));
    assert!(!api_satisfies("other@1.2", "format@1.0"));
}

#[test]
fn malformed_entries_in_either_section_are_reported() {
    let manifest = table("[provides]\napi = 'Bad'\n[uses]\napi = ['good@1', 'worse@']\n");
    let problems = api_problems(&manifest);
    assert_eq!(problems.len(), 2);
    assert!(problems[0].contains("[provides] api \"Bad\""));
    assert!(problems[1].contains("[uses] api \"worse@\""));
    assert!(api_problems(&table("[provides]\napi = 'x@1'\n")).is_empty());
}

#[test]
fn unmet_uses_lists_only_the_unprovided_apis() {
    let uses = vec!["format@1.1".to_owned(), "missing@1".to_owned()];
    let provided = ["format@1.4".to_owned()];
    assert_eq!(unmet_uses(&uses, provided.iter()), vec![&uses[1]]);
}

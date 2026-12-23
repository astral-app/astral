use astral_pluto::warnings;

const EVERY_WARNING: &str = include_str!("warnings.pluto");

fn listed(source: &str) -> String {
    warnings(source.as_bytes(), "=warnings")
        .expect("compiles")
        .iter()
        .map(|warning| {
            format!(
                "{} [{}] {}\n",
                warning.line,
                warning.kind.name(),
                warning.message
            )
        })
        .collect()
}

#[test]
fn every_kind_of_warning_is_reported_where_c_pluto_reported_it() {
    insta::assert_snapshot!(listed(EVERY_WARNING));
}

#[test]
fn declaring_all_globals_does_not_confuse_the_checks() {
    assert_eq!(listed("global *\nlocal _value = print\n"), "");
}

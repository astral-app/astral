use astral_pluto::{warnings, warnings_among};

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

#[test]
fn every_use_of_an_unknown_global_is_reported_at_its_name() {
    let source = "local user = 1\nprnt(usr, user)\ncount = 2\nglobal *\nprnt(total)\n";
    let found: Vec<(&str, i32, String)> =
        warnings_among(source.as_bytes(), "=warnings", &["print".to_owned()])
            .expect("compiles")
            .into_iter()
            .map(|warning| {
                let [start, end] = warning.name.expect("a name");
                (&source[start..end], warning.line, warning.message)
            })
            .collect();

    assert_eq!(
        found,
        [
            ("prnt", 2, "variable 'prnt' not declared".to_owned()),
            ("usr", 2, "variable 'usr' not declared".to_owned()),
            ("count", 3, "variable 'count' not declared".to_owned()),
        ]
    );
}

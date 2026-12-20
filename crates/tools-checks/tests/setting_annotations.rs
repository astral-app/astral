use astral_tools_checks::settings_schema::{problems, read};

#[test]
fn the_lint_checks_annotated_settings() {
    let folder = std::env::temp_dir().join(format!("astral-annotated-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("main.lua"),
        "--@setting { key = \"replace\", type = \"switch\", title = \"REPLACE\", default = \"yes\" }\n",
    )
    .unwrap();

    let entries = read(&folder).unwrap().unwrap();
    let found = problems(&entries, &["REPLACE".to_owned()].into_iter().collect());

    assert_eq!(entries.len(), 1);
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("does not fit a switch")),
        "{found:?}"
    );
}

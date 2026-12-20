use astral_lua::plugins::package::annotated_settings;

#[test]
fn annotations_become_setting_tables() {
    let source = "--@setting { key = \"replace\", type = \"switch\", title = \"REPLACE\", default = true }\nlocal replace = astral.settings.get(\"replace\")\n\t-- @setting { key = \"limit\", type = \"number\", title = \"LIMIT\", default = 3, min = 1, max = 9 }\n-- a plain comment\n";
    let found = annotated_settings(source).unwrap();

    assert_eq!(found.len(), 2);
    assert_eq!(found[0]["key"].as_str(), Some("replace"));
    assert_eq!(found[0]["default"].as_bool(), Some(true));
    assert_eq!(found[1]["max"].as_integer(), Some(9));
}

#[test]
fn a_malformed_annotation_names_its_line() {
    let failed = annotated_settings("local x = 1\n--@setting key = \"broken\"\n").unwrap_err();

    assert!(failed.starts_with("line 2:"), "{failed}");
}

#[test]
fn source_without_annotations_has_none() {
    assert!(
        annotated_settings("local x = 1 -- @settings are elsewhere\n")
            .unwrap()
            .is_empty()
    );
}

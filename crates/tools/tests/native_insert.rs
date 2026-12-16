use astral_lint::native_insert::lua;
use serde_json::json;

#[test]
fn native_insert_prints_a_lua_table() {
    let props = json!({
        "background": 4_280_558_633_u64,
        "radius": 15,
        "accessibilityId": "suggestion-surface",
        "margin": [17, 1, 17, 9],
        "absolute": true,
        "skipped": null,
        "end": "quote \" and\nline",
    });

    assert_eq!(
        lua("stack", props.as_object().expect("object")),
        "{\n\ttype = \"native\",\n\tkind = \"stack\",\n\tprops = {\n\t\tabsolute = true,\n\t\taccessibilityId = \"suggestion-surface\",\n\t\tbackground = 4280558633,\n\t\t[\"end\"] = \"quote \\\" and\\nline\",\n\t\tmargin = {\n\t\t\t17,\n\t\t\t1,\n\t\t\t17,\n\t\t\t9,\n\t\t},\n\t\tradius = 15,\n\t},\n}"
    );
}

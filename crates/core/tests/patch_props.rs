use astral_core::lua::host::nodes::astral_lua_patch_node;
use astral_core::wire::abi::{AstralNodePatch, AstralPatchTarget, PATCH_BACKGROUND, PATCH_PROPS};
use astral_core::wire::properties::resolve_names;
use serde_json::{Value, json};

use super::support::{self, developer_settings, start_host, stop_host, write};

const FIRST: &str = r#"
astral.ui.patch("demo.row", fn()
	return { background = 0xFF000000, props = { numberOfLines = 1, tintColor = "red", madeUp = 2, borderBottomColor = astral.Color.hex("FF0000") } }
end)
"#;

const SECOND: &str = r#"
astral.ui.patch("demo.row", { props = { tintColor = "blue", shadow = { radius = 4, offset = { 0, 2 } } } })
"#;

fn patched() -> AstralNodePatch {
    let target = AstralPatchTarget {
        identifier: c"demo.row".as_ptr(),
        kind: c"view".as_ptr(),
        key: "demo.row".len(),
        message_id: 0,
        author_id: 0,
        channel_id: 0,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    };

    let mut patch = AstralNodePatch::default();
    assert_eq!(
        unsafe { astral_lua_patch_node(&raw const target, &raw mut patch) },
        1
    );

    patch
}

fn add(root: &std::path::Path, name: &str, code: &str) {
    let folder = root.join("plugins").join(name);
    write(
        &folder.join("manifest.toml"),
        &format!(
            "id = 'astral.{name}'\nname = '{name}'\nversion = '1.0'\nmin_api_version = '0.26.0'\nmain = 'main.lua'\npermissions = ['ui.patch']\n"
        ),
    );
    write(&folder.join("main.lua"), code);
}

#[test]
fn patches_from_two_plugins_share_named_properties() {
    let root = support::work("patch-props");
    let names: Vec<Option<String>> = ["numberOfLines", "tintColor", "borderBottomColor", "shadow"]
        .iter()
        .map(|name| Some((*name).to_owned()))
        .collect();
    resolve_names(&names);
    add(&root, "first", FIRST);
    add(&root, "second", SECOND);
    start_host(&root, developer_settings(&root), None);

    let patch = patched();
    assert_eq!(patch.fields, PATCH_BACKGROUND | PATCH_PROPS);
    assert_eq!(
        Value::Object(patch.props.as_deref().cloned().unwrap_or_default()),
        json!({
            "numberOfLines": 1,
            "tintColor": "blue",
            "borderBottomColor": 0xFFFF_0000_u32,
            "shadow": { "radius": 4, "offset": [0, 2] },
        })
    );

    stop_host();
}

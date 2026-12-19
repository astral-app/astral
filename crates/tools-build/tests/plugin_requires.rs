use std::collections::BTreeSet;

use astral_tools_build::plugin_requires::{missing_modules, module_path, required_names};

#[test]
fn finds_literal_requires_in_both_call_forms() {
    let source = "local util = require(\"lib.util\")\nlocal text = require 'lib.text'\n-- require(\"lib.commented\")\nlocal shared = require(\"@astral.other/lib.x\")\nlocal dynamic = require(name)\n";
    assert_eq!(
        required_names(source),
        ["lib.util", "lib.text", "@astral.other/lib.x"]
    );
}

#[test]
fn module_names_map_to_files() {
    assert_eq!(module_path("lib.deep.util"), "lib/deep/util.lua");
}

#[test]
fn reports_modules_the_plugin_does_not_ship() {
    let folder = std::env::temp_dir().join(format!("astral-requires-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("lib")).unwrap();
    std::fs::write(
        folder.join("main.lua"),
        "local a = require(\"lib.present\")\nlocal b = require(\"lib.absent\")\nlocal c = require(\"@other.plugin/lib.x\")\n",
    )
    .unwrap();
    std::fs::write(folder.join("lib/present.lua"), "return {}\n").unwrap();
    let shipped: BTreeSet<String> = ["main.lua", "lib/present.lua"].map(String::from).into();
    let sources = ["main.lua".to_owned(), "lib/present.lua".to_owned()];
    let missing = missing_modules(&folder, &sources, &shipped);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(
        missing,
        ["main.lua requires \"lib.absent\", but lib/absent.lua is not in the plugin"]
    );
}

#[test]
fn every_catalog_plugin_ships_what_it_requires() {
    let mut folders = astral_tools_build::repo::plugin_folders().unwrap();
    folders.extend(astral_tools_build::repo::internal_plugin_folders().unwrap());
    for folder in folders {
        let modules = astral_tools_build::signing::plugin_modules(&folder).unwrap();
        let shipped = modules.iter().cloned().collect();
        let missing = missing_modules(&folder, &modules, &shipped);
        assert!(missing.is_empty(), "{}: {missing:?}", folder.display());
    }
}

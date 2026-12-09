use workspace_hack as _;

pub mod android_stub;
pub mod author;
pub mod axml_writer;
pub mod create;
pub mod dev_bridge;
pub mod dex;
pub mod dex_code;
pub mod discord_types;
pub mod doctor;
pub mod e2e;
pub mod editor;
pub mod extension_web;
pub mod fingerprint;
pub mod fuzz;
pub mod i18n;
pub mod mcp;
pub mod palette;
pub mod symbols;
pub mod toml_get;
pub mod usbmux;
pub mod watch;
pub mod wire_diff;
pub mod worker;
pub use astral_checks::{addon_manifests, api_diff, api_floor, bench_lua, changes, check, jni_bindings, lint, lua_casing, lua_enums, lua_format, lua_icons, lua_keywords, lua_permissions, lua_strings, objc_boxing, playground, playground_screens, plugin_tests, pluto, rust_magic, screen_text, settings_schema, stand_in, test, workflow_lint, workflows, yaml_format};
pub use astral_checks::{
    addon_manifests, api_diff, api_floor, bench_lua, changes, check, jni_bindings, lint,
    lua_casing, lua_enums, lua_icons, lua_keywords, lua_permissions, objc_boxing, playground,
    plugin_tests, pluto, rust_magic, rust_padding, settings_schema, stand_in, test, workflows,
};
pub use astral_devices::{
    adb, android, android_compat, android_module, avd, dev, dev_tui, device, ios_package, ios_sdk,
    ios_toolchain, ipa, ipa_groups, sideload, stage, vphone, vphone_client, vphone_deploy,
    vphone_session, vphone_ssh,
};
pub use astral_editor::{dap, framing, lsp};
pub use astral_packaging::{
    adhoc_sign, apk_patcher, apk_signing, axml, compat, deb_reader, deb_writer, ipa_archive,
    ipa_inject, java_keystore, macho, phoenix, wire_probe, zip_align,
};
pub use astral_release::{
    apt_repo, apt_site, bump, catalog, docs_site, feed, readme, release, release_notes, signing,
    site_meta, third_party, version_bump,
};
pub use astral_render::render;
pub use astral_tools_support::{files, flags, problems, repo, sdk_files};

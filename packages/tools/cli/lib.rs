use workspace_hack as _;

pub mod addon_manifests;
pub mod android_stub;
pub mod api_diff;
pub mod api_floor;
pub mod author;
pub mod axml_writer;
pub mod bench_lua;
pub mod changes;
pub mod check;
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
pub mod jni_bindings;
pub mod lint;
pub mod lua_casing;
pub mod lua_enums;
pub mod lua_format;
pub mod lua_icons;
pub mod lua_keywords;
pub mod lua_permissions;
pub mod lua_strings;
pub mod mcp;
pub mod objc_boxing;
pub mod palette;
pub mod playground;
pub mod playground_screens;
pub mod plugin_tests;
pub mod pluto;
pub mod rust_magic;
pub mod screen_text;
pub mod settings_schema;
pub mod stand_in;
pub mod symbols;
pub mod test;
pub mod toml_get;
pub mod usbmux;
pub mod watch;
pub mod wire_diff;
pub mod worker;
pub mod workflow_lint;
pub mod workflows;
pub mod yaml_format;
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

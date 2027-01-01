pub mod adb;
pub mod android;
pub mod android_compat;
pub mod android_module;
pub mod android_symbols;
pub mod app_icons;
pub mod attestation;
pub mod avd;
pub mod bonjour;
pub mod bridge_stream;
pub mod dev;
pub mod dev_bridge;
pub mod dev_tui;
pub mod device;
pub mod host;
pub mod host_name;
pub mod http;
pub mod ios_package;
pub mod ios_sdk;
pub mod ios_toolchain;
pub mod ipa;
pub mod ipa_groups;

#[cfg(target_os = "macos")]
pub mod keychain;

#[cfg(not(target_os = "macos"))]
#[path = "keychain_other.rs"]
pub mod keychain;

#[cfg(target_os = "macos")]
pub mod menu;

#[cfg(not(target_os = "macos"))]
#[path = "menu_other.rs"]
pub mod menu;

pub mod motion;
pub mod ranged;
pub mod saved_files;
pub mod sideload;
pub mod stage;
pub mod symbols;
pub mod usbmux;
pub mod vphone;
pub mod vphone_client;
pub mod vphone_deploy;
pub mod vphone_pretend;
pub mod vphone_session;
pub mod vphone_ssh;

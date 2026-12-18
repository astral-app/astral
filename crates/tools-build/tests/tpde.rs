use std::path::Path;

use astral_tools_build::repo::{TPDE_FLAGS, tpde_flags, tpde_plugin_in, tpde_targets_supported};

const ANDROID: [&str; 2] = ["aarch64-linux-android", "x86_64-linux-android"];

#[test]
fn debug_android_builds_use_tpde_when_the_plugin_exists() {
    let plugin = Path::new("/sysroot/lib/libtpde-plugin.dylib");
    assert_eq!(
        tpde_flags("device", &ANDROID, Some(plugin)),
        Some(TPDE_FLAGS)
    );
}

#[test]
fn tpde_stays_off_without_the_plugin_for_release_or_mach_o() {
    let plugin = Path::new("/sysroot/lib/libtpde-plugin.dylib");
    assert_eq!(tpde_flags("device", &ANDROID, None), None);
    assert_eq!(tpde_flags("release", &ANDROID, Some(plugin)), None);
    assert_eq!(
        tpde_flags("device", &["aarch64-apple-ios"], Some(plugin)),
        None
    );
    assert!(!tpde_targets_supported(&["armv7-linux-androideabi"]));
    assert!(!tpde_targets_supported::<&str>(&[]));
    assert!(tpde_targets_supported(&["x86_64-unknown-linux-gnu"]));
}

#[test]
fn the_plugin_is_found_in_the_sysroot_lib_folder() {
    let sysroot = std::env::temp_dir().join(format!("tpde-sysroot-{}", std::process::id()));
    std::fs::create_dir_all(sysroot.join("lib")).unwrap();
    assert_eq!(tpde_plugin_in(&sysroot), None);
    std::fs::write(sysroot.join("lib/libtpde-plugin.so"), b"").unwrap();
    assert_eq!(
        tpde_plugin_in(&sysroot),
        Some(sysroot.join("lib/libtpde-plugin.so"))
    );
    std::fs::remove_dir_all(&sysroot).unwrap();
}

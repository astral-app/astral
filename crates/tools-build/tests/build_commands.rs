use astral_tools_build::repo::{self, OPTIMISED_COMPILER, WHIZZLER_OPTIMISED, WHIZZLER_QUICK};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::Command;

fn changes(inherited: &[(&str, &str)]) -> BTreeMap<String, Option<String>> {
    let mut command = Command::new("cargo");
    let inherited = inherited
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)));
    repo::leave_whizzler(&mut command, inherited);

    command
        .get_envs()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.map(|value| value.to_string_lossy().into_owned()),
            )
        })
        .collect()
}

#[test]
fn builds_started_through_whizzler_leave_its_compiler_behind() {
    let changed = changes(&[
        ("__WHIZZLER_WRAPPER", "1"),
        ("__WHIZZLER_GEN_DYLIB", "/whizzler/backend.dylib"),
        ("__WHIZZLER_NATIVE_WRAPPERS", "/whizzler/cc-alias"),
        ("RUSTC_WRAPPER", "/whizzler/bin/whizzler"),
        ("RUSTFLAGS", "-Dwarnings"),
        ("PATH", "/whizzler/cc-alias:/usr/bin"),
    ]);

    assert_eq!(changed["RUSTC_WRAPPER"], None);
    assert_eq!(changed["__WHIZZLER_GEN_DYLIB"], None);
    assert_eq!(changed["PATH"].as_deref(), Some("/usr/bin"));
    assert!(!changed.contains_key("RUSTFLAGS"));
}

#[test]
fn a_wrapper_the_developer_chose_stays() {
    let changed = changes(&[("RUSTC_WRAPPER", "sccache"), ("PATH", "/usr/bin")]);

    assert!(!changed.contains_key("RUSTC_WRAPPER"));
    assert!(!changed.contains_key("PATH"));
}

#[test]
fn quick_phone_builds_never_wait_for_link_time_optimisation() {
    for profile in ["dev", "ci", "swap"] {
        assert_eq!(repo::compiler(profile), WHIZZLER_QUICK);
    }

    assert_eq!(WHIZZLER_QUICK.environment, [("WHIZZLER_LTO", "off")]);
}

#[test]
fn the_libraries_people_run_all_come_from_one_compiler() {
    for profile in ["release", "device"] {
        assert_eq!(repo::compiler(profile), OPTIMISED_COMPILER);
    }

    assert_eq!(WHIZZLER_OPTIMISED.environment, [("WHIZZLER_LTO", "1")]);
}

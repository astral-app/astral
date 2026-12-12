use astral_devices::dev_bridge::local_host_name;
use astral_devices::host_name;

#[test]
fn this_mac_has_a_bonjour_name() {
    let name = host_name::local_host_name().expect("local host name");

    assert!(
        local_host_name(&name).is_some(),
        "{name} is not a valid .local name"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn matches_scutil() {
    let output = std::process::Command::new("scutil")
        .args(["--get", "LocalHostName"])
        .output()
        .expect("scutil");

    assert_eq!(
        host_name::local_host_name().as_deref(),
        Some(String::from_utf8_lossy(&output.stdout).trim())
    );
}

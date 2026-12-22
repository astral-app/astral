use astral_devices::host::{find_processes, free_gigabytes, random_hex};

#[test]
fn random_tokens_are_hex_and_differ() {
    let first = random_hex().expect("random");

    assert_eq!(first.len(), 32);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(first, random_hex().expect("random"));
}

#[test]
fn reports_free_space_of_the_root_volume() {
    assert!(free_gigabytes(std::path::Path::new("/")) > 0);
}

#[test]
fn finds_its_own_process_by_path() {
    let me = std::env::current_exe().expect("exe");
    let name = me.file_name().expect("name").to_string_lossy().into_owned();

    assert!(find_processes(&name).contains(&(std::process::id() as i32)));
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "needs a running vphone and Accessibility access"]
fn reads_the_vphone_sync_menu_item() {
    let processes = find_processes("VPhone.bundle/Contents/MacOS/");
    println!("vphone processes: {processes:?}");
    let item = processes
        .into_iter()
        .find_map(|pid| astral_devices::menu::menu_item(pid, "Features", "Sync with Host"))
        .expect("menu item");
    println!(
        "Sync with Host checked: {}",
        astral_devices::menu::is_checked(&item)
    );
}

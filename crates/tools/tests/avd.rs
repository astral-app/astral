use astral_tools::avd::failure;

#[test]
fn finds_a_discord_crash() {
    let log = "I astral: ready\nE AndroidRuntime: FATAL EXCEPTION: main\nE AndroidRuntime: Process: com.discord, PID: 42\n";

    assert_eq!(
        failure(log),
        Some("E AndroidRuntime: FATAL EXCEPTION: main")
    );
}

#[test]
fn finds_a_freeze_and_a_native_crash() {
    let freeze = "E ActivityManager: ANR in com.discord (com.discord/.main.MainActivity)";
    let native = "F libc: Fatal signal 11 (SIGSEGV), code 1 in tid 7 (main), pid 7 (com.discord)";

    assert_eq!(failure(freeze), Some(freeze));
    assert_eq!(failure(native), Some(native));
}

#[test]
fn ignores_other_apps() {
    let log = "E AndroidRuntime: FATAL EXCEPTION: main\nE AndroidRuntime: Process: com.example, PID: 42\nE ActivityManager: ANR in com.example\n";

    assert_eq!(failure(log), None);
}

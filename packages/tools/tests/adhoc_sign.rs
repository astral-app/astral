use std::path::{Path, PathBuf};
use std::process::Command;

use astral_tools::adhoc_sign::{SignOptions, der_entitlements, sign};
use plist::{Dictionary, Value};

fn work(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("astral-adhoc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("work directory");
    directory
}

fn compile(directory: &Path, arguments: &[&str]) -> Option<PathBuf> {
    let source = directory.join("main.c");
    std::fs::write(
        &source,
        "int answer(void) { return 42; }\nint main(void) { return answer() - 42; }\n",
    )
    .expect("source");
    let output = directory.join("binary");
    let status = Command::new("cc")
        .args(arguments)
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .status()
        .ok()?;
    status.success().then_some(output)
}

fn codesign(arguments: &[&str], path: &Path) -> (bool, String) {
    let output = Command::new("codesign")
        .args(arguments)
        .arg(path)
        .output()
        .expect("codesign");
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

fn sign_file(path: &Path, entitlements: Option<&Dictionary>, keep_existing: bool) {
    let data = std::fs::read(path).expect("binary");
    let signed = sign(
        &data,
        &SignOptions {
            identifier: "app.astral.test",
            entitlements,
            keep_existing,
        },
    )
    .expect("signed");
    std::fs::write(path, signed).expect("write");
}

#[test]
fn signed_binaries_verify_and_run() {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return;
    }
    for (name, flags) in [
        ("linker", vec![]),
        ("unsigned", vec!["-Wl,-no_adhoc_codesign"]),
        ("fat", vec!["-arch", "arm64", "-arch", "x86_64"]),
    ] {
        let directory = work(name);
        let binary = compile(&directory, &flags).expect("cc builds the test binary");
        sign_file(&binary, None, true);
        let (verified, report) = codesign(&["--verify", "--strict", "-vvvv"], &binary);
        assert!(verified, "{name}: {report}");
        assert!(
            Command::new(&binary).status().expect("run").success(),
            "{name} did not run"
        );

        // macOS rejects launching an ad-hoc binary with restricted entitlements.
        let mut entitlements = Dictionary::new();
        entitlements.insert("get-task-allow".into(), Value::Boolean(true));
        entitlements.insert(
            "com.apple.security.application-groups".into(),
            Value::Array(vec![Value::String("group.app.astral".into())]),
        );
        sign_file(&binary, Some(&entitlements), true);
        let (verified, report) = codesign(&["--verify", "--strict", "-vvvv"], &binary);
        assert!(verified, "{name}: {report}");
        let (_, details) = codesign(&["-dvvv", "--entitlements", "-"], &binary);
        assert!(details.contains("Signature=adhoc"), "{name}: {details}");
        assert!(details.contains("group.app.astral"), "{name}: {details}");
        sign_file(&binary, None, true);
        let (verified, report) = codesign(&["--verify", "--strict", "-vvvv"], &binary);
        assert!(verified, "{name} after re-signing: {report}");
        let (_, kept) = codesign(&["-d", "--entitlements", "-"], &binary);
        assert!(
            kept.contains("group.app.astral"),
            "{name} lost its entitlements: {kept}"
        );
        let _ = std::fs::remove_dir_all(&directory);
    }
}

#[test]
fn der_entitlements_match_apples_encoding() {
    let mut entitlements = Dictionary::new();
    entitlements.insert("b".into(), Value::Boolean(true));
    entitlements.insert("a".into(), Value::String("x".into()));
    let encoded = der_entitlements(&entitlements).expect("der");
    assert_eq!(
        encoded,
        vec![
            0x70, 0x15, 0x02, 0x01, 0x01, 0xb0, 0x10, 0x30, 0x06, 0x0c, 0x01, b'a', 0x0c, 0x01,
            b'x', 0x30, 0x06, 0x0c, 0x01, b'b', 0x01, 0x01, 0xff
        ]
    );
}

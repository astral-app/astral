#![cfg(target_os = "macos")]

use std::path::Path;
use std::process::Command;

fn compile(source: &str, output: &Path, extra: &[&str]) {
    let file = output.with_extension("c");
    std::fs::write(&file, source).expect("source");
    let status = Command::new("cc")
        .args(extra)
        .arg(&file)
        .arg("-o")
        .arg(output)
        .status()
        .expect("cc");
    assert!(status.success());
    std::fs::remove_file(file).expect("cleanup");
}

fn development_certificates() -> Vec<Vec<u8>> {
    let output = Command::new("security")
        .args(["find-certificate", "-a", "-p", "-c", "Apple Development"])
        .output()
        .expect("security");
    let text = String::from_utf8_lossy(&output.stdout);

    text.split("-----END CERTIFICATE-----")
        .filter_map(|block| block.split("-----BEGIN CERTIFICATE-----").nth(1))
        .map(|body| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD
                .decode(body.split_whitespace().collect::<String>())
                .expect("base64")
        })
        .collect()
}

fn info_plist(identifier: &str, executable: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>CFBundleIdentifier</key><string>{identifier}</string>\
         <key>CFBundleExecutable</key><string>{executable}</string>\
         </dict></plist>"
    )
}

#[test]
#[ignore = "needs an Apple Development identity in the login keychain"]
fn signed_bundle_passes_codesign_verify() {
    let work = std::env::temp_dir().join(format!("astral-sign-{}", std::process::id()));
    let app = work.join("Test.app");
    let framework = app.join("Frameworks/Inner.framework");
    std::fs::create_dir_all(&framework).expect("folders");
    std::fs::create_dir_all(app.join("en.lproj")).expect("lproj");
    std::fs::write(app.join("en.lproj/Main.strings"), "\"a\" = \"b\";").expect("strings");
    std::fs::write(app.join("asset.txt"), "hello").expect("asset");
    std::fs::write(
        app.join("Info.plist"),
        info_plist("app.astral.signtest", "Test"),
    )
    .expect("info");
    std::fs::write(
        framework.join("Info.plist"),
        info_plist("app.astral.signtest.inner", "Inner"),
    )
    .expect("framework info");
    compile("int main(void) { return 0; }", &app.join("Test"), &[]);
    compile(
        "int inner(void) { return 1; }",
        &framework.join("Inner"),
        &["-dynamiclib"],
    );
    compile(
        "int extra(void) { return 2; }",
        &app.join("Frameworks/libextra.dylib"),
        &["-dynamiclib"],
    );

    let signer = astral_devices::keychain::find_identity(&development_certificates(), "TESTTEAM00")
        .expect("identity");
    let mut entitlements = plist::Dictionary::new();
    entitlements.insert("get-task-allow".into(), plist::Value::Boolean(true));
    astral_tools_build::bundle_sign::sign_bundle(&app, &signer, Some(&entitlements)).expect("sign");

    let output = Command::new("codesign")
        .args(["--verify", "--deep", "--strict", "-vvvv"])
        .arg(&app)
        .output()
        .expect("codesign");
    let report = String::from_utf8_lossy(&output.stderr).into_owned();
    std::fs::remove_dir_all(&work).expect("cleanup");
    assert!(output.status.success(), "{report}");
}

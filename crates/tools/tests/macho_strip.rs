#![cfg(target_os = "macos")]

use std::path::Path;
use std::process::Command;

use astral_tools::adhoc_sign::{SignOptions, sign};
use astral_tools::macho_strip::strip_local_symbols;

fn run(program: &str, arguments: &[&str], directory: &Path) -> String {
    let output = Command::new(program)
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect(program);
    assert!(
        output.status.success(),
        "{program} {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn stripped_dylib_keeps_exports_and_still_loads() {
    let work = std::env::temp_dir().join(format!("astral-strip-{}", std::process::id()));
    std::fs::create_dir_all(&work).expect("work");
    std::fs::write(
        work.join("library.c"),
        "#include <stdio.h>\nstatic int hidden_helper(int value) { return value * 3; }\n\
         int exported_answer(void) { printf(\"loaded\\n\"); return hidden_helper(14); }\n",
    )
    .expect("library");
    std::fs::write(
        work.join("main.c"),
        "int exported_answer(void);\nint main(void) { return exported_answer() == 42 ? 0 : 1; }\n",
    )
    .expect("main");
    run(
        "cc",
        &[
            "-g",
            "-arch",
            "arm64",
            "-arch",
            "x86_64",
            "-dynamiclib",
            "-install_name",
            "@executable_path/libprobe.dylib",
            "library.c",
            "-o",
            "libprobe.dylib",
        ],
        &work,
    );

    let library = work.join("libprobe.dylib");
    let original = std::fs::read(&library).expect("read");
    let stripped = strip_local_symbols(&original).expect("strip");
    let signed = sign(
        &stripped,
        &SignOptions {
            identifier: "probe",
            ..Default::default()
        },
    )
    .expect("sign");
    std::fs::write(&library, &signed).expect("write");

    let symbols = run("nm", &["-m", "libprobe.dylib"], &work);
    assert!(!symbols.contains("hidden_helper"), "{symbols}");
    assert!(symbols.contains("_exported_answer"), "{symbols}");
    assert!(signed.len() <= original.len() + 1024);

    run("codesign", &["--verify", "libprobe.dylib"], &work);
    run("cc", &["main.c", "-L.", "-lprobe", "-o", "probe"], &work);
    assert_eq!(run("./probe", &[], &work), "loaded\n");

    std::fs::remove_dir_all(&work).expect("cleanup");
}

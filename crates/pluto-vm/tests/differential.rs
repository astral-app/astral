use std::fs;
use std::path::Path;

fn scripts() -> Vec<std::path::PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts");
    let mut scripts: Vec<_> = fs::read_dir(directory)
        .expect("scripts directory")
        .map(|entry| entry.expect("script entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "pluto")
        })
        .collect();
    scripts.sort();
    scripts
}

#[test]
fn every_script_prints_what_c_pluto_printed() {
    let mut failures = Vec::new();

    for script in scripts() {
        let source = fs::read(&script).expect("readable script");
        let expected = fs::read_to_string(script.with_extension("expected"))
            .expect("expected output beside the script");
        let name = format!(
            "@{}",
            script
                .file_name()
                .and_then(|name| name.to_str())
                .expect("utf-8 name")
        );
        let actual = astral_pluto_vm::run_to_string(&source, &name);

        if actual != expected {
            let first_difference = actual
                .lines()
                .zip(expected.lines())
                .position(|(left, right)| left != right)
                .unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));
            failures.push(format!(
                "{}: line {}\n  rust: {:?}\n  c:    {:?}",
                name,
                first_difference + 1,
                actual.lines().nth(first_difference),
                expected.lines().nth(first_difference)
            ));
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

use crate::problems;
use crate::repo;

const EXPORTS: [&str; 2] = ["#[unsafe(no_mangle)]", "#[unsafe(export_name"];

const ENTRY_POINTS: [&str; 11] = [
    "crates/catalog/",
    "crates/phone/tests/fast_clock.rs",
    "crates/pluto-vm/src/wasm.rs",
    "crates/shader/src/exports.rs",
    "crates/signed-app/",
    "crates/site/",
    "crates/studio/",
    "crates/studio-projects/",
    "crates/tools",
    "apps/android/native/src/lib.rs",
    "apps/ios/",
];

pub fn findings(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            EXPORTS
                .iter()
                .any(|export| line.trim_start().starts_with(export))
        })
        .map(|(index, _)| index + 1)
        .collect()
}

pub fn check_all() -> Result<(), String> {
    let files: Vec<String> = repo::tracked_files(&["crates/*.rs", "apps/*.rs"])?
        .into_iter()
        .filter(|path| !ENTRY_POINTS.iter().any(|entry| path.starts_with(entry)))
        .collect();

    problems::check_files("rust exports", &files, |source| {
        findings(source)
            .into_iter()
            .map(|line| {
                (
                    line,
                    "export only what a host, a browser or a phone loads; crates call each other as Rust"
                        .to_owned(),
                )
            })
            .collect()
    })
}

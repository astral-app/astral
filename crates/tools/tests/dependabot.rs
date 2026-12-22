use astral_tools::dependabot::{CheckRun, Verdict, update_types, verdict};

fn run(name: &str, status: &str, conclusion: Option<&str>) -> CheckRun {
    CheckRun {
        name: name.to_owned(),
        status: status.to_owned(),
        conclusion: conclusion.map(str::to_owned),
    }
}

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

const MINOR: &str = "build(deps): bump serde\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  update-type: version-update:semver-minor\n";

const MAJOR: &str = "build(deps): bump toml\n\n  update-type: version-update:semver-major\n  update-type: version-update:semver-minor\n";

#[test]
fn reads_distinct_update_types() {
    assert_eq!(
        update_types(MAJOR),
        vec![
            "version-update:semver-major".to_owned(),
            "version-update:semver-minor".to_owned()
        ]
    );
    assert!(update_types("chore: bump").is_empty());
}

#[test]
fn merges_a_passing_minor_update() {
    let runs = [
        run("CI result", "completed", Some("success")),
        run("Lint (rust)", "completed", Some("success")),
        run("Check with blaze", "completed", Some("skipped")),
        run(
            "Merge dependency updates once checks pass",
            "in_progress",
            None,
        ),
    ];

    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &runs),
        Verdict::Merge
    );
}

#[test]
fn leaves_major_updates_for_review() {
    assert!(matches!(
        verdict(MAJOR, &files(&["Cargo.lock"]), &[]),
        Verdict::MajorUpdate(_)
    ));
}

#[test]
fn merges_submodule_bumps_without_metadata_only_when_every_file_is_vendored() {
    let passing = [run("CI result", "completed", Some("success"))];

    assert_eq!(
        verdict("chore: bump pluto", &files(&["vendor/pluto"]), &passing),
        Verdict::Merge
    );
    assert_eq!(
        verdict(
            "chore: bump pluto",
            &files(&["vendor/pluto", "Cargo.lock"]),
            &passing
        ),
        Verdict::NoMetadata
    );
}

#[test]
fn waits_for_running_checks_and_names_failing_ones() {
    let running = [run("Lint (rust)", "queued", None)];
    let failed = [
        run("Lint (rust)", "completed", Some("failure")),
        run("Test (rust)", "completed", Some("success")),
    ];

    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &running),
        Verdict::Running
    );
    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &failed),
        Verdict::Failing(vec!["failure Lint (rust)".to_owned()])
    );
}

#[test]
fn waits_until_checks_have_been_created() {
    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &[]),
        Verdict::Running
    );
}

#[test]
fn waits_for_the_aggregate_ci_result() {
    let runs = [run("CodeQL", "completed", Some("success"))];

    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &runs),
        Verdict::Running
    );
}

#[test]
fn skipped_aggregate_ci_does_not_authorize_a_merge() {
    let runs = [run("CI result", "completed", Some("skipped"))];

    assert_eq!(
        verdict(MINOR, &files(&["Cargo.lock"]), &runs),
        Verdict::Running
    );
}

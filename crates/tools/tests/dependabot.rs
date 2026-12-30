use astral_tools::dependabot::{CheckRun, Verdict, update_types, verdict};

fn run(name: &str, status: &str, conclusion: Option<&str>) -> CheckRun {
    CheckRun {
        name: name.to_owned(),
        status: status.to_owned(),
        conclusion: conclusion.map(str::to_owned),
    }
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
        run("Lint (rust)", "completed", Some("success")),
        run("Check with blaze", "completed", Some("skipped")),
        run(
            "Merge dependency updates once checks pass",
            "in_progress",
            None,
        ),
    ];

    let ci = run("CI", "completed", Some("success"));

    assert_eq!(verdict(MINOR, &runs, Some(&ci)), Verdict::Merge);
}

#[test]
fn leaves_major_updates_for_review() {
    assert!(matches!(verdict(MAJOR, &[], None), Verdict::MajorUpdate(_)));
}

#[test]
fn waits_for_running_checks_and_names_failing_ones() {
    let running = [run("Lint (rust)", "queued", None)];
    let failed = [
        run("Lint (rust)", "completed", Some("failure")),
        run("Test (rust)", "completed", Some("success")),
    ];

    assert_eq!(verdict(MINOR, &running, None), Verdict::Running);
    assert_eq!(
        verdict(MINOR, &failed, None),
        Verdict::Failing(vec!["failure Lint (rust)".to_owned()])
    );
}

#[test]
fn waits_until_checks_have_been_created() {
    assert_eq!(verdict(MINOR, &[], None), Verdict::Running);
}

#[test]
fn waits_until_the_whole_ci_run_passed() {
    let runs = [run("Lint and test", "completed", Some("success"))];

    for (status, conclusion) in [
        ("in_progress", None),
        ("completed", Some("skipped")),
        ("completed", Some("cancelled")),
        ("completed", Some("failure")),
    ] {
        let ci = run("CI", status, conclusion);

        assert_eq!(
            verdict(MINOR, &runs, Some(&ci)),
            Verdict::Running,
            "{status} {conclusion:?}"
        );
    }

    assert_eq!(verdict(MINOR, &runs, None), Verdict::Running);
}

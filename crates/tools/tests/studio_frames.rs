use astral_tools::studio_frames::{BUDGET_MS, Frames, Report, judge};

fn report(high: f64, problem: Option<&str>) -> Report {
    Report {
        browser: String::new(),
        drawing: String::new(),
        problem: problem.map(str::to_owned),
        reports: vec![Frames {
            kind: "scroll".to_owned(),
            frames: 10,
            median: 1.0,
            high,
            worst: high,
        }],
    }
}

#[test]
fn slow_or_broken_runs_fail() {
    assert!(judge(&report(5.0, None), BUDGET_MS).is_ok());
    assert!(judge(&report(9.0, None), BUDGET_MS).is_err());
    assert!(judge(&report(5.0, Some("lost")), BUDGET_MS).is_err());
}

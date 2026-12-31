use astral_tools::step_times::{Slower, Timed, report, slower, timed_steps};
use serde_json::json;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3_600;

fn ran(step: &str, hours_ago: i64, seconds: i64) -> Timed {
    Timed {
        step: step.to_owned(),
        started: NOW - hours_ago * HOUR,
        seconds,
    }
}

fn history(step: &str, before: [i64; 5], today: [i64; 5]) -> Vec<Timed> {
    let old = before
        .into_iter()
        .enumerate()
        .map(|(index, seconds)| ran(step, 30 + 20 * index as i64, seconds));
    let new = today
        .into_iter()
        .enumerate()
        .map(|(index, seconds)| ran(step, 1 + index as i64, seconds));

    old.chain(new).collect()
}

#[test]
fn a_step_that_jumped_is_found_and_slow_days_are_not() {
    let steps = [
        history("Test", [4, 5, 4, 90, 5], [560, 580, 6, 570, 7]),
        history(
            "Build",
            [200, 210, 190, 220, 200],
            [300, 310, 290, 305, 295],
        ),
        history(
            "Affected tests",
            [5, 6, 5, 7, 400],
            [300, 310, 290, 305, 295],
        ),
        history("Restore", [2, 2, 2, 2, 2], [20, 25, 22, 21, 23]),
    ]
    .concat();

    assert_eq!(
        slower(&steps, NOW),
        [Slower {
            step: "Test".to_owned(),
            before: 5,
            now: 560,
        }]
    );
}

#[test]
fn too_few_runs_say_nothing() {
    let steps = [ran("Test", 40, 4), ran("Test", 2, 900), ran("Test", 1, 900)];

    assert_eq!(slower(&steps, NOW), []);
}

#[test]
fn only_passed_steps_count_and_runners_stay_apart() {
    let step = |name: &str, conclusion: &str| {
        json!({
            "name": name,
            "conclusion": conclusion,
            "started_at": "2026-12-26T09:00:00Z",
            "completed_at": "2026-12-26T09:01:30Z",
        })
    };
    let jobs = json!({ "jobs": [
        { "name": "Rust", "labels": ["self-hosted"], "steps": [step("Test", "success"), step("Lint", "failure"), step("Wait for the homelab", "success")] },
        { "name": "Rust", "labels": ["ubuntu-latest"], "steps": [step("Test", "success")] },
    ] });
    let steps = timed_steps("ci.yml", &jobs);

    assert_eq!(
        steps
            .iter()
            .map(|step| step.step.as_str())
            .collect::<Vec<_>>(),
        [
            "ci.yml: Rust / Test (homelab)",
            "ci.yml: Rust / Test (GitHub)"
        ]
    );
    assert!(steps.iter().all(|step| step.seconds == 90));
}

#[test]
fn the_report_lists_each_step() {
    let text = report(&[Slower {
        step: "ci.yml: A | B / Test (GitHub)".to_owned(),
        before: 4,
        now: 560,
    }]);

    assert!(text.contains("| ci.yml: A \\| B / Test (GitHub) | 4 s | 560 s |"));
}

#[test]
fn a_step_the_homelab_took_over_does_not_count() {
    let step = |name: &str, conclusion: &str| {
        json!({
            "name": name,
            "conclusion": conclusion,
            "started_at": "2026-12-26T09:00:00Z",
            "completed_at": "2026-12-26T09:01:30Z",
        })
    };
    let count = |upload: &str| {
        let steps = [
            step("Archive the affected tests", "success"),
            step("Upload", upload),
        ];
        let jobs =
            json!({ "jobs": [{ "name": "Rust", "labels": ["ubuntu-latest"], "steps": steps }] });

        timed_steps("ci.yml", &jobs)
            .iter()
            .filter(|timed| timed.step.contains("Archive"))
            .count()
    };

    assert_eq!(count("success"), 1);
    assert_eq!(count("skipped"), 0);
}

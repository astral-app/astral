use astral_service::workflows::due;

const QUARTER_HOUR_MS: i64 = 900_000;
const QUARTERS_A_DAY: i64 = 96;

fn starts_in_a_day(workflow: &str) -> usize {
    (0..QUARTERS_A_DAY)
        .flat_map(|quarter| due(quarter * QUARTER_HOUR_MS))
        .filter(|started| *started == workflow)
        .count()
}

#[test]
fn each_workflow_starts_as_often_as_its_own_schedule_asks() {
    assert_eq!(starts_in_a_day("crash-issues.yml"), 96);
    assert_eq!(starts_in_a_day("dependabot-merge.yml"), 96);
    assert_eq!(starts_in_a_day("discord-pin.yml"), 24);
    assert_eq!(starts_in_a_day("beta.yml"), 24);
    assert_eq!(starts_in_a_day("discord-compat.yml"), 4);
}

#[test]
fn a_late_timer_still_starts_the_workflows_of_its_quarter() {
    let on_time: Vec<_> = due(2 * QUARTER_HOUR_MS).collect();
    let late: Vec<_> = due(2 * QUARTER_HOUR_MS + 40_000).collect();
    assert_eq!(on_time, late);
    assert!(on_time.contains(&"beta.yml"));
}

#[test]
fn every_started_workflow_can_be_started_by_hand() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");

    for workflow in (0..QUARTERS_A_DAY).flat_map(|quarter| due(quarter * QUARTER_HOUR_MS)) {
        let source = std::fs::read_to_string(folder.join(workflow)).expect(workflow);
        assert!(source.contains("\n  workflow_dispatch:"), "{workflow}");
    }
}

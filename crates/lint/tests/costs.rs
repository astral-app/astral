use astral_lint::costs::{StageCost, cost_hints};

fn cost(stage: &str, runs: u64, total_ms: f64, worst_ms: f64) -> StageCost {
    StageCost {
        stage: stage.to_owned(),
        runs,
        total_ms,
        worst_ms,
    }
}

#[test]
fn hints_sit_on_the_line_that_registered_each_stage() {
    let source = "local x = 1\nastral.ui.decorate(astral.Target.MessageAuthor, fn() end)\nastral.events.on(astral.Event.MessageCreate, fn() end)\nastral.events.on(astral.Event.MessageCreateLater, fn() end)\n";
    let hints = cost_hints(
        source,
        &[
            cost("decorate", 4, 2.0, 1.2),
            cost("message.create", 1, 0.05, 0.05),
            cost("timer", 3, 1.0, 0.5),
            cost("start", 1, 3.0, 3.0),
        ],
    );
    let placed: Vec<(usize, &str)> = hints
        .iter()
        .map(|hint| (hint.line, hint.message.as_str()))
        .collect();

    assert_eq!(
        placed,
        [
            (
                2,
                "decorate: 4 runs in the phone, 0.50 ms on average, 1.20 ms at worst"
            ),
            (
                3,
                "message.create: 1 run in the phone, 50 µs on average, 50 µs at worst"
            ),
            (
                1,
                "start: 1 run in the phone, 3.00 ms on average, 3.00 ms at worst"
            ),
        ]
    );
}

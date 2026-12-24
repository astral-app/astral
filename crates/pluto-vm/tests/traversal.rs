use std::time::{Duration, Instant};

use astral_pluto_vm::{Vm, display};

const ROUNDS: usize = 5;

fn run(source: &str) -> String {
    match Vm::new().run(source.as_bytes(), "=traversal") {
        Ok(results) => results.iter().map(display).collect::<Vec<_>>().join(" "),
        Err(error) => panic!("{}", display(&error.value())),
    }
}

fn fastest(source: &str) -> Duration {
    (0..ROUNDS)
        .map(|_| {
            let started = Instant::now();
            run(source);
            started.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn walk(length: usize, rounds: usize) -> String {
    format!(
        "local t, total = {{}}, 0 for i = 1, {length} do t[i] = i end
        for _ = 1, {rounds} do for _, v in pairs(t) do total += v end end return total"
    )
}

#[test]
fn walking_a_long_list_costs_the_same_per_item() {
    let short = fastest(&walk(200, 500));
    let long = fastest(&walk(100_000, 1));
    assert!(long < short * 10, "{long:?} against {short:?}");
}

#[test]
fn clearing_a_table_while_walking_it_leaves_nothing() {
    for fill in [
        "t.x = 1 t[2] = 2 t[1] = 1",
        "t.a = 1 t.b = 1 t[3] = 3 t[2] = 2 t[1] = 1",
        "for i = 100, 1, -1 do t[i] = i t['k' .. i] = i end",
        "for i = 1, 100 do t[i] = i t['k' .. i] = i end",
        "t[2] = 2 t.y = 1 t[2] = nil t.x = 1 t[1] = 1 t[2] = 2",
    ] {
        let source = format!(
            "local t, count, seen = {{}}, 0, 0 {fill}
            for _ in pairs(t) do count += 1 end
            for k in pairs(t) do t[k] = nil seen += 1 end
            return next(t) == nil and seen == count"
        );
        assert_eq!(run(&source), "true", "{fill}");
    }
}

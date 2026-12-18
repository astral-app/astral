use astral_phone::Chaos;
use serde_json::{Value, json};

const RUNS: usize = 2000;

fn outcomes(seed: u64) -> Vec<Option<i64>> {
    let mut chaos = Chaos::new(seed);
    let request = json!({ "url": "https://example.com/" });

    (0..RUNS)
        .map(|_| {
            chaos
                .request(&request)
                .map(|answer| answer["status"].as_i64().unwrap_or(-1))
        })
        .collect()
}

#[test]
fn the_same_seed_breaks_the_same_requests() {
    assert_eq!(outcomes(7), outcomes(7));
    assert_ne!(outcomes(7), outcomes(8));
}

#[test]
fn about_a_fifth_of_requests_fail_in_every_way() {
    let results = outcomes(42);
    let failed = results.iter().flatten().count();
    let share = failed as f64 / RUNS as f64;

    assert!((0.17..0.27).contains(&share), "{share}");

    for status in [0, 429, 503] {
        assert!(results.contains(&Some(status)), "{status}");
    }
}

#[test]
fn a_rate_limit_says_when_to_retry() {
    let mut chaos = Chaos::new(42);
    let request = json!({ "url": "https://example.com/" });
    let limited: Value = std::iter::repeat_with(|| chaos.request(&request))
        .take(RUNS)
        .flatten()
        .find(|answer| answer["status"] == 429)
        .expect("a rate limit");

    assert_eq!(limited["headers"]["retry-after"], "2");
    assert_eq!(limited["ok"], false);
}

#[test]
fn system_events_wait_then_come_spaced_out() {
    let mut chaos = Chaos::new(3);

    assert_eq!(chaos.system_event(0.0), None);
    assert_eq!(chaos.system_event(4_999.0), None);
    assert!(chaos.system_event(5_000.0).is_some());
    assert_eq!(chaos.system_event(5_001.0), None);

    let fired = (0..=60)
        .filter_map(|second| chaos.system_event(5_000.0 + f64::from(second) * 1_000.0))
        .count();

    assert!((3..=8).contains(&fired), "{fired}");
}

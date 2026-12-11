use astral_core::support::trace;

#[test]
fn records_spans_as_a_chrome_trace() {
    trace::begin();

    {
        let _outer = trace::span("outer");
        let _inner = trace::span_with("start", "astral.sample");
    }

    let built = trace::chrome_trace();
    let events = built["traceEvents"].as_array().expect("events");
    let named = |name: &str| events.iter().find(|event| event["name"] == name).cloned();
    let outer = named("outer").expect("outer span");
    let inner = named("start astral.sample").expect("inner span");
    assert_eq!(outer["ph"], "X");
    assert!(outer["dur"].as_u64() >= inner["dur"].as_u64());
    assert!(inner["ts"].as_u64() >= outer["ts"].as_u64());
    assert!(
        events
            .iter()
            .any(|event| event["ph"] == "M" && event["tid"] == outer["tid"])
    );
}

#[test]
fn thread_samples_mark_busy_threads() {
    let worker = std::thread::Builder::new()
        .name("busy-sample".into())
        .spawn(|| {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(150);
            let mut spins = 0u64;

            while std::time::Instant::now() < until {
                spins = std::hint::black_box(spins.wrapping_add(1));
            }

            spins
        })
        .expect("worker");
    trace::sample_threads(
        std::time::Duration::from_millis(120),
        std::time::Duration::from_millis(5),
    );
    worker.join().expect("worker joined");

    let built = trace::chrome_trace();
    let events = built["traceEvents"].as_array().expect("events");
    let thread = events
        .iter()
        .find(|event| event["name"] == "thread_name" && event["args"]["name"] == "busy-sample")
        .and_then(|event| event["tid"].as_u64())
        .expect("named worker");
    let busy: f64 = events
        .iter()
        .filter(|event| event["cat"] == "runtime" && event["tid"] == thread)
        .filter_map(|event| event["args"]["cpuMs"].as_f64())
        .sum();

    assert!(busy > 0.0, "{busy} ms");
}

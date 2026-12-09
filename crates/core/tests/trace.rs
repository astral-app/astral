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

use astral_core::app::bridge_discovery::{Found, found, normalized_code, pair_with, set_found};

fn bridge(name: &str) -> Found {
    Found {
        name: name.into(),
        bridge: format!("http://{name}.local:9325"),
        fallback: "http://192.168.1.20:9325".into(),
    }
}

#[test]
fn codes_ignore_case_spaces_and_dashes() {
    assert_eq!(normalized_code(" abcd-efgh jkmn-pqrs "), "ABCDEFGHJKMNPQRS");
}

#[test]
fn short_codes_never_pair() {
    assert_eq!(pair_with(&bridge("studio"), "ABCD-EFGH"), None);
}

#[test]
fn found_bridges_sort_and_report_changes_once() {
    assert!(set_found(vec![
        bridge("zeta"),
        bridge("alpha"),
        bridge("alpha")
    ]));
    assert!(!set_found(vec![bridge("alpha"), bridge("zeta")]));
    let names: Vec<String> = found().into_iter().map(|found| found.name).collect();
    assert_eq!(names, ["alpha", "zeta"]);
}

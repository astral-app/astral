use astral_crash_intake::crash::{Crash, Issue};
use astral_crash_intake::fixes::Fix;
use serde_json::{Value, json};

fn report(version: &str) -> Value {
    json!({ "kind": "crash", "title": "x", "environment": { "astral": version, "platform": "ios" } })
}

fn issue() -> Issue {
    Issue {
        number: 7,
        url: "https://github.com/astral-app/astral/issues/7".to_owned(),
    }
}

#[test]
fn a_hundred_reports_count_as_a_hundred_and_ask_for_one_issue() {
    let mut crash = Crash::first(&report("0.96.0"));
    let news = (0..100).filter(|_| crash.note(&report("0.96.0"))).count();

    assert_eq!((crash.count, news), (100, 1));
    crash.filed(issue(), crash.news);
    assert!(!crash.is_pending());
    assert!(!crash.note(&report("0.96.0")));
    assert_eq!(crash.count, 101);
}

#[test]
fn news_that_arrives_while_an_issue_is_written_stays_pending() {
    let mut crash = Crash::first(&report("0.96.0"));
    crash.note(&report("0.96.0"));
    let told = crash.news;
    assert!(crash.note(&report("0.97.0")));
    crash.filed(issue(), told);
    assert!(crash.is_pending());
    crash.filed(issue(), crash.news);
    assert!(!crash.is_pending());
}

#[test]
fn a_crash_that_comes_back_after_its_fix_is_news_until_the_issue_says_so() {
    let mut crash = Crash::first(&report("0.96.0"));
    crash.note(&report("0.96.0"));
    crash.filed(issue(), crash.news);
    let fix = Fix {
        addon: None,
        version: "0.96.0".to_owned(),
    };
    assert!(crash.record(Some(fix.clone())));
    assert!(crash.note(&report("0.96.0")));
    assert!(crash.returned && crash.fixed.is_none());
    assert!(!crash.record(Some(fix)));
    crash.filed(issue(), crash.news);
    assert!(!crash.returned);
}

#[test]
fn what_the_server_kept_before_can_still_be_read() {
    let old =
        json!({ "report": report("0.1.0"), "count": 2, "versions": ["0.1.0"], "issue": issue() });
    let crash: Crash = serde_json::from_value(old).expect("an old record");

    assert!(!crash.is_pending());
    assert_eq!(crash.count, 2);
}

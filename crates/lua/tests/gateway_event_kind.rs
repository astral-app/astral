use std::time::Instant;

use astral_lua::host::events::{EventKind, event_kind};

fn member_list_frame(members: usize) -> Vec<u8> {
    let frame = member_list_body(members);

    format!(r#"{{"t":"GUILD_MEMBER_LIST_UPDATE","s":42,"op":0,"d":{frame}}}"#).into_bytes()
}

fn trailing_name_frame(members: usize) -> Vec<u8> {
    let frame = member_list_body(members);

    format!(r#"{{"op":0,"s":42,"d":{frame},"t":"GUILD_MEMBER_LIST_UPDATE"}}"#).into_bytes()
}

fn member_list_body(members: usize) -> String {
    let items: Vec<String> = (0..members)
        .map(|index| {
            format!(r#"{{"member":{{"user":{{"id":"{index}","username":"user{index}","avatar":null}},"roles":["1","2"],"presence":{{"status":"online","activities":[]}}}}}}"#)
        })
        .collect();

    format!(
        r#"{{"guild_id":"1","ops":[{{"op":"SYNC","items":[{}]}}]}}"#,
        items.join(",")
    )
}

#[test]
fn reads_the_event_name_wherever_it_sits() {
    assert_eq!(
        event_kind(br#"{"t":"MESSAGE_CREATE","d":{}}"#),
        EventKind::Named("MESSAGE_CREATE".into())
    );
    assert_eq!(
        event_kind(&member_list_frame(3)),
        EventKind::Named("GUILD_MEMBER_LIST_UPDATE".into())
    );
    assert_eq!(
        event_kind(&trailing_name_frame(3)),
        EventKind::Named("GUILD_MEMBER_LIST_UPDATE".into())
    );
    assert_eq!(event_kind(br#"{"op":11,"t":null}"#), EventKind::Unnamed);
    assert_eq!(event_kind(br#"{"op":11}"#), EventKind::Unnamed);
    assert_eq!(event_kind(br#"{"t":"AB"}"#), EventKind::Named("AB".into()));
    assert_eq!(event_kind(b"not json"), EventKind::Unreadable);
    assert_eq!(event_kind(br#"{"t":5}"#), EventKind::Unreadable);
}

#[derive(serde::Deserialize)]
struct SerdeKind {
    #[serde(rename = "t", default)]
    kind: Option<String>,
}

#[test]
#[ignore = "timing comparison; run with --ignored --nocapture"]
fn event_kind_is_faster_than_a_full_serde_parse() {
    compare("name first", &member_list_frame(2000));
    compare("name last", &trailing_name_frame(2000));
}

fn compare(label: &str, frame: &[u8]) {
    let rounds = 200;
    let started = Instant::now();

    for _ in 0..rounds {
        assert!(
            serde_json::from_slice::<SerdeKind>(frame)
                .expect("serde")
                .kind
                .is_some()
        );
    }

    let serde = started.elapsed();
    let started = Instant::now();

    for _ in 0..rounds {
        assert!(matches!(event_kind(frame), EventKind::Named(_)));
    }

    let sonic = started.elapsed();
    println!(
        "{label}, {} KiB frame: serde {:?}/frame, sonic-rs {:?}/frame",
        frame.len() / 1024,
        serde / rounds,
        sonic / rounds
    );
    assert!(sonic < serde);
}

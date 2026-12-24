use astral_service::phone_installs::{Sent, read_sent};

#[test]
fn only_a_known_kind_and_a_plain_id_can_be_sent_to_a_phone() {
    assert_eq!(
        read_sent(br#"{"kind":"icon-pack","id":"astral.solar"}"#),
        Some(Sent {
            kind: "icon-pack".into(),
            id: "astral.solar".into()
        })
    );

    assert!(read_sent(br#"{"kind":"bundle","id":"campfire"}"#).is_some());

    for refused in [
        r#"{"kind":"url","id":"astral.solar"}"#,
        r#"{"kind":"plugin","id":"https://evil.example"}"#,
        r#"{"kind":"plugin","id":""}"#,
        r#"{"kind":"plugin"}"#,
        "",
    ] {
        assert_eq!(read_sent(refused.as_bytes()), None, "{refused}");
    }

    let long = format!(
        r#"{{"kind":"plugin","id":"a","note":"{}"}}"#,
        "x".repeat(2000)
    );
    assert_eq!(read_sent(long.as_bytes()), None);
}

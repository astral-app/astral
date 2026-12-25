use astral_service::studio_files::{absent, file_key, read_list};
use astral_service::studio_shares::{read_share, share_id};
use serde_json::json;

fn hash(digit: &str) -> String {
    digit.repeat(64)
}

#[test]
fn a_list_holds_only_hashes_and_each_once() {
    let list = |files: Vec<String>| read_list(json!({ "files": files }).to_string().as_bytes());

    assert_eq!(
        list(vec![hash("b"), hash("a"), hash("b")]),
        Some(vec![hash("a"), hash("b")])
    );
    assert_eq!(list(vec!["../secret".into()]), None);
    assert_eq!(list(vec![hash("A")]), None);
    assert_eq!(list(vec![hash("a"); 1001]), None);
    assert_eq!(read_list(b"[]"), None);
}

#[test]
fn only_files_the_account_lacks_are_asked_for() {
    assert_eq!(
        absent(vec![hash("a"), hash("b")], &[hash("a")]),
        [hash("b")]
    );
    assert_eq!(file_key("7", &hash("a")), format!("files/7/{}", hash("a")));
}

#[test]
fn a_share_needs_a_document_and_real_files() {
    let share = json!({ "document": { "title": "Mine" }, "files": [hash("a")] });

    assert_eq!(
        read_share(share.to_string().as_bytes()).map(|share| share.files),
        Some(vec![hash("a")])
    );
    assert_eq!(read_share(br#"{"document":"text","files":[]}"#), None);
    assert_eq!(read_share(br#"{"document":{},"files":["x"]}"#), None);
    assert_eq!(read_share(&vec![b' '; (512 << 10) + 1]), None);
}

#[test]
fn sharing_the_same_addon_again_keeps_its_link() {
    let id = share_id("7", "{}", "[]");

    assert_eq!(id, share_id("7", "{}", "[]"));
    assert_eq!(id.len(), 32);
    assert_ne!(id, share_id("8", "{}", "[]"));
    assert_ne!(id, share_id("7", "{}", r#"["a"]"#));
}

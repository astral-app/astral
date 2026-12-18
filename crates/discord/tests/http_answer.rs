use astral_discord::http_answer::{MAX_RESPONSE_BYTES, TOO_LARGE, answer, failure};
use serde_json::json;

#[test]
fn a_text_answer_keeps_its_body_and_status() {
    let shaped = answer(
        "https://a.example/",
        201,
        &json!({ "x": "1" }),
        b"hello".to_vec(),
        "h2",
    );

    assert_eq!(shaped["ok"], json!(true));
    assert_eq!(shaped["status"], json!(201));
    assert_eq!(shaped["body"], json!("hello"));
    assert_eq!(shaped["headers"]["x"], json!("1"));
    assert!(shaped.get("error").is_none());
}

#[test]
fn a_binary_answer_comes_back_as_base64() {
    let shaped = answer(
        "https://a.example/",
        200,
        &json!({}),
        vec![0xff, 0x00, 0xfe],
        "h2",
    );

    assert_eq!(shaped["body"], json!(""));
    assert_eq!(shaped["body_base64"], json!("/wD+"));
}

#[test]
fn an_answer_over_the_limit_is_cut_and_not_ok() {
    let limit = usize::try_from(MAX_RESPONSE_BYTES).unwrap();
    let shaped = answer(
        "https://a.example/",
        200,
        &json!({}),
        vec![b'a'; limit + 5],
        "h2",
    );

    assert_eq!(shaped["ok"], json!(false));
    assert_eq!(shaped["error"], json!(TOO_LARGE));
    assert_eq!(shaped["body"].as_str().map(str::len), Some(limit));
}

#[test]
fn a_failure_has_no_status_and_names_the_error() {
    let shaped = failure("https://a.example/", "the server could not be reached");

    assert_eq!(shaped["status"], json!(0));
    assert_eq!(shaped["ok"], json!(false));
    assert_eq!(shaped["error"], json!("the server could not be reached"));
}

use astral_github_app::key::{claim, pkcs8, token};
use astral_service::github_identity::base64url;
use serde_json::Value;

const PKCS1: &str = "-----BEGIN RSA PRIVATE KEY-----\nAQID\n-----END RSA PRIVATE KEY-----\n";

#[test]
fn a_key_file_from_github_becomes_one_the_runtime_imports() {
    let wrapped = pkcs8(PKCS1).expect("a key");

    assert_eq!(wrapped[..2], [0x30, 23]);
    assert_eq!(wrapped[wrapped.len() - 5..], [0x04, 3, 1, 2, 3]);
    assert_eq!(
        pkcs8("-----BEGIN PRIVATE KEY-----\nAQID\n-----END PRIVATE KEY-----"),
        Some(vec![1, 2, 3])
    );
    assert_eq!(pkcs8("not a key"), None);
}

#[test]
fn a_long_key_says_its_length_in_several_bytes() {
    let body = "AAAA".repeat(400);
    let wrapped = pkcs8(&format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{body}\n-----END RSA PRIVATE KEY-----"
    ))
    .expect("a key");
    let length = usize::from(wrapped[2]) << 8 | usize::from(wrapped[3]);

    assert_eq!(wrapped[..2], [0x30, 0x82]);
    assert_eq!(length, wrapped.len() - 4);
}

#[test]
fn an_app_says_who_it_is_for_less_than_ten_minutes() {
    let signed = token(&claim("Iv1.app", 1_000), &[1, 2, 3]);
    let parts: Vec<&str> = signed.split('.').collect();
    let claims: Value =
        serde_json::from_slice(&base64url(parts[1]).expect("base64")).expect("json");

    assert_eq!(parts[2], "AQID");
    assert_eq!(claims["iss"], "Iv1.app");
    assert!(claims["exp"].as_i64().expect("an end") - 1_000 < 600);
    assert!(claims["iat"].as_i64().expect("a start") < 1_000);
}

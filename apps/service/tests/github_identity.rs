use astral_service::github_identity::{base64url, read_token};
use serde_json::{Value, json};

const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const NOW: i64 = 1_000_000;

fn encode(bytes: &[u8]) -> String {
    let mut text = String::new();

    for group in bytes.chunks(3) {
        let mut padded = [0; 4];
        padded[1..=group.len()].copy_from_slice(group);
        let bits = u32::from_be_bytes(padded);

        for index in 0..=group.len() {
            let digit = bits >> (18 - 6 * index) & 63;
            text.push(char::from(DIGITS[digit as usize]));
        }
    }

    text
}

fn claims() -> Value {
    json!({
        "iss": "https://token.actions.githubusercontent.com",
        "aud": "https://api.astral.llc",
        "repository": "astral-app/astral",
        "ref": "refs/heads/main",
        "workflow_ref": "astral-app/astral/.github/workflows/catalog.yml@refs/heads/main",
        "nbf": NOW - 10,
        "exp": NOW + 300,
    })
}

fn token(algorithm: &str, claims: &Value) -> String {
    let header = json!({ "alg": algorithm, "kid": "one" }).to_string();

    format!(
        "{}.{}.{}",
        encode(header.as_bytes()),
        encode(claims.to_string().as_bytes()),
        encode(b"signature")
    )
}

fn allowed(claims: &Value) -> bool {
    read_token(&token("RS256", claims)).is_some_and(|token| token.claims.may_publish(NOW))
}

#[test]
fn a_token_is_taken_apart() {
    let text = token("RS256", &claims());
    let read = read_token(&text).expect("token");

    assert_eq!(read.key, "one");
    assert_eq!(read.signature, b"signature");
    assert!(text.starts_with(read.signed));
    assert!(read_token(&token("none", &claims())).is_none());
    assert!(read_token(&token("HS256", &claims())).is_none());
    assert!(read_token("not.a.token").is_none());
    assert_eq!(base64url("_-8"), Some(vec![0xff, 0xef]));
    assert_eq!(base64url("a"), None);
}

#[test]
fn only_publishing_workflows_of_main_are_allowed() {
    assert!(allowed(&claims()));

    for (name, value) in [
        ("iss", json!("https://example.com")),
        ("aud", json!("https://github.com/astral-app")),
        ("repository", json!("someone/astral")),
        ("ref", json!("refs/pull/1/merge")),
        (
            "workflow_ref",
            json!("astral-app/astral/.github/workflows/ci.yml@refs/heads/main"),
        ),
        (
            "workflow_ref",
            json!("astral-app/astral/.github/workflows/catalog.yml@refs/heads/other"),
        ),
        ("exp", json!(NOW)),
        ("nbf", json!(NOW + 600)),
    ] {
        let mut changed = claims();
        changed[name] = value;
        assert!(!allowed(&changed), "{changed}");
    }
}

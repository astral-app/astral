use astral_core::support::crypto::sha256;
use astral_core::support::value_cache::{decode, encode};

#[test]
fn round_trips_a_catalog_shaped_value() {
    let catalog = serde_json::json!({
        "astral": { "version": "0.11.0", "minimum": 3 },
        "plugins": [{ "id": "x", "name": "X", "base": "https://a", "size": 18_446_744_073_709_551_615_u64, "ratio": 0.5, "tags": [] }],
        "revoked": null,
    });
    let source = sha256(b"index");

    assert_eq!(decode(source, &encode(source, &catalog)), Some(catalog));
}

#[test]
fn ignores_a_cache_built_from_other_source() {
    let encoded = encode(sha256(b"old"), &serde_json::json!({ "a": 1 }));

    assert_eq!(decode(sha256(b"new"), &encoded), None);
    assert_eq!(decode(sha256(b"old"), &encoded[..3]), None);
}

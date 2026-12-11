use astral_base::crypto::hex;
use astral_lua::host::crypto::{constant_time_equal, hmac_sha256_bytes, random, uuid_v4};

#[test]
fn hmac_matches_rfc_4231() {
    assert_eq!(
        hex(&hmac_sha256_bytes(b"Jefe", b"what do ya want for nothing?")),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    assert_eq!(
        hex(&hmac_sha256_bytes(
            &[0xaa; 131],
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        )),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

#[test]
fn uuids_are_version_4_and_random() {
    let first = uuid_v4().expect("uuid");

    assert_eq!(first.len(), 36);
    assert_eq!(&first[14..15], "4");
    assert!(matches!(&first[19..20], "8" | "9" | "a" | "b"));
    assert_ne!(first, uuid_v4().expect("uuid"));
    assert_ne!(random(32).expect("random"), random(32).expect("random"));
}

#[test]
fn equality_checks_length_and_every_byte() {
    assert!(constant_time_equal(b"token", b"token"));
    assert!(!constant_time_equal(b"token", b"tokem"));
    assert!(!constant_time_equal(b"token", b"tokens"));
}

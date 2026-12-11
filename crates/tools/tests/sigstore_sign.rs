use astral_tools::sigstore_sign::{bundle, hashed_rekord, tlog_entry, token_subject};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::json;

#[test]
fn reads_the_subject_from_a_github_token() {
    let claims = URL_SAFE_NO_PAD.encode(r#"{"sub":"repo:astral-app/addons:ref:refs/heads/main"}"#);
    let token = format!("header.{claims}.signature");

    assert_eq!(
        token_subject(&token).expect("subject"),
        "repo:astral-app/addons:ref:refs/heads/main"
    );
}

#[test]
fn turns_a_rekor_reply_into_a_bundle_entry() {
    let entry = json!({
        "body": "Ym9keQ==",
        "integratedTime": 1_765_000_000,
        "logID": "c0d23d6ad406973f",
        "logIndex": 42,
        "verification": {
            "signedEntryTimestamp": "c2V0",
            "inclusionProof": {
                "logIndex": 40,
                "rootHash": "00ff",
                "treeSize": 99,
                "hashes": ["0102"],
                "checkpoint": "rekor.sigstore.dev - 1\n99\n",
            },
        },
    });
    let tlog = tlog_entry(&entry).expect("tlog");

    assert_eq!(tlog["logIndex"], "42");
    assert_eq!(tlog["integratedTime"], "1765000000");
    assert_eq!(
        tlog["logId"]["keyId"],
        STANDARD.encode([0xc0, 0xd2, 0x3d, 0x6a, 0xd4, 0x06, 0x97, 0x3f])
    );
    assert_eq!(
        tlog["inclusionProof"]["rootHash"],
        STANDARD.encode([0x00, 0xff])
    );
    assert_eq!(
        tlog["inclusionProof"]["hashes"][0],
        STANDARD.encode([0x01, 0x02])
    );
    assert_eq!(tlog["inclusionPromise"]["signedEntryTimestamp"], "c2V0");
    assert_eq!(tlog["canonicalizedBody"], "Ym9keQ==");
}

#[test]
fn bundle_carries_what_the_core_verifier_reads() {
    let digest = [7u8; 32];
    let signature = [9u8; 70];
    let record = hashed_rekord(
        &digest,
        &signature,
        "-----BEGIN CERTIFICATE-----\nAA==\n-----END CERTIFICATE-----\n",
    );
    let document = bundle(&[1, 2, 3], &digest, &signature, &json!({"logIndex": "1"}));

    assert_eq!(
        record["spec"]["signature"]["content"],
        STANDARD.encode(signature)
    );
    assert_eq!(record["spec"]["data"]["hash"]["value"], "07".repeat(32));
    assert_eq!(
        document["verificationMaterial"]["certificate"]["rawBytes"],
        STANDARD.encode([1, 2, 3])
    );
    assert_eq!(
        document["messageSignature"]["signature"],
        STANDARD.encode(signature)
    );
    assert_eq!(
        document["messageSignature"]["messageDigest"]["algorithm"],
        "SHA2_256"
    );
}

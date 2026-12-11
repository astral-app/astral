use astral_core::plugins::repositories::valid_key;
use astral_core::plugins::signatures::verify;
use astral_core::plugins::sigstore;
use astral_core::support::base64::encode_base64;

const ARTIFACT: &[u8] = include_bytes!("data/sigstore/signed.whl");
const BUNDLE: &str = include_str!("data/sigstore/signed.whl.sigstore.json");
const SIGNER: &str = "trailofbits/rfc8785.py";

fn key(repository: &str) -> String {
    format!("{}{repository}", sigstore::PREFIX)
}

#[test]
fn a_github_actions_bundle_verifies_for_its_repository() {
    assert!(sigstore::verify(SIGNER, ARTIFACT, BUNDLE.as_bytes()));
    assert!(sigstore::verify(
        "TrailOfBits/RFC8785.py",
        ARTIFACT,
        BUNDLE.as_bytes()
    ));
    assert!(verify(
        key(SIGNER).as_bytes(),
        ARTIFACT,
        encode_base64(BUNDLE.as_bytes()).as_bytes()
    ));
}

#[test]
fn a_bundle_from_another_repository_is_rejected() {
    assert!(!sigstore::verify(
        "trailofbits/rfc8785",
        ARTIFACT,
        BUNDLE.as_bytes()
    ));
    assert!(!sigstore::verify(
        "someone/else",
        ARTIFACT,
        BUNDLE.as_bytes()
    ));
}

#[test]
fn a_changed_artifact_is_rejected() {
    let mut changed = ARTIFACT.to_vec();
    changed[100] ^= 1;

    assert!(!sigstore::verify(SIGNER, &changed, BUNDLE.as_bytes()));
}

#[test]
fn a_forged_log_promise_is_rejected() {
    let bundle: serde_json::Value = serde_json::from_str(BUNDLE).unwrap();
    let mut forged = bundle.clone();
    forged["verificationMaterial"]["tlogEntries"][0]["integratedTime"] =
        serde_json::Value::String("1710888077".into());
    let mut unlogged = bundle;
    unlogged["verificationMaterial"]["tlogEntries"][0]
        .as_object_mut()
        .unwrap()
        .remove("inclusionPromise");

    assert!(!sigstore::verify(
        SIGNER,
        ARTIFACT,
        forged.to_string().as_bytes()
    ));
    assert!(!sigstore::verify(
        SIGNER,
        ARTIFACT,
        unlogged.to_string().as_bytes()
    ));
}

#[test]
fn sigstore_keys_name_a_github_repository() {
    assert!(valid_key(&key("owner/repo")));
    assert!(valid_key(&key("my-org/addons.repo")));
    assert!(!valid_key(&key("owner")));
    assert!(!valid_key(&key("owner/repo/extra")));
    assert!(!valid_key(&key("../repo")));
    assert!(!valid_key(&key("owner/repo?x")));
}

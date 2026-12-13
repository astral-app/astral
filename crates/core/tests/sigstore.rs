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

const PROVENANCE: &str = include_str!("data/sigstore/gh-provenance.sigstore.json");
const PROVENANCE_REPOSITORY: &str = "cli/cli";
const PROVENANCE_WORKFLOW: &str = "deployment.yml";
const ATTESTED_DEB: &str = "eef63efde703127117947baa68b4b21d29b3959a839a5ff131bcbad5e1967ba2";

fn digest(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

#[test]
fn a_build_provenance_attestation_verifies_for_each_subject() {
    assert!(sigstore::verify_attestation(
        PROVENANCE_REPOSITORY,
        PROVENANCE_WORKFLOW,
        &digest(ATTESTED_DEB),
        PROVENANCE.as_bytes()
    ));
}

#[test]
fn an_attestation_rejects_other_files_workflows_and_repositories() {
    let attested = digest(ATTESTED_DEB);
    let mut other = attested.clone();
    other[0] ^= 1;

    assert!(!sigstore::verify_attestation(
        PROVENANCE_REPOSITORY,
        PROVENANCE_WORKFLOW,
        &other,
        PROVENANCE.as_bytes()
    ));
    assert!(!sigstore::verify_attestation(
        PROVENANCE_REPOSITORY,
        "release.yml",
        &attested,
        PROVENANCE.as_bytes()
    ));
    assert!(!sigstore::verify_attestation(
        "astral-app/astral",
        PROVENANCE_WORKFLOW,
        &attested,
        PROVENANCE.as_bytes()
    ));
}

#[test]
fn a_tampered_attestation_payload_is_rejected() {
    let mut bundle: serde_json::Value = serde_json::from_str(PROVENANCE).unwrap();
    let payload = bundle["dsseEnvelope"]["payload"].as_str().unwrap();
    let decoded = astral_core::support::base64::decode_base64(payload).unwrap();
    let swapped = String::from_utf8(decoded)
        .unwrap()
        .replace(ATTESTED_DEB, &"0".repeat(64));
    bundle["dsseEnvelope"]["payload"] = encode_base64(swapped.as_bytes()).into();

    assert!(!sigstore::verify_attestation(
        PROVENANCE_REPOSITORY,
        PROVENANCE_WORKFLOW,
        &digest(&"0".repeat(64)),
        bundle.to_string().as_bytes()
    ));
}

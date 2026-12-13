use ring::signature::{ECDSA_P256_SHA256_ASN1, ECDSA_P384_SHA384_ASN1, UnparsedPublicKey};
use serde_json::Value;
use x509_cert::Certificate;
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::der::{Decode, Encode};
use x509_cert::ext::pkix::SubjectAltName;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::spki::SubjectPublicKeyInfoOwned;

use crate::support::crypto::{hex, sha256};

pub const PREFIX: &str = "sigstore:github:";
const FULCIO_INTERMEDIATE: &[u8] =
    include_bytes!("../../../../keys/sigstore/fulcio-intermediate.der");
const REKOR_KEY: &[u8] = include_bytes!("../../../../keys/sigstore/rekor.der");
const GITHUB_ISSUER: &str = "https://token.actions.githubusercontent.com";
const ISSUER_V2: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.4.1.57264.1.8");
const ISSUER_V1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.4.1.57264.1.1");
const MAX_REPOSITORY: usize = 140;
const IN_TOTO: &str = "application/vnd.in-toto+json";
const DER_UTF8_STRING: u8 = 0x0c;

pub fn repository(key: &str) -> Option<&str> {
    let repository = key.trim().strip_prefix(PREFIX)?;
    let (owner, name) = repository.split_once('/')?;
    let part_valid = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };

    (repository.len() <= MAX_REPOSITORY && part_valid(owner) && part_valid(name))
        .then_some(repository)
}

pub fn verify(repository: &str, message: &[u8], bundle: &[u8]) -> bool {
    verified(repository, message, bundle).is_some()
}

pub fn verify_attestation(repository: &str, workflow: &str, digest: &[u8], bundle: &[u8]) -> bool {
    attested(repository, workflow, digest, bundle).is_some()
}

struct Signed {
    leaf_der: Vec<u8>,
    leaf: Certificate,
}

fn signed_by<'a>(bundle: &'a Value, identity: &str) -> Option<(Signed, &'a Value)> {
    let leaf_der = leaf_certificate(bundle)?;
    let leaf = Certificate::from_der(&leaf_der).ok()?;
    let entry = bundle.pointer("/verificationMaterial/tlogEntries/0")?;
    let integrated_time = number(entry.get("integratedTime")?)?;

    issued_by_fulcio(&leaf)?;
    signed_by_github_workflow(&leaf, identity)?;
    within_validity(&leaf, integrated_time)?;
    logged_in_rekor(entry, integrated_time)?;

    Some((Signed { leaf_der, leaf }, entry))
}

fn verified(repository: &str, message: &[u8], bundle: &[u8]) -> Option<()> {
    let bundle: Value = serde_json::from_slice(bundle).ok()?;
    let identity = format!("https://github.com/{repository}/.github/workflows/");
    let (signed, entry) = signed_by(&bundle, &identity)?;
    let signature_text = bundle.pointer("/messageSignature/signature")?.as_str()?;
    let signature = decoded(signature_text.as_bytes())?;
    let digest = sha256(message);

    message_digest_matches(&bundle, &digest)?;
    leaf_key(&signed.leaf)?.verify(message, &signature).ok()?;
    body_matches(entry, &digest, signature_text, &signed.leaf_der)
}

fn attested(repository: &str, workflow: &str, digest: &[u8], bundle: &[u8]) -> Option<()> {
    let bundle: Value = serde_json::from_slice(bundle).ok()?;
    let identity = format!("https://github.com/{repository}/.github/workflows/{workflow}@");
    let (signed, entry) = signed_by(&bundle, &identity)?;
    let envelope = bundle.get("dsseEnvelope")?;
    let payload_type = envelope.get("payloadType")?.as_str()?;
    let payload = decoded(envelope.get("payload")?.as_str()?.as_bytes())?;
    let signature_text = envelope.pointer("/signatures/0/sig")?.as_str()?;
    let signature = decoded(signature_text.as_bytes())?;

    (payload_type == IN_TOTO).then_some(())?;
    leaf_key(&signed.leaf)?
        .verify(&pre_authentication(payload_type, &payload), &signature)
        .ok()?;
    subject_has_digest(&payload, &hex(digest))?;
    envelope_logged(entry, &payload, signature_text, &signed.leaf_der)
}

fn leaf_key(leaf: &Certificate) -> Option<UnparsedPublicKey<&[u8]>> {
    key_of(
        leaf.tbs_certificate().subject_public_key_info(),
        &ECDSA_P256_SHA256_ASN1,
    )
}

fn pre_authentication(payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let mut message = format!(
        "DSSEv1 {} {payload_type} {} ",
        payload_type.len(),
        payload.len()
    )
    .into_bytes();
    message.extend_from_slice(payload);
    message
}

fn subject_has_digest(payload: &[u8], digest: &str) -> Option<()> {
    let statement: Value = serde_json::from_slice(payload).ok()?;

    statement
        .get("subject")?
        .as_array()?
        .iter()
        .any(|subject| {
            subject
                .pointer("/digest/sha256")
                .and_then(Value::as_str)
                .is_some_and(|stated| stated.eq_ignore_ascii_case(digest))
        })
        .then_some(())
}

fn envelope_logged(entry: &Value, payload: &[u8], signature: &str, leaf_der: &[u8]) -> Option<()> {
    let body = decoded(entry.get("canonicalizedBody")?.as_str()?.as_bytes())?;
    let body: Value = serde_json::from_slice(&body).ok()?;
    let spec = body.get("spec")?;
    let logged = spec.pointer("/signatures/0")?;

    (body.get("kind")?.as_str()? == "dsse"
        && spec.pointer("/payloadHash/algorithm")?.as_str()? == "sha256"
        && spec.pointer("/payloadHash/value")?.as_str()? == hex(&sha256(payload))
        && logged.get("signature")?.as_str()? == signature
        && pem_der(logged.get("verifier")?.as_str()?)?.as_slice() == leaf_der)
        .then_some(())
}

fn pem_der(encoded: &str) -> Option<Vec<u8>> {
    let pem = decoded(encoded.as_bytes())?;
    let body: String = std::str::from_utf8(&pem)
        .ok()?
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();

    decoded(body.as_bytes())
}

fn leaf_certificate(bundle: &Value) -> Option<Vec<u8>> {
    let material = bundle.get("verificationMaterial")?;
    let raw = material
        .pointer("/certificate/rawBytes")
        .or_else(|| material.pointer("/x509CertificateChain/certificates/0/rawBytes"))?
        .as_str()?;

    decoded(raw.as_bytes())
}

fn decoded(text: &[u8]) -> Option<Vec<u8>> {
    crate::support::base64::decode_base64(std::str::from_utf8(text).ok()?)
}

fn number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn key_of<'a>(
    info: &'a SubjectPublicKeyInfoOwned,
    algorithm: &'static ring::signature::EcdsaVerificationAlgorithm,
) -> Option<UnparsedPublicKey<&'a [u8]>> {
    Some(UnparsedPublicKey::new(
        algorithm,
        info.subject_public_key.as_bytes()?,
    ))
}

fn issued_by_fulcio(leaf: &Certificate) -> Option<()> {
    let intermediate = Certificate::from_der(FULCIO_INTERMEDIATE).ok()?;
    let signed = leaf.tbs_certificate().to_der().ok()?;

    (leaf.tbs_certificate().issuer() == intermediate.tbs_certificate().subject()).then_some(())?;
    key_of(
        intermediate.tbs_certificate().subject_public_key_info(),
        &ECDSA_P384_SHA384_ASN1,
    )?
    .verify(&signed, leaf.signature().as_bytes()?)
    .ok()
}

fn signed_by_github_workflow(leaf: &Certificate, workflows: &str) -> Option<()> {
    let (_, names) = leaf
        .tbs_certificate()
        .get_extension::<SubjectAltName>()
        .ok()??;
    let identity_matches = names.0.iter().any(|name| match name {
        GeneralName::UniformResourceIdentifier(uri) => {
            let uri = uri.as_str();
            uri.len() > workflows.len()
                && uri.is_char_boundary(workflows.len())
                && uri[..workflows.len()].eq_ignore_ascii_case(workflows)
                && uri.contains('@')
        }
        _ => false,
    });

    (identity_matches && oidc_issuer(leaf).as_deref() == Some(GITHUB_ISSUER)).then_some(())
}

fn oidc_issuer(leaf: &Certificate) -> Option<String> {
    let extension = |oid: ObjectIdentifier| {
        leaf.tbs_certificate()
            .extensions()?
            .iter()
            .find(|extension| extension.extn_id == oid)
            .map(|extension| extension.extn_value.as_bytes())
    };

    if let Some(value) = extension(ISSUER_V2) {
        let (&tag, rest) = value.split_first()?;
        let (&length, text) = rest.split_first()?;
        return (tag == DER_UTF8_STRING && usize::from(length) == text.len())
            .then(|| String::from_utf8(text.to_vec()).ok())
            .flatten();
    }

    extension(ISSUER_V1).and_then(|value| String::from_utf8(value.to_vec()).ok())
}

fn within_validity(leaf: &Certificate, time: i64) -> Option<()> {
    let validity = leaf.tbs_certificate().validity();
    let seconds = |moment: x509_cert::time::Time| {
        i64::try_from(moment.to_unix_duration().as_secs()).unwrap_or(i64::MAX)
    };

    (seconds(validity.not_before) <= time && time <= seconds(validity.not_after)).then_some(())
}

fn message_digest_matches(bundle: &Value, digest: &[u8]) -> Option<()> {
    let Some(stated) = bundle.pointer("/messageSignature/messageDigest") else {
        return Some(());
    };
    let algorithm = stated.get("algorithm")?.as_str()?;
    let value = stated.get("digest")?.as_str()?;

    (algorithm == "SHA2_256" && decoded(value.as_bytes()).as_deref() == Some(digest)).then_some(())
}

fn logged_in_rekor(entry: &Value, integrated_time: i64) -> Option<()> {
    let rekor = SubjectPublicKeyInfoOwned::from_der(REKOR_KEY).ok()?;
    let log_id = sha256(REKOR_KEY);
    let stated_id = entry.pointer("/logId/keyId")?.as_str()?;
    let body = entry.get("canonicalizedBody")?.as_str()?;
    let index = number(entry.get("logIndex")?)?;
    let promise = entry
        .pointer("/inclusionPromise/signedEntryTimestamp")?
        .as_str()?;

    (decoded(stated_id.as_bytes())? == log_id
        && body
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')))
    .then_some(())?;

    let payload = format!(
        r#"{{"body":"{body}","integratedTime":{integrated_time},"logID":"{}","logIndex":{index}}}"#,
        hex(&log_id)
    );

    key_of(&rekor, &ECDSA_P256_SHA256_ASN1)?
        .verify(payload.as_bytes(), &decoded(promise.as_bytes())?)
        .ok()
}

fn body_matches(entry: &Value, digest: &[u8], signature: &str, leaf_der: &[u8]) -> Option<()> {
    let body = decoded(entry.get("canonicalizedBody")?.as_str()?.as_bytes())?;
    let body: Value = serde_json::from_slice(&body).ok()?;
    let spec = body.get("spec")?;
    (body.get("kind")?.as_str()? == "hashedrekord"
        && spec.pointer("/data/hash/algorithm")?.as_str()? == "sha256"
        && spec.pointer("/data/hash/value")?.as_str()? == hex(digest)
        && spec.pointer("/signature/content")?.as_str()? == signature
        && pem_der(spec.pointer("/signature/publicKey/content")?.as_str()?)?.as_slice() == leaf_der)
        .then_some(())
}

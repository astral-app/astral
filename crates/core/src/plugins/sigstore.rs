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

fn verified(repository: &str, message: &[u8], bundle: &[u8]) -> Option<()> {
    let bundle: Value = serde_json::from_slice(bundle).ok()?;
    let leaf_der = leaf_certificate(&bundle)?;
    let leaf = Certificate::from_der(&leaf_der).ok()?;
    let signature_text = bundle.pointer("/messageSignature/signature")?.as_str()?;
    let signature = decoded(signature_text.as_bytes())?;
    let digest = sha256(message);
    let entry = bundle.pointer("/verificationMaterial/tlogEntries/0")?;
    let integrated_time = number(entry.get("integratedTime")?)?;

    issued_by_fulcio(&leaf)?;
    signed_by_github_workflow(&leaf, repository)?;
    within_validity(&leaf, integrated_time)?;
    message_digest_matches(&bundle, &digest)?;
    key_of(
        leaf.tbs_certificate().subject_public_key_info(),
        &ECDSA_P256_SHA256_ASN1,
    )?
    .verify(message, &signature)
    .ok()?;
    logged_in_rekor(entry, integrated_time)?;
    body_matches(entry, &digest, signature_text, &leaf_der)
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

fn signed_by_github_workflow(leaf: &Certificate, repository: &str) -> Option<()> {
    let workflows = format!("https://github.com/{repository}/.github/workflows/");
    let (_, names) = leaf
        .tbs_certificate()
        .get_extension::<SubjectAltName>()
        .ok()??;
    let identity_matches = names.0.iter().any(|name| match name {
        GeneralName::UniformResourceIdentifier(uri) => {
            let uri = uri.as_str();
            uri.len() > workflows.len()
                && uri.is_char_boundary(workflows.len())
                && uri[..workflows.len()].eq_ignore_ascii_case(&workflows)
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
    let pem = decoded(
        spec.pointer("/signature/publicKey/content")?
            .as_str()?
            .as_bytes(),
    )?;
    let pem_body: String = std::str::from_utf8(&pem)
        .ok()?
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();

    (body.get("kind")?.as_str()? == "hashedrekord"
        && spec.pointer("/data/hash/algorithm")?.as_str()? == "sha256"
        && spec.pointer("/data/hash/value")?.as_str()? == hex(digest)
        && spec.pointer("/signature/content")?.as_str()? == signature
        && decoded(pem_body.as_bytes())?.as_slice() == leaf_der)
        .then_some(())
}

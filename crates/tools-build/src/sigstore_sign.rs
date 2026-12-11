use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FULCIO: &str = "https://fulcio.sigstore.dev/api/v2/signingCert";
const REKOR: &str = "https://rekor.sigstore.dev/api/v1/log/entries";
const AUDIENCE: &str = "sigstore";
const BUNDLE_MEDIA_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
const P256_SPKI_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

struct Ephemeral {
    pair: EcdsaKeyPair,
    random: SystemRandom,
}

impl Ephemeral {
    fn generate() -> Result<Self, String> {
        let random = SystemRandom::new();
        let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random)
            .map_err(|_| "Failed to generate an ephemeral signing key".to_owned())?;
        let pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, document.as_ref(), &random)
                .map_err(|_| "Failed to load the ephemeral signing key".to_owned())?;
        Ok(Self { pair, random })
    }

    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        self.pair
            .sign(&self.random, message)
            .map(|signature| signature.as_ref().to_vec())
            .map_err(|_| "Failed to sign with the ephemeral key".to_owned())
    }

    fn public_pem(&self) -> String {
        let mut der = P256_SPKI_PREFIX.to_vec();
        der.extend_from_slice(self.pair.public_key().as_ref());
        pem("PUBLIC KEY", &der)
    }
}

fn pem(label: &str, der: &[u8]) -> String {
    let body = STANDARD.encode(der);
    let lines: Vec<&str> = body
        .as_bytes()
        .chunks(64)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

fn pem_der(text: &str) -> Result<Vec<u8>, String> {
    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    STANDARD
        .decode(body)
        .map_err(|error| format!("Failed to decode certificate PEM: {error}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn post(url: &str, body: &Value) -> Result<Value, String> {
    ureq::post(url)
        .set("Content-Type", "application/json")
        .send_json(body.clone())
        .map_err(|error| format!("Failed to post to {url}: {error}"))?
        .into_json()
        .map_err(|error| format!("Failed to read the reply from {url}: {error}"))
}

fn github_token() -> Result<String, String> {
    let url = std::env::var("ACTIONS_ID_TOKEN_REQUEST_URL")
        .map_err(|_| "keyless signing needs a GitHub Actions OIDC token (id-token: write)")?;
    let bearer = std::env::var("ACTIONS_ID_TOKEN_REQUEST_TOKEN")
        .map_err(|_| "ACTIONS_ID_TOKEN_REQUEST_TOKEN is not set")?;
    let reply: Value = ureq::get(&format!("{url}&audience={AUDIENCE}"))
        .set("Authorization", &format!("Bearer {bearer}"))
        .call()
        .map_err(|error| format!("Failed to fetch the OIDC token: {error}"))?
        .into_json()
        .map_err(|error| format!("Failed to read the OIDC token: {error}"))?;

    reply
        .get("value")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "OIDC reply has no token".into())
}

pub fn token_subject(token: &str) -> Result<String, String> {
    let payload = token.split('.').nth(1).ok_or("OIDC token is not a JWT")?;
    let claims: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(payload.trim_end_matches('='))
            .map_err(|error| format!("Failed to decode the OIDC token: {error}"))?,
    )
    .map_err(|error| format!("Failed to parse the OIDC claims: {error}"))?;

    claims
        .get("email")
        .or_else(|| claims.get("sub"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "OIDC token has no subject".into())
}

fn certificate_chain(key: &Ephemeral, token: &str) -> Result<Vec<String>, String> {
    let proof = key.sign(token_subject(token)?.as_bytes())?;
    let reply = post(
        FULCIO,
        &json!({
            "credentials": { "oidcIdentityToken": token },
            "publicKeyRequest": {
                "publicKey": { "algorithm": "ECDSA", "content": key.public_pem() },
                "proofOfPossession": STANDARD.encode(proof),
            },
        }),
    )?;
    let chain = reply
        .pointer("/signedCertificateEmbeddedSct/chain/certificates")
        .or_else(|| reply.pointer("/signedCertificateDetachedSct/chain/certificates"))
        .and_then(Value::as_array)
        .ok_or("Fulcio returned no certificate chain")?;

    Ok(chain
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}

pub fn hashed_rekord(digest: &[u8], signature: &[u8], leaf_pem: &str) -> Value {
    json!({
        "apiVersion": "0.0.1",
        "kind": "hashedrekord",
        "spec": {
            "signature": {
                "content": STANDARD.encode(signature),
                "publicKey": { "content": STANDARD.encode(leaf_pem) },
            },
            "data": { "hash": { "algorithm": "sha256", "value": hex(digest) } },
        },
    })
}

fn hex_to_base64(text: &str) -> Result<String, String> {
    let bytes: Result<Vec<u8>, _> = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2).unwrap_or(""), 16))
        .collect();
    bytes
        .map(|bytes| STANDARD.encode(bytes))
        .map_err(|error| format!("Failed to decode hex {text}: {error}"))
}

fn text_of(entry: &Value, pointer: &str) -> Result<String, String> {
    match entry.pointer(pointer) {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Number(number)) => Ok(number.to_string()),
        _ => Err(format!("Rekor entry has no {pointer}")),
    }
}

pub fn tlog_entry(entry: &Value) -> Result<Value, String> {
    let proof = entry.pointer("/verification/inclusionProof");
    let hashes: Result<Vec<String>, String> = proof
        .and_then(|proof| proof.get("hashes"))
        .and_then(Value::as_array)
        .map(|hashes| {
            hashes
                .iter()
                .filter_map(Value::as_str)
                .map(hex_to_base64)
                .collect()
        })
        .unwrap_or_else(|| Ok(Vec::new()));
    let mut tlog = json!({
        "logIndex": text_of(entry, "/logIndex")?,
        "logId": { "keyId": hex_to_base64(&text_of(entry, "/logID")?)? },
        "kindVersion": { "kind": "hashedrekord", "version": "0.0.1" },
        "integratedTime": text_of(entry, "/integratedTime")?,
        "inclusionPromise": {
            "signedEntryTimestamp": text_of(entry, "/verification/signedEntryTimestamp")?,
        },
        "canonicalizedBody": text_of(entry, "/body")?,
    });

    if proof.is_some() {
        tlog["inclusionProof"] = json!({
            "logIndex": text_of(entry, "/verification/inclusionProof/logIndex")?,
            "rootHash": hex_to_base64(&text_of(entry, "/verification/inclusionProof/rootHash")?)?,
            "treeSize": text_of(entry, "/verification/inclusionProof/treeSize")?,
            "hashes": hashes?,
            "checkpoint": {
                "envelope": text_of(entry, "/verification/inclusionProof/checkpoint")?,
            },
        });
    }

    Ok(tlog)
}

pub fn bundle(leaf_der: &[u8], digest: &[u8], signature: &[u8], tlog: &Value) -> Value {
    json!({
        "mediaType": BUNDLE_MEDIA_TYPE,
        "verificationMaterial": {
            "certificate": { "rawBytes": STANDARD.encode(leaf_der) },
            "tlogEntries": [tlog],
        },
        "messageSignature": {
            "messageDigest": { "algorithm": "SHA2_256", "digest": STANDARD.encode(digest) },
            "signature": STANDARD.encode(signature),
        },
    })
}

pub fn sign_keyless(message: &[u8]) -> Result<Vec<u8>, String> {
    let token = github_token()?;
    let key = Ephemeral::generate()?;
    let chain = certificate_chain(&key, &token)?;
    let leaf_pem = chain.first().ok_or("Fulcio returned an empty chain")?;
    let digest = Sha256::digest(message).to_vec();
    let signature = key.sign(message)?;
    let reply = post(REKOR, &hashed_rekord(&digest, &signature, leaf_pem))?;
    let entry = reply
        .as_object()
        .and_then(|entries| entries.values().next())
        .ok_or("Rekor returned no entry")?;
    let document = bundle(
        &pem_der(leaf_pem)?,
        &digest,
        &signature,
        &tlog_entry(entry)?,
    );

    serde_json::to_vec(&document).map_err(|error| error.to_string())
}

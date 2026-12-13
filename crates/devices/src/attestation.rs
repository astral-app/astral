use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::http;
use astral_core::plugins::sigstore;
use astral_core::support::crypto::hex;

pub const REPOSITORY: &str = "astral-app/astral";
pub const WORKFLOW: &str = "release.yml";
const API: &str = "https://api.github.com";
const TIMEOUT: Duration = Duration::from_secs(30);
const NOT_FOUND: u16 = 404;
const OK: u16 = 200;

#[derive(Debug, PartialEq, Eq)]
pub enum Attestation {
    Verified,
    Missing,
    Unchecked(String),
}

pub fn check(path: &Path) -> Result<Attestation, String> {
    let digest = file_digest(path)?;
    let bundles = match fetch_bundles(&digest) {
        Ok(bundles) => bundles,
        Err(reason) => return Ok(Attestation::Unchecked(reason)),
    };

    if bundles.is_empty() {
        return Ok(Attestation::Missing);
    }

    if bundles
        .iter()
        .any(|bundle| sigstore::verify_attestation(REPOSITORY, WORKFLOW, &digest, bundle))
    {
        return Ok(Attestation::Verified);
    }

    Err(format!(
        "{} has an attestation that was not made by {REPOSITORY}'s {WORKFLOW}",
        path.display()
    ))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.is_empty() {
        return Err("usage: astral verify <file>...".into());
    }

    let mut failures = Vec::new();

    for argument in arguments {
        let path = Path::new(argument);
        match check(path)? {
            Attestation::Verified => {
                println!("{}: built by {REPOSITORY}'s {WORKFLOW}", path.display());
            }
            Attestation::Missing => failures.push(format!(
                "{} is not a published astral release build",
                path.display()
            )),
            Attestation::Unchecked(reason) => failures.push(reason),
        }
    }

    if failures.is_empty() {
        return Ok(());
    }

    Err(failures.join("\n"))
}

pub fn file_digest(path: &Path) -> Result<Vec<u8>, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Failed to open {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];

    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
        if read == 0 {
            return Ok(hasher.finalize().to_vec());
        }
        hasher.update(&buffer[..read]);
    }
}

fn fetch_bundles(digest: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let url = format!(
        "{API}/repos/{REPOSITORY}/attestations/sha256:{}",
        hex(digest)
    );
    let agent = http::agent(TIMEOUT);
    let mut request = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json");
    if let Some(token) = github_token() {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let response = request
        .call()
        .map_err(|error| format!("Failed to fetch attestations {url}: {error}"))?;

    match http::status(&response) {
        NOT_FOUND => return Ok(Vec::new()),
        OK => {}
        status => return Err(format!("Failed to fetch attestations {url}: HTTP {status}")),
    }

    let listing: Value = serde_json::from_str(&http::text(response)?)
        .map_err(|error| format!("Failed to read attestations {url}: {error}"))?;
    let Some(attestations) = listing.get("attestations").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    attestations
        .iter()
        .map(|attestation| bundle_of(&agent, attestation))
        .collect()
}

fn bundle_of(agent: &ureq::Agent, attestation: &Value) -> Result<Vec<u8>, String> {
    if let Some(bundle) = attestation.get("bundle").filter(|bundle| !bundle.is_null()) {
        return Ok(bundle.to_string().into_bytes());
    }

    let url = attestation
        .get("bundle_url")
        .and_then(Value::as_str)
        .ok_or("an attestation has neither a bundle nor a bundle_url")?;
    let response = agent
        .get(url)
        .call()
        .map_err(|error| format!("Failed to download attestation bundle: {error}"))?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Failed to download attestation bundle: {error}"))?;

    if bytes.first() == Some(&b'{') {
        return Ok(bytes);
    }

    unsnappy(&bytes).ok_or_else(|| "Failed to unpack attestation bundle: bad snappy data".into())
}

fn github_token() -> Option<String> {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|token| !token.is_empty()))
}

pub fn unsnappy(input: &[u8]) -> Option<Vec<u8>> {
    let (length, mut index) = varint(input)?;
    let mut output = Vec::with_capacity(length);

    while index < input.len() {
        let tag = input[index];
        index += 1;
        let (copy_length, offset) = match tag & 3 {
            0 => {
                let (literal, next) = literal_length(input, index, usize::from(tag >> 2))?;
                output.extend_from_slice(input.get(next..next.checked_add(literal)?)?);
                index = next + literal;
                continue;
            }
            1 => {
                let low = usize::from(*input.get(index)?);
                index += 1;
                (
                    usize::from((tag >> 2) & 7) + 4,
                    (usize::from(tag >> 5) << 8) | low,
                )
            }
            2 => {
                let offset = little_endian(input.get(index..index + 2)?);
                index += 2;
                (usize::from(tag >> 2) + 1, offset)
            }
            _ => {
                let offset = little_endian(input.get(index..index + 4)?);
                index += 4;
                (usize::from(tag >> 2) + 1, offset)
            }
        };

        if offset == 0 || offset > output.len() {
            return None;
        }
        for _ in 0..copy_length {
            output.push(output[output.len() - offset]);
        }
    }

    (output.len() == length).then_some(output)
}

fn varint(input: &[u8]) -> Option<(usize, usize)> {
    let mut value = 0usize;

    for (index, &byte) in input.iter().enumerate().take(5) {
        value |= usize::from(byte & 0x7f) << (7 * index);
        if byte < 0x80 {
            return Some((value, index + 1));
        }
    }

    None
}

fn literal_length(input: &[u8], index: usize, short: usize) -> Option<(usize, usize)> {
    if short < 60 {
        return Some((short + 1, index));
    }

    let width = short - 59;
    Some((
        little_endian(input.get(index..index + width)?) + 1,
        index + width,
    ))
}

fn little_endian(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rev()
        .fold(0, |value, &byte| (value << 8) | usize::from(byte))
}

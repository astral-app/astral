use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;

use crate::flags::Flags;
use crate::signing::{
    SignMessage, name_of, write_pack_signature_with, write_plugin_signature_with,
};

const PRIVATE_FILE: &str = "repo-signing.pem";
const PUBLIC_FILE: &str = "repo-signing.pub";
const CATALOG: &str = "index.toml";
const PACK_FOLDERS: [&str; 3] = ["icon-packs", "emoji-packs", "font-packs"];
const SIGSTORE_KEY_PREFIX: &str = "sigstore:github:";

fn random_seed() -> Result<[u8; 32], String> {
    let mut seed = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut seed))
        .map_err(|error| format!("could not read random bytes: {error}"))?;

    Ok(seed)
}

fn keygen(directory: &Path) -> Result<(), String> {
    let private = directory.join(PRIVATE_FILE);

    if private.exists() {
        return Err(format!("{} already exists", private.display()));
    }

    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let key = SigningKey::from_bytes(&random_seed()?);
    let pem = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|error| error.to_string())?;
    std::fs::write(&private, pem.as_bytes()).map_err(|error| error.to_string())?;
    let public = STANDARD.encode(key.verifying_key().to_bytes());
    std::fs::write(directory.join(PUBLIC_FILE), format!("{public}\n"))
        .map_err(|error| error.to_string())?;
    println!(
        "wrote {} (keep it secret) and {PUBLIC_FILE}",
        private.display()
    );

    Ok(())
}

fn folders(directory: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("manifest.toml").is_file())
        .collect();
    found.sort();

    found
}

fn key_signer(key_path: &str) -> Result<impl Fn(&[u8]) -> Result<String, String>, String> {
    let text = std::fs::read_to_string(key_path)
        .map_err(|error| format!("signing key not found: {error}"))?;
    let key = <SigningKey as ed25519_dalek::pkcs8::DecodePrivateKey>::from_pkcs8_pem(&text)
        .map_err(|error| format!("signing key is not an Ed25519 PKCS#8 PEM: {error}"))?;

    Ok(move |message: &[u8]| {
        Ok(STANDARD.encode(ed25519_dalek::Signer::sign(&key, message).to_bytes()))
    })
}

fn sigstore_signature(message: &[u8]) -> Result<String, String> {
    let work = std::env::temp_dir().join(format!("astral-sigstore-{}", std::process::id()));
    std::fs::create_dir_all(&work).map_err(|error| error.to_string())?;
    let (input, bundle) = (work.join("message"), work.join("bundle.json"));
    std::fs::write(&input, message).map_err(|error| error.to_string())?;
    let status = std::process::Command::new("cosign")
        .args([
            "sign-blob",
            "--yes",
            "--new-bundle-format",
            "--use-signing-config=false",
            "--bundle",
        ])
        .arg(&bundle)
        .arg(&input)
        .status()
        .map_err(|error| format!("could not run cosign: {error}"))?;
    let signed = std::fs::read(&bundle);
    let _ = std::fs::remove_dir_all(&work);

    if !status.success() {
        return Err(format!("cosign sign-blob failed ({status})"));
    }

    signed
        .map(|bundle| STANDARD.encode(bundle))
        .map_err(|error| format!("cosign wrote no bundle: {error}"))
}

fn sign(root: &Path, sign: SignMessage) -> Result<(), String> {
    for folder in folders(&root.join("plugins")) {
        write_plugin_signature_with(&folder, sign)
            .map_err(|error| format!("{}: {error}", name_of(&folder)))?;
    }

    for kind in PACK_FOLDERS {
        for folder in folders(&root.join(kind)) {
            write_pack_signature_with(&folder, sign)
                .map_err(|error| format!("{}: {error}", name_of(&folder)))?;
        }
    }

    let catalog = root.join(CATALOG);
    let index =
        std::fs::read(&catalog).map_err(|error| format!("{}: {error}", catalog.display()))?;

    std::fs::write(root.join(format!("{CATALOG}.sig")), sign(&index)?)
        .map_err(|error| error.to_string())
}

fn sigstore_key(repository: &str) -> String {
    format!("{SIGSTORE_KEY_PREFIX}{repository}")
}

fn encoded(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn link(url: &str, key: &str, name: &str) -> Result<(), String> {
    let mut link = format!(
        "astral://repo/add?url={}&key={}",
        encoded(url),
        encoded(key)
    );

    if !name.is_empty() {
        link.push_str(&format!("&name={}", encoded(name)));
    }

    println!("{link}");

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("repo")
        .string("key", PRIVATE_FILE)
        .string("public", PUBLIC_FILE)
        .string("url", "")
        .string("name", "")
        .string("github", "")
        .boolean("keyless")
        .parse(arguments)?;
    let directory = |index: usize| PathBuf::from(flags.rest.get(index).map_or(".", String::as_str));

    match flags.rest.first().map(String::as_str) {
        Some("keygen") => keygen(&directory(1)),
        Some("sign") if flags.flag("keyless") => sign(&directory(1), &sigstore_signature),
        Some("sign") => sign(&directory(1), &key_signer(&flags.get("key"))?),
        Some("link") if !flags.get("url").is_empty() => {
            let key = match flags.get("github") {
                repository if !repository.is_empty() => sigstore_key(&repository),
                _ => std::fs::read_to_string(flags.get("public"))
                    .map_err(|error| format!("public key not found: {error}"))?
                    .trim()
                    .to_owned(),
            };
            link(&flags.get("url"), &key, &flags.get("name"))
        }
        _ => Err("usage: repo keygen [<dir>] | repo sign [--key <pem> | --keyless] [<dir>] | repo link --url <index.toml URL> [--public <pub> | --github <owner/repo>] [--name <name>]".into()),
    }
}

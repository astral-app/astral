use std::collections::BTreeMap;
use std::path::Path;

use astral_core::support::base64::encode_base64;
use astral_core::support::crypto::{hex, sha256};
use ed25519_dalek::{Signer, SigningKey};

const SIGNATURE: &str = "signature";
const UNSIGNED_FOLDER: &str = "tests";

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

pub fn public_key() -> String {
    encode_base64(&key().verifying_key().to_bytes())
}

pub fn sign(message: &[u8]) -> String {
    encode_base64(&key().sign(message).to_bytes())
}

pub fn sign_listed(folder: &Path, digests: &BTreeMap<String, String>) {
    let listed: String = digests
        .iter()
        .map(|(relative, digest)| format!("{relative} {digest}\n"))
        .collect();
    let signature = sign(format!("astral-plugin-v2\n{listed}").as_bytes());
    let table: String = digests
        .iter()
        .map(|(relative, digest)| format!("\"{relative}\" = \"{digest}\"\n"))
        .collect();

    std::fs::write(
        folder.join(SIGNATURE),
        format!("signature = \"{signature}\"\n\n[files]\n{table}"),
    )
    .expect("signature");
}

fn collect(root: &Path, folder: &Path, digests: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        let relative = path.strip_prefix(root).expect("relative").to_string_lossy();

        if relative == SIGNATURE || relative == UNSIGNED_FOLDER {
            continue;
        }

        if path.is_dir() {
            collect(root, &path, digests);
        } else {
            let contents = std::fs::read(&path).expect("file");
            digests.insert(relative.into_owned(), hex(&sha256(&contents)));
        }
    }
}

/// Signs a copy of an addon with the tests' own key, as the Catalog workflow does with the release key after a merge.
pub fn sign_addon(folder: &Path) {
    let mut digests = BTreeMap::new();
    collect(folder, folder, &mut digests);
    sign_listed(folder, &digests);
}

/// Signs a pack whose images are not in the folder, keeping the digests its signature lists for them.
pub fn sign_partial_pack(folder: &Path) {
    let signature: toml::Table = std::fs::read_to_string(folder.join(SIGNATURE))
        .expect("signature")
        .parse()
        .expect("a signature table");
    let mut digests: BTreeMap<String, String> = signature["files"]
        .as_table()
        .expect("listed files")
        .iter()
        .map(|(relative, digest)| {
            (
                relative.clone(),
                digest.as_str().expect("digest").to_owned(),
            )
        })
        .collect();
    collect(folder, folder, &mut digests);
    sign_listed(folder, &digests);
}

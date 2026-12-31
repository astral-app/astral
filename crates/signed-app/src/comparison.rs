use std::collections::BTreeSet;
use std::io::{Read, Seek};

use astral_ipa_recipe::{Code, Entry, Recipe, signed_message};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Serialize;

use crate::archive::Archive;
use crate::program_header;

const KEY: &str = include_str!("../../../keys/plugin-signing.pub");
const PAYLOAD: &str = "Payload/";
const RESOURCES: &str = "_CodeSignature/CodeResources";
const PROFILE: &str = "embedded.mobileprovision";
const INFO: &str = "Info.plist";
const SIDESTORE_CERTIFICATE: &str = "ALTCertificate.p12";
const BUNDLES: [&str; 2] = [".appex/", ".app/"];

/// A file that differs from the released one, and how.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub file: String,
    pub how: Vec<String>,
}

/// How a signed app differs from the release it says it is, apart from being signed again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Comparison {
    pub changed: Vec<Change>,
    pub added: Vec<String>,
    pub missing: Vec<String>,
}

fn is_in_extension(file: &str) -> bool {
    file.starts_with("PlugIns/")
}

impl Comparison {
    /// Signers may leave extensions out, which the other checks already say.
    pub fn is_only_signed_again(&self) -> bool {
        self.changed.is_empty()
            && self.added.is_empty()
            && self.missing.iter().all(|file| is_in_extension(file))
    }
}

/// A comparison that goes on wherever the parts of the file ran out.
pub struct Comparing {
    recipes: Vec<Recipe>,
    seen: BTreeSet<String>,
    next: usize,
    position: u64,
    found: Comparison,
}

/// The public key astral signs its releases with.
pub fn release_key() -> &'static str {
    KEY.lines().next().unwrap_or_default().trim()
}

fn array<const SIZE: usize>(text: &str) -> Option<[u8; SIZE]> {
    STANDARD.decode(text.trim()).ok()?.try_into().ok()
}

/// Reads a recipe that `key` signed for the IPA called `file_name`.
pub fn signed_recipe(key: &str, file_name: &str, recipe: &[u8], signature: &str) -> Option<Recipe> {
    let key = VerifyingKey::from_bytes(&array(key)?).ok()?;
    let signature = Signature::from_bytes(&array(signature)?);
    key.verify_strict(&signed_message(file_name, recipe), &signature)
        .ok()?;

    Recipe::decode(recipe)
}

fn is_bundle_root(folder: &str) -> bool {
    folder.is_empty() || BUNDLES.iter().any(|kind| folder.ends_with(kind))
}

fn signer_adds(file: &str) -> bool {
    let in_root = |name: &str| file.strip_suffix(name).is_some_and(is_bundle_root);

    file == RESOURCES
        || file.ends_with(&format!("/{RESOURCES}"))
        || in_root(PROFILE)
        || file == SIDESTORE_CERTIFICATE
}

fn signer_changes(file: &str) -> bool {
    signer_adds(file) || file.strip_suffix(INFO).is_some_and(is_bundle_root)
}

fn program_changes(entry: &Entry, code: &Code, data: Vec<u8>) -> Vec<String> {
    let space = usize::try_from(code.header_space).unwrap_or(usize::MAX);
    let mut released = code.header.clone();
    let mut how = Vec::new();

    if let Some(signed) = data.get(..space) {
        released.resize(space.max(released.len()), 0);
        how = program_header::changes(&released, signed);
    }

    if entry.finished(data).is_none() {
        how.insert(0, "its code changed".into());
    }

    how
}

fn changes(entry: &Entry, data: Vec<u8>) -> Vec<String> {
    match &entry.code {
        Some(code) => program_changes(entry, code, data),
        None if entry.matches(&data) => Vec::new(),
        None => vec!["its contents changed".into()],
    }
}

fn files(recipe: &Recipe) -> BTreeSet<&str> {
    recipe
        .entries
        .iter()
        .filter(|entry| !entry.is_directory())
        .filter_map(|entry| recipe.relative(entry))
        .collect()
}

impl Comparing {
    /// Compares with the one of `recipes` whose files fit best, because a release has a full and a slim app.
    pub fn with(recipes: Vec<Recipe>) -> Self {
        Self {
            recipes,
            seen: BTreeSet::new(),
            next: 0,
            position: 0,
            found: Comparison::default(),
        }
    }

    /// Where in the file the next read starts.
    pub fn position(&self) -> u64 {
        self.position
    }

    fn keep_best_recipe(&mut self, order: &[(u64, usize, String)], folder: &str) {
        let present: BTreeSet<&str> = order
            .iter()
            .filter_map(|(_, _, name)| name.strip_prefix(folder))
            .filter(|name| !name.ends_with('/') && !name.is_empty())
            .collect();
        let best = (0..self.recipes.len()).min_by_key(|index| {
            files(&self.recipes[*index])
                .symmetric_difference(&present)
                .count()
        });

        if let Some(best) = best {
            self.recipes = vec![self.recipes.swap_remove(best)];
        }
    }

    fn check(&mut self, file: &str, data: Vec<u8>) {
        if !self.seen.insert(file.to_owned()) {
            self.found.added.push(format!("{file}, a second time"));
            return;
        }

        let released = self.recipes.first().and_then(|recipe| {
            recipe
                .entries
                .iter()
                .find(|entry| recipe.relative(entry) == Some(file))
        });

        let Some(entry) = released else {
            if !signer_adds(file) {
                self.found.added.push(file.to_owned());
            }

            return;
        };

        let how = changes(entry, data);

        if !how.is_empty() && !signer_changes(file) {
            self.found.changed.push(Change {
                file: file.to_owned(),
                how,
            });
        }
    }

    /// Goes through the rest of the file, or as far as it can be read.
    pub fn go_on(&mut self, file: impl Read + Seek) -> Result<Comparison, String> {
        let mut archive = Archive::open(file)?;
        let folder = archive.app_folder()?;
        let order = archive.in_file_order();

        if self.next == 0 {
            self.keep_best_recipe(&order, &folder);
        }

        while let Some((offset, index, name)) = order.get(self.next) {
            self.position = *offset;

            if name.starts_with(PAYLOAD) && !name.ends_with('/') {
                match name.strip_prefix(&folder) {
                    Some(inside) => self.check(inside, archive.read_entry(*index)?),
                    None => self.found.added.push(name.clone()),
                }
            }

            self.next += 1;
        }

        let missing = self.recipes.iter().flat_map(files);
        self.found.missing = missing
            .filter(|file| !self.seen.contains(*file) && !signer_adds(file))
            .map(str::to_owned)
            .collect();

        Ok(self.found.clone())
    }
}

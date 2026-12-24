use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::support::files::is_contained_relative;

pub const EXTENSION: &str = "-recipe";
pub const SIGNATURE_EXTENSION: &str = ".sig";
pub const SIGNATURE_LIMIT: usize = 1 << 10;
pub const PAGE_SIZE: usize = 4096;
pub const DIGEST_SIZE: usize = 32;
pub const SIZE_LIMIT: usize = 16 << 20;
const SCHEMA: u32 = 1;
const SIGNED_HEADER: &str = "astral-ipa-recipe-v1";
const COMPRESSION_LEVEL: i32 = 19;
const FAST_DEFLATE: i64 = 1;
const MERGED_GAP: u64 = 64 << 10;
const CHANGED_LIMIT: u64 = 2 << 20;

const ASTRAL_PATHS: [&str; 4] = [
    "astral.bundle/",
    "Frameworks/astral",
    "Frameworks/Astral",
    "PlugIns/OpenInAstral.appex/",
];

pub type Digest = [u8; DIGEST_SIZE];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Code {
    pub header: Vec<u8>,
    pub header_space: u64,
    pub limit: u64,
    pub before_hashes: Vec<u8>,
    pub after_hashes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub mode: u32,
    pub size: u64,
    pub digest: Digest,
    pub offset: u64,
    pub compressed: u64,
    pub deflated: bool,
    pub code: Option<Code>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recipe {
    pub discord_build: String,
    pub ipa_size: u64,
    pub app: String,
    pub entries: Vec<Entry>,
}

/// What the signature of a recipe covers: the name of the IPA it describes, and its bytes.
pub fn signed_message(file_name: &str, recipe: &[u8]) -> Vec<u8> {
    let mut message = format!("{SIGNED_HEADER}\n{file_name}\n").into_bytes();
    message.extend_from_slice(recipe);
    message
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Download,
    Unsigned,
    Changed,
    Space,
    Stopped,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub fetched: BTreeSet<usize>,
    pub spans: Vec<Range<u64>>,
    pub lacks_discord_files: bool,
}

pub struct Part {
    pub start: u64,
    pub bytes: Vec<u8>,
}

pub fn digest(data: &[u8]) -> Digest {
    let mut bytes = [0; DIGEST_SIZE];
    bytes.copy_from_slice(ring::digest::digest(&ring::digest::SHA256, data).as_ref());
    bytes
}

impl Code {
    pub fn restore(&self, mut data: Vec<u8>) -> Option<Vec<u8>> {
        let limit = usize::try_from(self.limit).ok()?;
        let space = usize::try_from(self.header_space).ok()?;

        if data.len() < limit || space > limit || self.header.len() > space {
            return None;
        }

        data.truncate(limit);
        data[..self.header.len()].copy_from_slice(&self.header);
        data[self.header.len()..space].fill(0);
        let hashes: Vec<Digest> = data.chunks(PAGE_SIZE).map(digest).collect();
        data.reserve_exact(
            self.before_hashes.len() + hashes.len() * DIGEST_SIZE + self.after_hashes.len(),
        );
        data.extend_from_slice(&self.before_hashes);
        data.extend_from_slice(hashes.as_flattened());
        data.extend_from_slice(&self.after_hashes);

        Some(data)
    }
}

impl Entry {
    fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }

    fn matches(&self, data: &[u8]) -> bool {
        data.len() as u64 == self.size && digest(data) == self.digest
    }

    fn span(&self) -> Range<u64> {
        self.offset..self.offset + self.compressed
    }

    fn unpack(&self, raw: &[u8]) -> Option<Vec<u8>> {
        let mut data = Vec::with_capacity(usize::try_from(self.size).ok()?);

        if self.deflated {
            flate2::read::DeflateDecoder::new(raw)
                .take(self.size + 1)
                .read_to_end(&mut data)
                .ok()?;
        } else {
            data.extend_from_slice(raw);
        }

        self.matches(&data).then_some(data)
    }
}

impl Plan {
    pub fn download(&self) -> u64 {
        self.spans.iter().map(|span| span.end - span.start).sum()
    }
}

fn is_astral_file(relative: &str) -> bool {
    ASTRAL_PATHS.iter().any(|path| relative.starts_with(path))
}

fn merged(mut spans: Vec<Range<u64>>) -> Vec<Range<u64>> {
    spans.sort_by_key(|span| span.start);
    let mut joined: Vec<Range<u64>> = Vec::new();

    for span in spans {
        match joined.last_mut() {
            Some(last) if span.start <= last.end + MERGED_GAP => last.end = last.end.max(span.end),
            _ => joined.push(span),
        }
    }

    joined
}

impl Recipe {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let bytes = postcard::to_stdvec(&(SCHEMA, self)).map_err(|error| error.to_string())?;

        zstd::bulk::compress(&bytes, COMPRESSION_LEVEL).map_err(|error| error.to_string())
    }

    /// Reads a recipe only when astral's key signed it for this very file, so neither a changed recipe nor
    /// one of another release is followed.
    pub fn decode_signed(
        public_key: &str,
        file_name: &str,
        bytes: &[u8],
        signature: &[u8],
    ) -> Option<Recipe> {
        crate::plugins::signatures::verify(
            public_key.as_bytes(),
            &signed_message(file_name, bytes),
            signature,
        )
        .then(|| Recipe::decode(bytes))
        .flatten()
    }

    pub fn decode(bytes: &[u8]) -> Option<Recipe> {
        let bytes = zstd::bulk::decompress(bytes, SIZE_LIMIT).ok()?;
        let (schema, rest) = postcard::take_from_bytes::<u32>(&bytes).ok()?;

        if schema != SCHEMA {
            return None;
        }

        let recipe: Recipe = postcard::from_bytes(rest).ok()?;

        recipe
            .entries
            .iter()
            .all(|entry| is_contained_relative(entry.name.trim_end_matches('/').as_bytes()))
            .then_some(recipe)
    }

    fn relative<'a>(&self, entry: &'a Entry) -> Option<&'a str> {
        entry.name.strip_prefix(&self.app)
    }

    fn installed(&self, bundle: &Path, entry: &Entry) -> Option<Vec<u8>> {
        let data = std::fs::read(bundle.join(self.relative(entry)?)).ok()?;

        let restored = match &entry.code {
            Some(code) => code.restore(data)?,
            None => data,
        };

        entry.matches(&restored).then_some(restored)
    }

    pub fn plan(&self, bundle: &Path) -> Result<Plan, Failure> {
        let mut plan = Plan::default();
        let mut changed = 0;

        for (index, entry) in self.entries.iter().enumerate() {
            if entry.is_directory() || self.installed(bundle, entry).is_some() {
                continue;
            }

            plan.fetched.insert(index);
            let relative = self.relative(entry).unwrap_or_default();

            if is_astral_file(relative) {
                continue;
            }

            if bundle.join(relative).is_file() {
                changed += entry.compressed;
            } else {
                plan.lacks_discord_files = true;
            }
        }

        if changed > CHANGED_LIMIT {
            return Err(Failure::Changed);
        }

        plan.spans = merged(
            plan.fetched
                .iter()
                .map(|index| self.entries[*index].span())
                .filter(|span| !span.is_empty())
                .collect(),
        );

        if plan.download() > self.ipa_size / 2 {
            return Err(Failure::Changed);
        }

        Ok(plan)
    }

    fn fetched(&self, parts: &[Part], entry: &Entry) -> Option<Vec<u8>> {
        if entry.compressed == 0 {
            return entry.unpack(&[]);
        }

        let span = entry.span();

        parts.iter().find_map(|part| {
            let from = usize::try_from(span.start.checked_sub(part.start)?).ok()?;
            let to = usize::try_from(span.end - part.start).ok()?;

            entry.unpack(part.bytes.get(from..to)?)
        })
    }

    pub fn assemble(
        &self,
        bundle: &Path,
        plan: &Plan,
        parts: &[Part],
        output: &Path,
        stopped: impl Fn() -> bool,
    ) -> Result<(), Failure> {
        let file = File::create(output).map_err(|_| Failure::Space)?;
        let mut writer = ZipWriter::new(file);

        for (index, entry) in self.entries.iter().enumerate() {
            if stopped() {
                return Err(Failure::Stopped);
            }

            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(FAST_DEFLATE))
                .unix_permissions(entry.mode);

            if entry.is_directory() {
                writer
                    .add_directory(entry.name.as_str(), options)
                    .map_err(|_| Failure::Space)?;
                continue;
            }

            let data = if plan.fetched.contains(&index) {
                self.fetched(parts, entry).ok_or(Failure::Download)?
            } else {
                self.installed(bundle, entry).ok_or(Failure::Changed)?
            };

            writer
                .start_file(entry.name.as_str(), options)
                .map_err(|_| Failure::Space)?;
            writer.write_all(&data).map_err(|_| Failure::Space)?;
        }

        writer.finish().map_err(|_| Failure::Space)?;

        Ok(())
    }
}

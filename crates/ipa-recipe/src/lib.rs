//! What a released `.ipa` is made of, file by file. Phones build updates from it, and the website compares signed
//! apps with it, so it depends on neither.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

pub const EXTENSION: &str = "-recipe";
pub const SIGNATURE_EXTENSION: &str = ".sig";
pub const PAGE_SIZE: usize = 4096;
pub const DIGEST_SIZE: usize = 32;
pub const SIZE_LIMIT: usize = 16 << 20;
const SCHEMA: u32 = 1;
const SIGNED_HEADER: &str = "astral-ipa-recipe-v1";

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

pub fn digest(data: &[u8]) -> Digest {
    Sha256::digest(data).into()
}

/// What a signature covers: what kind of file it is for, the name of the IPA it describes, and its bytes.
pub fn signed_as(header: &str, file_name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut message = format!("{header}\n{file_name}\n").into_bytes();
    message.extend_from_slice(bytes);
    message
}

/// What the signature of a recipe covers: the name of the IPA it describes, and its bytes.
pub fn signed_message(file_name: &str, recipe: &[u8]) -> Vec<u8> {
    signed_as(SIGNED_HEADER, file_name, recipe)
}

fn is_contained(name: &str) -> bool {
    !name.contains(['\\', '\0'])
        && name
            .trim_end_matches('/')
            .split('/')
            .all(|part| !matches!(part, "" | "." | ".."))
}

#[cfg(all(feature = "ruzstd", not(feature = "zstd")))]
use decompressed_in_rust as decompressed;

#[cfg(feature = "zstd")]
fn decompressed(bytes: &[u8]) -> Option<Vec<u8>> {
    zstd::bulk::decompress(bytes, SIZE_LIMIT).ok()
}

/// The decoder of builds that can't hold C code. The other one is faster and wins when both are there.
#[cfg(feature = "ruzstd")]
#[cfg_attr(feature = "zstd", allow(dead_code))]
fn decompressed_in_rust(bytes: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;

    let mut data = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(bytes)
        .ok()?
        .take(SIZE_LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;

    (data.len() <= SIZE_LIMIT).then_some(data)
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
    pub fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }

    pub fn matches(&self, data: &[u8]) -> bool {
        data.len() as u64 == self.size && digest(data) == self.digest
    }

    /// The part of the file a patch makes; the recipe holds the header and signature around it.
    pub fn payload(&self) -> Option<Range<usize>> {
        let (start, end) = match &self.code {
            Some(code) => (code.header_space, code.limit),
            None => (0, self.size),
        };

        (start <= end && end <= self.size).then_some(())?;

        Some(usize::try_from(start).ok()?..usize::try_from(end).ok()?)
    }

    pub fn finished(&self, data: Vec<u8>) -> Option<Vec<u8>> {
        let finished = match &self.code {
            Some(code) => code.restore(data)?,
            None => data,
        };

        self.matches(&finished).then_some(finished)
    }
}

impl Recipe {
    #[cfg(feature = "zstd")]
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        const COMPRESSION_LEVEL: i32 = 19;
        let bytes = postcard::to_stdvec(&(SCHEMA, self)).map_err(|error| error.to_string())?;

        zstd::bulk::compress(&bytes, COMPRESSION_LEVEL).map_err(|error| error.to_string())
    }

    #[cfg(any(feature = "zstd", feature = "ruzstd"))]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let bytes = decompressed(bytes)?;
        let (schema, rest) = postcard::take_from_bytes::<u32>(&bytes).ok()?;

        if schema != SCHEMA {
            return None;
        }

        let recipe: Self = postcard::from_bytes(rest).ok()?;

        recipe
            .entries
            .iter()
            .all(|entry| is_contained(&entry.name))
            .then_some(recipe)
    }

    /// The path of an entry inside the app's folder.
    pub fn relative<'a>(&self, entry: &'a Entry) -> Option<&'a str> {
        entry.name.strip_prefix(&self.app)
    }
}

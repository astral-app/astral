use std::path::Path;

use serde::{Deserialize, Serialize};

use super::ipa_recipe::{Digest, Entry, digest, signed_as};
use crate::support::mapped_file::MappedFile;

pub const EXTENSION: &str = "-patches";
const SCHEMA: u32 = 1;
const SIGNED_HEADER: &str = "astral-ipa-patches-v1";
const COMPRESSION_LEVEL: i32 = 19;
const SIZE_LIMIT: usize = 4 << 20;

/// How to make one file of a release from the same file of an earlier one. `start..end` is what of the
/// installed file a signer leaves alone, and `offset` and `length` find the difference in the data file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub name: String,
    pub start: u64,
    pub end: u64,
    pub base: Digest,
    pub offset: u64,
    pub length: u64,
    pub digest: Digest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patches {
    pub data_file: String,
    pub patches: Vec<Patch>,
}

/// What the signature of a patch list covers: the name of the IPA it leads to, and its bytes.
pub fn signed_message(file_name: &str, patches: &[u8]) -> Vec<u8> {
    signed_as(SIGNED_HEADER, file_name, patches)
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '?', '#', '%'])
}

impl Patch {
    fn base<'a>(&self, installed: &'a [u8]) -> Option<&'a [u8]> {
        installed.get(usize::try_from(self.start).ok()?..usize::try_from(self.end).ok()?)
    }

    fn fits(&self, installed: &[u8]) -> bool {
        self.base(installed)
            .is_some_and(|base| digest(base) == self.base)
    }

    /// Builds the release's file out of the installed one and the downloaded difference. It decompresses
    /// straight into the result, so the only large allocation is the new file itself.
    pub fn apply(&self, installed: &[u8], difference: &[u8], entry: &Entry) -> Option<Vec<u8>> {
        if digest(difference) != self.digest {
            return None;
        }

        let payload = entry.payload()?;
        let mut data = Vec::with_capacity(usize::try_from(entry.size).ok()?.max(payload.end));
        data.resize(payload.end, 0);
        let mut context = zstd::zstd_safe::DCtx::try_create()?;
        context.ref_prefix(self.base(installed)?).ok()?;
        let written = context
            .decompress(&mut data[payload.clone()], difference)
            .ok()?;

        (written == payload.len())
            .then(|| entry.finished(data))
            .flatten()
    }
}

impl Patches {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let bytes = postcard::to_stdvec(&(SCHEMA, self)).map_err(|error| error.to_string())?;

        zstd::bulk::compress(&bytes, COMPRESSION_LEVEL).map_err(|error| error.to_string())
    }

    pub fn decode(bytes: &[u8]) -> Option<Patches> {
        let bytes = zstd::bulk::decompress(bytes, SIZE_LIMIT).ok()?;
        let (schema, rest) = postcard::take_from_bytes::<u32>(&bytes).ok()?;

        if schema != SCHEMA {
            return None;
        }

        postcard::from_bytes::<Patches>(rest)
            .ok()
            .filter(|patches| is_file_name(&patches.data_file))
    }

    pub fn decode_signed(
        public_key: &str,
        file_name: &str,
        bytes: &[u8],
        signature: &[u8],
    ) -> Option<Patches> {
        crate::plugins::signatures::verify(
            public_key.as_bytes(),
            &signed_message(file_name, bytes),
            signature,
        )
        .then(|| Patches::decode(bytes))
        .flatten()
    }

    pub fn for_installed(&self, name: &str, path: &Path) -> Option<&Patch> {
        let mut candidates = self
            .patches
            .iter()
            .filter(|patch| patch.name == name)
            .peekable();
        candidates.peek()?;
        let installed = MappedFile::open(path)?;

        candidates.find(|patch| patch.fits(installed.bytes()))
    }
}

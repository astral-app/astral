use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use super::ipa_recipe::{DIGEST_SIZE, Digest, Failure, Part, Plan, Recipe, digest};
use crate::support::crypto::hex;
use crate::support::mapped_file::MappedFile;

pub const PIECE: u64 = 2 << 20;
const FOLDER: &str = "astral-update-pieces";
const DIGESTS: &str = "digests";
const NAME_BYTES: usize = 16;

/// Which file of a release a span lies in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Release,
    Patches,
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Patches => "patches",
        }
    }
}

/// The downloaded pieces of one update, kept on disk so that a later try goes on where this one ended.
pub struct Pieces {
    folder: PathBuf,
}

struct SavedSpan {
    data: File,
    digests: File,
    path: PathBuf,
    length: u64,
}

pub fn root() -> PathBuf {
    crate::support::os::temporary_folder().join(FOLDER)
}

fn pieces_of(length: u64) -> impl Iterator<Item = Range<u64>> {
    (0..length)
        .step_by(PIECE as usize)
        .map(move |start| start..length.min(start + PIECE))
}

fn read_exactly(file: &mut File, length: u64) -> Option<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(length).ok()?];
    file.read_exact(&mut bytes).ok()?;

    Some(bytes)
}

fn intact_length(data: &mut File, digests: &mut File, length: u64) -> u64 {
    let mut intact = 0;

    for piece in pieces_of(length) {
        let mut expected: Digest = [0; DIGEST_SIZE];

        let matches = digests.read_exact(&mut expected).is_ok()
            && read_exactly(data, piece.end - piece.start)
                .is_some_and(|bytes| digest(&bytes) == expected);

        if !matches {
            break;
        }

        intact = piece.end;
    }

    intact
}

fn cut(file: &mut File, length: u64) -> std::io::Result<()> {
    file.set_len(length)?;
    file.seek(SeekFrom::Start(length))?;

    Ok(())
}

fn open(path: &Path) -> std::io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

impl SavedSpan {
    fn open(path: PathBuf, length: u64) -> std::io::Result<Self> {
        let mut data = open(&path)?;
        let mut digests = open(&path.with_extension(DIGESTS))?;
        let intact = intact_length(&mut data, &mut digests, length);
        cut(&mut data, intact)?;
        cut(&mut digests, intact.div_ceil(PIECE) * DIGEST_SIZE as u64)?;

        Ok(Self {
            data,
            digests,
            path,
            length: intact,
        })
    }

    fn append(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.data.write_all(bytes)?;
        self.digests.write_all(&digest(bytes))?;
        self.length += bytes.len() as u64;

        Ok(())
    }
}

impl Pieces {
    /// The folder of exactly this update: a release published again, or other patches, starts afresh.
    pub fn of(recipe: &Recipe, plan: &Plan) -> Option<Self> {
        let described = postcard::to_stdvec(&(recipe, &plan.patched)).ok()?;

        Some(Self {
            folder: root().join(hex(&digest(&described)[..NAME_BYTES])),
        })
    }

    pub fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, origin: Origin, span: &Range<u64>) -> PathBuf {
        self.folder
            .join(format!("{}-{}-{}", origin.name(), span.start, span.end))
    }

    /// Makes room for this update by dropping what is left of any other.
    pub fn prepare(&self) -> Result<(), Failure> {
        let others = self
            .folder
            .parent()
            .and_then(|root| std::fs::read_dir(root).ok())
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| *path != self.folder);

        for other in others {
            let _ = std::fs::remove_dir_all(other);
        }

        std::fs::create_dir_all(&self.folder).map_err(|_| Failure::Space)
    }

    pub fn saved(&self, plan: &Plan) -> u64 {
        plan.wanted()
            .filter_map(|(origin, span)| {
                let size = std::fs::metadata(self.path(origin, &span)).ok()?.len();
                Some(size.min(span.end - span.start))
            })
            .sum()
    }

    pub fn forget(&self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }

    pub fn fill(
        &self,
        origin: Origin,
        span: &Range<u64>,
        fetch: &mut impl FnMut(Origin, &Range<u64>) -> Option<Vec<u8>>,
        saved: &mut impl FnMut(u64) -> bool,
    ) -> Result<Part, Failure> {
        let length = span.end - span.start;
        let mut file =
            SavedSpan::open(self.path(origin, span), length).map_err(|_| Failure::Space)?;

        if file.length > 0 && !saved(file.length) {
            return Err(Failure::Stopped);
        }

        while file.length < length {
            let start = span.start + file.length;
            let piece = start..span.end.min(start + PIECE);
            let expected = piece.end - piece.start;
            let bytes = fetch(origin, &piece)
                .filter(|bytes| bytes.len() as u64 == expected)
                .ok_or(Failure::Download)?;
            file.append(&bytes).map_err(|_| Failure::Space)?;

            if !saved(expected) {
                return Err(Failure::Stopped);
            }
        }

        Ok(Part {
            start: span.start,
            bytes: MappedFile::open(&file.path).ok_or(Failure::Space)?,
        })
    }
}

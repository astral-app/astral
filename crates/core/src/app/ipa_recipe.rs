use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::ops::Range;
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::ipa_patches::{Patch, Patches};
use super::ipa_pieces::Origin;
use crate::support::mapped_file::MappedFile;

pub(super) use astral_ipa_recipe::signed_as;

pub use astral_ipa_recipe::{
    Code, DIGEST_SIZE, Digest, EXTENSION, Entry, PAGE_SIZE, Recipe, SIGNATURE_EXTENSION,
    SIZE_LIMIT, digest, signed_message,
};

pub const SIGNATURE_LIMIT: usize = 1 << 10;
const PARTIAL_EXTENSION: &str = "partial";
const FAST_DEFLATE: i64 = 1;
const MERGED_GAP: u64 = 64 << 10;
const CHANGED_LIMIT: u64 = 2 << 20;

const ASTRAL_PATHS: [&str; 5] = [
    "astral.intentdefinition",
    "astral.bundle/",
    "Frameworks/astral",
    "Frameworks/Astral",
    "PlugIns/OpenInAstral.appex/",
];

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
    pub patched: BTreeMap<usize, Patch>,
    pub patch_spans: Vec<Range<u64>>,
    pub lacks_discord_files: bool,
}

pub struct Part {
    pub start: u64,
    pub bytes: MappedFile,
}

#[derive(Default)]
pub struct Downloaded {
    pub files: Vec<Part>,
    pub patches: Vec<Part>,
}

fn downloaded(parts: &[Part], start: u64, length: u64) -> Option<&[u8]> {
    parts.iter().find_map(|part| {
        let from = usize::try_from(start.checked_sub(part.start)?).ok()?;

        part.bytes
            .bytes()
            .get(from..from.checked_add(usize::try_from(length).ok()?)?)
    })
}

fn span(entry: &Entry) -> Range<u64> {
    entry.offset..entry.offset + entry.compressed
}

fn unpack(entry: &Entry, raw: &[u8]) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(usize::try_from(entry.size).ok()?);

    if entry.deflated {
        flate2::read::DeflateDecoder::new(raw)
            .take(entry.size + 1)
            .read_to_end(&mut data)
            .ok()?;
    } else {
        data.extend_from_slice(raw);
    }

    entry.matches(&data).then_some(data)
}

impl Plan {
    pub fn wanted(&self) -> impl Iterator<Item = (Origin, Range<u64>)> {
        let of = |origin| move |span: &Range<u64>| (origin, span.clone());

        self.spans
            .iter()
            .map(of(Origin::Release))
            .chain(self.patch_spans.iter().map(of(Origin::Patches)))
    }

    pub fn download(&self) -> u64 {
        self.wanted().map(|(_, span)| span.end - span.start).sum()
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

fn installed(recipe: &Recipe, bundle: &Path, entry: &Entry) -> Option<Vec<u8>> {
    entry.finished(std::fs::read(bundle.join(recipe.relative(entry)?)).ok()?)
}

fn spans(recipe: &Recipe, fetched: &BTreeSet<usize>) -> Vec<Range<u64>> {
    merged(
        fetched
            .iter()
            .map(|index| span(&recipe.entries[*index]))
            .filter(|span| !span.is_empty())
            .collect(),
    )
}

fn worthwhile(plan: Plan, limit: u64) -> Result<Plan, Failure> {
    if plan.download() > limit {
        return Err(Failure::Changed);
    }

    Ok(plan)
}

fn fetched(parts: &[Part], entry: &Entry) -> Option<Vec<u8>> {
    if entry.compressed == 0 {
        return unpack(entry, &[]);
    }

    unpack(entry, downloaded(parts, entry.offset, entry.compressed)?)
}

fn patched(
    recipe: &Recipe,
    bundle: &Path,
    parts: &[Part],
    patch: &Patch,
    entry: &Entry,
) -> Result<Vec<u8>, Failure> {
    let difference = downloaded(parts, patch.offset, patch.length).ok_or(Failure::Download)?;
    let relative = recipe.relative(entry).ok_or(Failure::Changed)?;
    let installed = MappedFile::open(&bundle.join(relative)).ok_or(Failure::Changed)?;

    patch
        .apply(installed.bytes(), difference, entry)
        .ok_or(Failure::Changed)
}

fn write_ipa(
    recipe: &Recipe,
    bundle: &Path,
    plan: &Plan,
    parts: &Downloaded,
    output: &Path,
    stopped: impl Fn() -> bool,
) -> Result<(), Failure> {
    let file = File::create(output).map_err(|_| Failure::Space)?;
    let mut writer = ZipWriter::new(file);

    for (index, entry) in recipe.entries.iter().enumerate() {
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

        let data = if let Some(patch) = plan.patched.get(&index) {
            patched(recipe, bundle, &parts.patches, patch, entry)?
        } else if plan.fetched.contains(&index) {
            fetched(&parts.files, entry).ok_or(Failure::Download)?
        } else {
            installed(recipe, bundle, entry).ok_or(Failure::Changed)?
        };

        writer
            .start_file(entry.name.as_str(), options)
            .map_err(|_| Failure::Space)?;
        writer.write_all(&data).map_err(|_| Failure::Space)?;
    }

    writer.finish().map_err(|_| Failure::Space)?;

    Ok(())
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

/// Builds a release out of the installed app.
pub trait Rebuild {
    /// What to download when the installed app holds another Discord build: a patch where the release has one
    /// for exactly the installed file, and the whole file otherwise.
    fn plan_from_other_build(&self, bundle: &Path, patches: &Patches) -> Result<Plan, Failure>;

    fn plan(&self, bundle: &Path) -> Result<Plan, Failure>;

    /// Builds the IPA next to `output` and gives it that name only once it is whole.
    fn assemble(
        &self,
        bundle: &Path,
        plan: &Plan,
        parts: &Downloaded,
        output: &Path,
        stopped: impl Fn() -> bool,
    ) -> Result<(), Failure>;
}

impl Rebuild for Recipe {
    fn plan_from_other_build(&self, bundle: &Path, patches: &Patches) -> Result<Plan, Failure> {
        let mut plan = Plan::default();

        for (index, entry) in self.entries.iter().enumerate() {
            if entry.is_directory() {
                continue;
            }

            let patch = self
                .relative(entry)
                .and_then(|relative| patches.for_installed(&entry.name, &bundle.join(relative)));

            if let Some(patch) = patch {
                plan.patched.insert(index, patch.clone());
            } else if installed(self, bundle, entry).is_none() {
                plan.fetched.insert(index);
            }
        }

        plan.spans = spans(self, &plan.fetched);
        plan.patch_spans = merged(
            plan.patched
                .values()
                .map(|patch| patch.offset..patch.offset.saturating_add(patch.length))
                .collect(),
        );

        worthwhile(plan, self.ipa_size / 4 * 3)
    }

    fn plan(&self, bundle: &Path) -> Result<Plan, Failure> {
        let mut plan = Plan::default();
        let mut changed = 0;

        for (index, entry) in self.entries.iter().enumerate() {
            if entry.is_directory() || installed(self, bundle, entry).is_some() {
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

        plan.spans = spans(self, &plan.fetched);

        worthwhile(plan, self.ipa_size / 2)
    }

    fn assemble(
        &self,
        bundle: &Path,
        plan: &Plan,
        parts: &Downloaded,
        output: &Path,
        stopped: impl Fn() -> bool,
    ) -> Result<(), Failure> {
        let partial = output.with_extension(PARTIAL_EXTENSION);
        let built = write_ipa(self, bundle, plan, parts, &partial, stopped)
            .and_then(|()| std::fs::rename(&partial, output).map_err(|_| Failure::Space));

        if built.is_err() {
            let _ = std::fs::remove_file(&partial);
        }

        built
    }
}

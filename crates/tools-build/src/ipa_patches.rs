use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use astral_core::app::ipa_patches::{EXTENSION, Patch, Patches};
use astral_core::app::ipa_recipe::{Digest, Entry, digest};
use zstd::zstd_safe::{CCtx, CParameter, compress_bound, get_error_name};

use crate::ipa_archive::Ipa;
use crate::{ipa_recipe, macho};

const USAGE: &str =
    "usage: astral ipa-patches --from <older.ipa> [--from <older.ipa>]... <astral.ipa>...";

const FROM: &str = "--from";
const DATA_EXTENSION: &str = ".patch-data";
const LEVEL: i32 = 12;
const SMALLEST_WINDOW: u32 = 20;
const LARGEST_WINDOW: u32 = 30;
const SMALLEST_FILE: u64 = 512 << 10;

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn signer_proof_range(data: &[u8]) -> Option<Range<usize>> {
    if macho::parse(data).is_err() {
        return Some(0..data.len());
    }

    let code = ipa_recipe::code(data)?;

    Some(usize::try_from(code.header_space).ok()?..usize::try_from(code.limit).ok()?)
}

pub fn difference(base: &[u8], target: &[u8]) -> Result<Vec<u8>, String> {
    let reach = (base.len() + target.len()).max(1);
    let window = (usize::BITS - reach.leading_zeros()).clamp(SMALLEST_WINDOW, LARGEST_WINDOW);
    let mut context = CCtx::create();

    for parameter in [
        CParameter::CompressionLevel(LEVEL),
        CParameter::WindowLog(window),
        CParameter::EnableLongDistanceMatching(true),
    ] {
        context
            .set_parameter(parameter)
            .map_err(|code| get_error_name(code).to_owned())?;
    }

    context
        .ref_prefix(base)
        .map_err(|code| get_error_name(code).to_owned())?;
    let mut compressed = Vec::with_capacity(compress_bound(target.len()));
    context
        .compress2(&mut compressed, target)
        .map_err(|code| get_error_name(code).to_owned())?;

    Ok(compressed)
}

struct Builder {
    data: Vec<u8>,
    known: BTreeMap<(Digest, Digest), (Range<u64>, Digest)>,
}

impl Builder {
    fn add(&mut self, base: &[u8], target: &[u8]) -> Result<(Range<u64>, Digest), String> {
        let key = (digest(base), digest(target));

        if let Some(known) = self.known.get(&key) {
            return Ok(known.clone());
        }

        let difference = difference(base, target)?;
        let start = self.data.len() as u64;
        self.data.extend_from_slice(&difference);
        let made = (start..self.data.len() as u64, digest(&difference));
        self.known.insert(key, made.clone());

        Ok(made)
    }

    fn patch(
        &mut self,
        older: &mut Ipa,
        newer: &mut Ipa,
        entry: &Entry,
    ) -> Result<Option<Patch>, String> {
        let installed = older.read(&entry.name)?;

        let (Some(range), Some(payload)) = (signer_proof_range(&installed), entry.payload()) else {
            return Ok(None);
        };

        let base = &installed[range.clone()];
        let released = newer.read(&entry.name)?;
        let target = released
            .get(payload)
            .ok_or_else(|| format!("{} is shorter than its recipe says", entry.name))?;

        if base == target {
            return Ok(None);
        }

        let (span, made) = self.add(base, target)?;
        let length = span.end - span.start;

        Ok((length < entry.compressed).then(|| Patch {
            name: entry.name.clone(),
            start: range.start as u64,
            end: range.end as u64,
            base: digest(base),
            offset: span.start,
            length,
            digest: made,
        }))
    }
}

fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(extension);

    PathBuf::from(name)
}

/// Writes a patch list for each new IPA and one data file they share, named after the first of them.
pub fn write(older: &[PathBuf], newer: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let first = newer.first().ok_or(USAGE)?;
    let data_path = with_extension(first, DATA_EXTENSION);
    let data_file = data_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the IPA's name is not text")?
        .to_owned();
    let mut lists: Vec<Vec<Patch>> = vec![Vec::new(); newer.len()];

    let mut builder = Builder {
        data: Vec::new(),
        known: BTreeMap::new(),
    };

    let recipes = newer
        .iter()
        .map(|path| ipa_recipe::describe(path))
        .collect::<Result<Vec<_>, _>>()?;

    for from in older {
        let mut from = Ipa::open(from)?;

        for ((path, recipe), list) in newer.iter().zip(&recipes).zip(&mut lists) {
            let mut release = Ipa::open(path)?;

            for entry in recipe
                .entries
                .iter()
                .filter(|entry| entry.compressed >= SMALLEST_FILE && from.has(&entry.name))
                .collect::<Vec<_>>()
            {
                list.extend(builder.patch(&mut from, &mut release, entry)?);
            }
        }
    }

    let mut written = Vec::new();

    for (path, patches) in newer.iter().zip(lists) {
        let list = Patches {
            data_file: data_file.clone(),
            patches,
        };

        let encoded = list.encode()?;

        if Patches::decode(&encoded).as_ref() != Some(&list) {
            return Err(format!(
                "the patch list of {} does not read back",
                path.display()
            ));
        }

        let output = with_extension(path, EXTENSION);
        std::fs::write(&output, encoded).map_err(failure)?;
        written.push(output);
    }

    std::fs::write(&data_path, builder.data).map_err(failure)?;
    written.push(data_path);

    Ok(written)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let (mut older, mut newer) = (Vec::new(), Vec::new());
    let mut rest = arguments.iter();

    while let Some(argument) = rest.next() {
        if argument == FROM {
            older.push(PathBuf::from(rest.next().ok_or(USAGE)?));
        } else {
            newer.push(PathBuf::from(argument));
        }
    }

    if older.is_empty() || newer.is_empty() {
        return Err(USAGE.into());
    }

    for path in write(&older, &newer)? {
        let size = std::fs::metadata(&path).map_err(failure)?.len();
        println!(
            "created {} ({:.1} MB)",
            path.display(),
            size as f64 / 1_000_000.0
        );
    }

    Ok(())
}

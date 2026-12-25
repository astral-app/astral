use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use libdeflater::{CompressionLvl, Compressor};
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const WORKERS: usize = 4;
const SMALLEST: u64 = 4 << 10;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const VERSION: u16 = 20;
const MADE_BY_UNIX: u16 = 3 << 8 | VERSION;
const UTF8_NAMES: u16 = 1 << 11;
const DEFLATED: u16 = 8;
const REGULAR_FILE: u32 = 0o100_000;
const DEFAULT_MODE: u32 = 0o644;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Recompressed {
    pub before: u64,
    pub after: u64,
    pub reused: usize,
}

struct Entry {
    name: String,
    mode: u32,
    crc: u32,
    size: u32,
    packed: Vec<u8>,
    reused: bool,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn sizes(entry: &Entry) -> Result<Vec<u8>, String> {
    let packed = u32::try_from(entry.packed.len()).map_err(failure)?;
    let name = u16::try_from(entry.name.len()).map_err(failure)?;

    let mut fields = Vec::new();
    fields.extend(UTF8_NAMES.to_le_bytes());
    fields.extend(DEFLATED.to_le_bytes());
    fields.extend(0_u16.to_le_bytes());
    fields.extend((1_u16 << 5 | 1).to_le_bytes());
    fields.extend(entry.crc.to_le_bytes());
    fields.extend(packed.to_le_bytes());
    fields.extend(entry.size.to_le_bytes());
    fields.extend(name.to_le_bytes());

    Ok(fields)
}

fn single_entry_archive(entry: &Entry) -> Result<Vec<u8>, String> {
    let sizes = sizes(entry)?;
    let mut archive = Vec::with_capacity(entry.packed.len() + 2 * entry.name.len() + 128);
    archive.extend(LOCAL_HEADER.to_le_bytes());
    archive.extend(VERSION.to_le_bytes());
    archive.extend(&sizes);
    archive.extend(0_u16.to_le_bytes());
    archive.extend(entry.name.as_bytes());
    archive.extend(&entry.packed);

    let directory = u32::try_from(archive.len()).map_err(failure)?;
    archive.extend(CENTRAL_HEADER.to_le_bytes());
    archive.extend(MADE_BY_UNIX.to_le_bytes());
    archive.extend(VERSION.to_le_bytes());
    archive.extend(&sizes);
    archive.extend([0; 8]);
    archive.extend(((REGULAR_FILE | entry.mode & 0o7777) << 16).to_le_bytes());
    archive.extend(0_u32.to_le_bytes());
    archive.extend(entry.name.as_bytes());

    let directory_size = u32::try_from(archive.len()).map_err(failure)? - directory;
    archive.extend(END_OF_DIRECTORY.to_le_bytes());
    archive.extend([0; 4]);
    archive.extend(1_u16.to_le_bytes());
    archive.extend(1_u16.to_le_bytes());
    archive.extend(directory_size.to_le_bytes());
    archive.extend(directory.to_le_bytes());
    archive.extend(0_u16.to_le_bytes());

    Ok(archive)
}

fn finished_before(
    finished: &mut ZipArchive<File>,
    name: &str,
    data: &[u8],
) -> Result<Option<Vec<u8>>, String> {
    let Some(index) = finished.index_for_name(name) else {
        return Ok(None);
    };

    let mut entry = finished.by_index(index).map_err(failure)?;

    if entry.compression() != CompressionMethod::Deflated || entry.size() != data.len() as u64 {
        return Ok(None);
    }

    let mut known = Vec::with_capacity(data.len());
    entry.read_to_end(&mut known).map_err(failure)?;
    drop(entry);

    if known != data {
        return Ok(None);
    }

    let mut packed = Vec::new();
    finished
        .by_index_raw(index)
        .map_err(failure)?
        .read_to_end(&mut packed)
        .map_err(failure)?;

    Ok(Some(packed))
}

fn compressed(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut compressor = Compressor::new(CompressionLvl::best());
    let mut packed = vec![0; compressor.deflate_compress_bound(data.len())];
    let length = compressor
        .deflate_compress(data, &mut packed)
        .map_err(failure)?;
    packed.truncate(length);

    Ok(packed)
}

fn packed_smaller(
    archive: &mut ZipArchive<File>,
    index: usize,
    finished: Option<&mut ZipArchive<File>>,
) -> Result<Option<Entry>, String> {
    let mut file = archive.by_index(index).map_err(failure)?;

    if file.compression() != CompressionMethod::Deflated || file.size() < SMALLEST {
        return Ok(None);
    }

    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(failure)?;
    let name = file.name().map_err(failure)?.into_owned();
    let known = finished.and_then(|finished| {
        finished_before(finished, &name, &data)
            .ok()
            .flatten()
            .filter(|known| known.len() as u64 <= file.compressed_size())
    });
    let reused = known.is_some();

    let packed = match known {
        Some(known) => known,
        None => compressed(&data)?,
    };

    if !reused && packed.len() as u64 >= file.compressed_size() {
        return Ok(None);
    }

    Ok(Some(Entry {
        name,
        mode: file.unix_mode().unwrap_or(DEFAULT_MODE),
        crc: file.crc32(),
        size: u32::try_from(data.len()).map_err(failure)?,
        packed,
        reused,
    }))
}

fn copy_packed(writer: &mut ZipWriter<File>, entry: &Entry) -> Result<(), String> {
    let mut single = ZipArchive::new(Cursor::new(single_entry_archive(entry)?)).map_err(failure)?;
    let file = single.by_index_raw(0).map_err(failure)?;

    writer.raw_copy_file(file).map_err(failure)
}

fn open(path: &Path) -> Result<ZipArchive<File>, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;

    ZipArchive::new(file).map_err(failure)
}

fn pack_next(
    path: &Path,
    finished: Option<&Path>,
    next: &AtomicUsize,
    packed: &[OnceLock<Option<Entry>>],
) -> Result<(), String> {
    let mut archive = open(path)?;
    let mut finished = finished.and_then(|finished| open(finished).ok());

    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);

        let Some(slot) = packed.get(index) else {
            return Ok(());
        };

        let _ = slot.set(packed_smaller(&mut archive, index, finished.as_mut())?);
    }
}

fn pack(
    path: &Path,
    finished: Option<&Path>,
    count: usize,
) -> Result<Vec<OnceLock<Option<Entry>>>, String> {
    let packed: Vec<OnceLock<Option<Entry>>> = (0..count).map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);

    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|_| scope.spawn(|| pack_next(path, finished, &next, &packed)))
            .collect();

        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .map_err(|_| "a compressor stopped".to_owned())?
        })
    })?;

    Ok(packed)
}

fn write(path: &Path, finished: Option<&Path>, target: &Path) -> Result<usize, String> {
    let mut archive = open(path)?;
    let packed = pack(path, finished, archive.len())?;
    let mut reused = 0;
    let mut writer = ZipWriter::new(File::create(target).map_err(failure)?);

    for (index, slot) in packed.into_iter().enumerate() {
        match slot.into_inner().flatten() {
            Some(entry) => {
                reused += usize::from(entry.reused);
                copy_packed(&mut writer, &entry)?;
            }
            None => {
                let file = archive.by_index_raw(index).map_err(failure)?;
                writer.raw_copy_file(file).map_err(failure)?;
            }
        }
    }

    writer.finish().map_err(failure)?;

    Ok(reused)
}

fn length(path: &Path) -> Result<u64, String> {
    std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .map_err(failure)
}

/// Packs every file as small as deflate allows, taking over the packed form of each file that `finished`, an IPA this
/// already ran on, holds with the same contents.
pub fn recompress(path: &Path, finished: Option<&Path>) -> Result<Recompressed, String> {
    let before = length(path)?;
    let temporary = path.with_file_name(format!(".astral-recompress-{}.ipa", std::process::id()));

    let reused = match write(path, finished, &temporary) {
        Ok(reused) => reused,
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }
    };

    std::fs::rename(&temporary, path).map_err(failure)?;

    Ok(Recompressed {
        before,
        after: length(path)?,
        reused,
    })
}

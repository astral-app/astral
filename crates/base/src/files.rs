use crate::os::{self, OsStrExt};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::bridge::epoch_ms;
use crate::disk;
use crate::disk_full::note_write_failure;
use crate::log::{ERROR, log};
use crate::toml_json::without_nulls;

const STAGING_MARK: &str = ".tmp-";
const STAGING_SEED_LENGTH: usize = 6;
const DAMAGED_SUFFIX: &str = ".damaged";

static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn read_text(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok()
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut joined = path.as_os_str().to_owned();
    joined.push(suffix);
    PathBuf::from(joined)
}

/// Whether a name is that of a half-written file, which stays behind when `write_atomically` is cut off.
pub fn is_staging_name(name: &str) -> bool {
    name.rsplit_once(STAGING_MARK).is_some_and(|(_, seed)| {
        seed.len() == STAGING_SEED_LENGTH && seed.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn staging_file(path: &Path) -> std::io::Result<(PathBuf, File)> {
    loop {
        let sequence = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
        let seed = (epoch_ms() as u64)
            ^ (u64::from(crate::os::process_id()) << 20)
            ^ sequence.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let staging = with_suffix(path, &format!("{STAGING_MARK}{:06x}", seed & 0xff_ffff));

        match os::with_mode(OpenOptions::new().write(true).create_new(true), 0o644).open(&staging) {
            Ok(file) => return Ok((staging, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

pub(crate) fn flush(file: &File) -> std::io::Result<()> {
    #[cfg(feature = "kill-points")]
    if crate::kill_points::armed() {
        return Ok(());
    }

    if unsafe { libc::fsync(file.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn sync_directory(directory: Option<&Path>) {
    let directory = directory
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    if let Ok(handle) = File::open(directory) {
        let _ = flush(&handle);
    }
}

fn note(error: &std::io::Error, path: &Path) {
    note_write_failure(error.raw_os_error().unwrap_or(0), path, epoch_ms());
}

pub fn read_toml(path: &Path) -> Option<serde_json::Value> {
    let bytes = read_text(path)?;
    let table: toml::Table = toml::from_str(std::str::from_utf8(&bytes).ok()?).ok()?;
    serde_json::to_value(table).ok()
}

/// Reads what astral saved in a TOML file. One that cannot be read is moved aside, so the next save does not replace it.
pub fn read_saved<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let problem = match fs::read_to_string(path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(saved) => return saved,
            Err(error) => error.to_string(),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => return T::default(),
        Err(error) => error.to_string(),
    };

    let damaged = with_suffix(path, DAMAGED_SUFFIX);
    let kept = fs::rename(path, &damaged).is_ok();

    log(
        ERROR,
        "files",
        &format!(
            "Failed to read {}{}: {problem}",
            path.display(),
            if kept { ", so it was moved aside" } else { "" }
        ),
    );

    T::default()
}

pub fn write_toml(path: &Path, value: &serde_json::Value) -> bool {
    let Some(text) = without_nulls(value).and_then(|value| toml::to_string(&value).ok()) else {
        return false;
    };

    write_atomically(path, text.as_bytes())
}

pub fn write_atomically(path: &Path, contents: &[u8]) -> bool {
    write_in_place(path, contents, disk::write) && {
        sync_directory(path.parent());
        true
    }
}

/// Like `write_atomically`, but a power cut soon after can leave the file empty or missing.
pub fn write_unflushed(path: &Path, contents: &[u8]) -> bool {
    write_in_place(path, contents, disk::write_unflushed)
}

type Write = fn(&File, &Path, &[u8]) -> std::io::Result<()>;

fn write_in_place(path: &Path, contents: &[u8], write: Write) -> bool {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        let _ = disk::create_dir_all(parent);
    }

    disk::created();

    let (staging, file) = match staging_file(path) {
        Ok(created) => created,
        Err(error) => {
            note(&error, path);
            return false;
        }
    };

    os::set_file_mode(&file, 0o644);

    if let Err(error) = write(&file, &staging, contents) {
        note(&error, path);
        drop(file);
        let _ = disk::remove_file(&staging);
        return false;
    }

    drop(file);

    if disk::rename(&staging, path).is_err() {
        let _ = disk::remove_file(&staging);
        return false;
    }

    true
}

pub fn remove(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir(path).is_ok(),
        Ok(_) => fs::remove_file(path).is_ok(),
        Err(_) => false,
    }
}

pub fn is_contained_relative(relative: &[u8]) -> bool {
    if relative.is_empty() || relative.starts_with(b"/") {
        return false;
    }

    relative
        .split(|byte| *byte == b'/')
        .all(|part| part != b".." && part != b".")
}

pub fn file_size(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .filter(|metadata| metadata.is_file())
        .map_or(0, |metadata| metadata.len())
}

pub fn list_directory(path: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    let mut names: Vec<Vec<u8>> = entries
        .flatten()
        .map(|entry| entry.file_name().as_bytes().to_vec())
        .collect();
    names.sort();
    names
}

pub fn join_path(base: &[u8], component: &[u8]) -> Vec<u8> {
    if component.is_empty() {
        return base.to_vec();
    }

    if component.starts_with(b"/") {
        return component.to_vec();
    }

    let mut joined = base.to_vec();

    if !base.is_empty() && !base.ends_with(b"/") {
        joined.push(b'/');
    }

    joined.extend_from_slice(component);
    joined
}

fn lexically_normal(relative: &[u8]) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = Vec::new();

    for part in relative.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            b".." if parts.last().is_some_and(|last| *last != b"..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }

    if parts.is_empty() {
        return if relative.is_empty() {
            Vec::new()
        } else {
            b".".to_vec()
        };
    }

    let mut normal = parts.join(&b'/');
    let last = relative.rsplit(|byte| *byte == b'/').next().unwrap_or(b"");

    if matches!(last, b"" | b"." | b"..") && parts.last().is_some_and(|part| *part != b"..") {
        normal.push(b'/');
    }

    normal
}

fn weakly_canonical(path: &Path) -> Option<PathBuf> {
    let components: Vec<Component> = path.components().collect();

    for split in (0..=components.len()).rev() {
        let prefix: PathBuf = components[..split].iter().collect();

        let base = if split == 0 {
            std::env::current_dir().ok()?
        } else {
            match prefix.canonicalize() {
                Ok(canonical) => canonical,
                Err(_) => continue,
            }
        };

        let mut resolved = base;

        for component in &components[split..] {
            match component {
                Component::ParentDir => {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other.as_os_str()),
            }
        }

        return Some(resolved);
    }

    None
}

pub fn resolve_inside(directory: &[u8], relative: &[u8]) -> Option<Vec<u8>> {
    let normal = lexically_normal(relative);

    if relative.is_empty()
        || normal.is_empty()
        || normal.starts_with(b"/")
        || normal == b".."
        || normal.starts_with(b"../")
    {
        return None;
    }

    let directory = Path::new(OsStr::from_bytes(directory));
    let root = weakly_canonical(directory)?;
    let joined = directory.join(OsStr::from_bytes(&normal));
    let resolved = weakly_canonical(&joined)?;

    if !resolved.starts_with(&root) {
        return None;
    }

    Some(joined.as_os_str().as_bytes().to_vec())
}

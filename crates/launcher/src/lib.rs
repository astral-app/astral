use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Names the file in which the astral tool notes what it was built from.
pub const NOTE: &str = "ASTRAL_BUILD_NOTE";

/// The digest of the sources the tool was just built from.
pub const DIGEST: &str = "ASTRAL_BUILD_DIGEST";

const SWAPPING: [&str; 2] = ["vphone", "avd"];

const SOURCES: [&str; 8] = [
    ".cargo",
    "Cargo.lock",
    "Cargo.toml",
    "crates/devices",
    "crates/start",
    "crates/tools",
    "crates/tools-build",
    "rust-toolchain.toml",
];

const LEFT_OUT: [&str; 2] = ["target", "tests"];

fn hash_path(path: &Path, hasher: &mut DefaultHasher) -> io::Result<()> {
    path.file_name().hash(hasher);

    if !path.is_dir() {
        std::fs::read(path)?.hash(hasher);
        return Ok(());
    }

    let mut entries = std::fs::read_dir(path)?
        .map(|entry| Ok(entry?.path()))
        .collect::<io::Result<Vec<_>>>()?;
    entries.retain(|entry| !LEFT_OUT.iter().any(|name| entry.ends_with(name)));
    entries.sort();
    entries.len().hash(hasher);

    entries
        .iter()
        .try_for_each(|entry| hash_path(entry, hasher))
}

pub fn repository(directory: &Path) -> Option<&Path> {
    directory
        .ancestors()
        .find(|folder| folder.join("crates/launcher/Cargo.toml").is_file())
}

/// The digest of everything `swap` itself is made of. It leaves out astral's other crates: the phone's library is compiled from them afresh.
pub fn digest(root: &Path) -> io::Result<String> {
    let mut hasher = DefaultHasher::new();

    for source in SOURCES {
        hash_path(&root.join(source), &mut hasher)?;
    }

    Ok(format!("{:016x}", hasher.finish()))
}

/// Whether an older tool does the same: `swap` only builds, signs and copies the phone's library.
pub fn only_swaps(arguments: &[String]) -> bool {
    matches!(arguments, [device, action, ..] if SWAPPING.contains(&device.as_str()) && action == "swap")
}

fn built_at(tool: &Path) -> Option<u128> {
    let modified = tool.metadata().ok()?.modified().ok()?;

    Some(modified.duration_since(UNIX_EPOCH).ok()?.as_nanos())
}

pub fn write_note(note: &Path, tool: &Path, digest: &str) -> io::Result<()> {
    let built = built_at(tool).ok_or(io::ErrorKind::NotFound)?;

    std::fs::write(note, format!("{digest}\n{built}\n{}\n", tool.display()))
}

/// The tool an earlier command built, when it was built from the same sources and nothing replaced it since.
pub fn built_tool(note: &Path, digest: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(note).ok()?;
    let mut lines = text.lines();
    let same_sources = lines.next()? == digest;
    let built = lines.next()?.parse().ok()?;
    let tool = PathBuf::from(lines.next()?);

    (same_sources && built_at(&tool) == Some(built)).then_some(tool)
}

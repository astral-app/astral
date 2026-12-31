use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use astral_tools_build::curl::{curl, each_at_once};
use astral_tools_build::{files, hex};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::pack_pictures::{RETRIES, pointed_to};
use crate::repo;

const USAGE: &str = "usage: astral fluent-emoji <pack folder> [code points ...]";
const ORIGINALS: &str = "microsoft/fluentui-emoji-animated";
const REVISION: &str = "daa0365c09795789ed2bc6e8b228c97736cb6669";
const PROGRAMS: [&str; 5] = ["curl", "tar", "ffmpeg", "cwebp", "webpmux"];
const TONES: [(&str, &str); 5] = [
    ("Light", "1f3fb"),
    ("Medium-Light", "1f3fc"),
    ("Medium", "1f3fd"),
    ("Medium-Dark", "1f3fe"),
    ("Dark", "1f3ff"),
];
const SMALLER: &str = "premultiply=inplace=1,scale=128:128:flags=lanczos,unpremultiply=inplace=1";
const COLOUR_QUALITY: &str = "60";
const EDGE_QUALITY: &str = "50";
const SHORTEST_PICTURE: u32 = 80;
const AT_ONCE: usize = 4;
const PNG_SIGNATURE: usize = 8;
const CHUNK_AROUND: usize = 12;
const DELAY_AT: usize = 20;
const DEFAULT_PARTS: u32 = 100;
const MILLISECONDS: u32 = 1000;

/// The code points an original's folder stands for, as the pack names its files.
pub fn named(metadata: &Value, tone: Option<&str>) -> Option<String> {
    let tone = TONES
        .iter()
        .find(|(name, _)| Some(*name) == tone)
        .map(|(_, point)| *point);
    let listed = metadata["unicodeSkintones"].as_array();

    std::iter::once(&metadata["unicode"])
        .chain(listed.into_iter().flatten())
        .filter_map(Value::as_str)
        .find(|points| {
            let worn = points
                .split(' ')
                .find(|point| TONES.iter().any(|(_, known)| known == point));

            worn == tone
        })
        .map(|points| points.replace(' ', "-"))
}

/// How long an animated PNG shows each of its pictures, in milliseconds.
pub fn delays(png: &[u8]) -> Vec<u32> {
    let mut found = Vec::new();
    let mut rest = png.get(PNG_SIGNATURE..).unwrap_or_default();

    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;

        if after.starts_with(b"fcTL")
            && let Some(&[high, low, parts_high, parts_low]) =
                after.get(4 + DELAY_AT..4 + DELAY_AT + 4)
        {
            let parts = match u16::from_be_bytes([parts_high, parts_low]) {
                0 => DEFAULT_PARTS,
                parts => u32::from(parts),
            };

            found.push(u32::from(u16::from_be_bytes([high, low])) * MILLISECONDS / parts);
        }

        rest = rest.get(CHUNK_AROUND + length..).unwrap_or_default();
    }

    found
}

/// Which pictures stay when each is shown for at least 80 ms, and for how long.
pub fn kept(delays: &[u32]) -> Vec<(usize, u32)> {
    let mut kept: Vec<(usize, u32)> = Vec::new();

    for (index, delay) in delays.iter().enumerate() {
        match kept.last_mut() {
            Some((_, shown)) if *shown < SHORTEST_PICTURE => *shown += delay,
            _ => kept.push((index, *delay)),
        }
    }

    kept
}

fn address(path: &str) -> String {
    let mut escaped = String::new();

    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte) {
            escaped.push(char::from(byte));
        } else {
            let _ = write!(escaped, "%{byte:02X}");
        }
    }

    format!("https://media.githubusercontent.com/media/{ORIGINALS}/{REVISION}/{escaped}")
}

struct Original {
    code_points: String,
    address: String,
    digest: String,
}

fn original(root: &Path, pointer: &Path) -> Option<Original> {
    let text = std::fs::read_to_string(pointer).ok()?;
    let relative = pointer.strip_prefix(root).ok()?.to_str()?;
    let parts: Vec<&str> = relative.split('/').collect();
    let tone = (parts.len() == 5).then(|| parts[2]);
    let metadata =
        std::fs::read_to_string(root.join(parts[0]).join(parts[1]).join("metadata.json"));
    let metadata: Value = serde_json::from_str(&metadata.ok()?).ok()?;

    Some(Original {
        code_points: named(&metadata, tone)?,
        address: address(relative),
        digest: pointed_to(&text)?.to_owned(),
    })
}

fn originals(scratch: &Path) -> Result<BTreeMap<String, Original>, String> {
    let archive = scratch.join("originals.tar.gz");
    let archive = archive.to_string_lossy();
    let source = format!("https://codeload.github.com/{ORIGINALS}/tar.gz/{REVISION}");
    curl(&[], &["--fail", "--output", &archive, &source])?;
    repo::run(
        scratch,
        "tar",
        &repo::strings(&["-xzf", &archive, "--strip-components", "1"]),
    )?;
    let mut found = BTreeMap::new();
    files::walk(&scratch.join("assets"), &|_| false, &mut |path| {
        if path.extension().is_some_and(|extension| extension == "png")
            && let Some(original) = original(scratch, path)
        {
            found.insert(original.code_points.clone(), original);
        }
    });

    Ok(found)
}

fn download(original: &Original, target: &Path) -> Result<Vec<u8>, String> {
    let output = target.to_string_lossy();
    let mut arguments = vec!["--fail"];
    arguments.extend(RETRIES);
    arguments.extend(["--output", &output, &original.address]);
    curl(&[], &arguments)?;
    let bytes = std::fs::read(target).map_err(|error| error.to_string())?;

    if hex::lower(&Sha256::digest(&bytes)) == original.digest {
        Ok(bytes)
    } else {
        Err("the download is not the file Microsoft lists".to_owned())
    }
}

fn encode(original: &Original) -> Result<Vec<u8>, String> {
    let work = repo::scratch()?;
    let bytes = download(original, &work.0.join("original.png"))?;
    repo::output(
        &work.0,
        "ffmpeg",
        &repo::strings(&[
            "-v",
            "error",
            "-f",
            "apng",
            "-i",
            "original.png",
            "-vf",
            SMALLER,
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "rgba",
            "-start_number",
            "0",
            "%d.png",
        ]),
    )?;
    let delays = delays(&bytes);
    let mut arguments = Vec::new();

    if delays.is_empty() || work.0.join(format!("{}.png", delays.len())).exists() {
        return Err("the pictures and their times do not match".to_owned());
    }

    for (index, shown) in kept(&delays) {
        let picture = format!("{index}.webp");
        repo::output(
            &work.0,
            "cwebp",
            &repo::strings(&[
                "-quiet",
                "-q",
                COLOUR_QUALITY,
                "-alpha_q",
                EDGE_QUALITY,
                "-sharp_yuv",
                &format!("{index}.png"),
                "-o",
                &picture,
            ]),
        )?;
        arguments.extend(["-frame".to_owned(), picture, format!("+{shown}+0+0+1-b")]);
    }

    arguments.extend(repo::strings(&[
        "-loop",
        "0",
        "-bgcolor",
        "0,0,0,0",
        "-o",
        "smaller.webp",
    ]));
    repo::output(&work.0, "webpmux", &arguments)?;

    std::fs::read(work.0.join("smaller.webp")).map_err(|error| error.to_string())
}

fn replace(file: &Path, original: &Original) -> Result<(), String> {
    let before = std::fs::metadata(file).map_err(|error| error.to_string())?;
    let smaller = encode(original)?;

    if (smaller.len() as u64) < before.len() {
        std::fs::write(file, smaller).map_err(|error| error.to_string())?;
    }

    Ok(())
}

fn total(files: &[PathBuf]) -> u64 {
    files
        .iter()
        .filter_map(|file| std::fs::metadata(file).ok())
        .map(|file| file.len())
        .sum()
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let (pack, wanted) = arguments.split_first().ok_or(USAGE)?;

    if let Some(missing) = PROGRAMS.iter().find(|name| !repo::has_command(name)) {
        return Err(format!("{missing} is not installed"));
    }

    let wanted: BTreeSet<&str> = wanted.iter().map(String::as_str).collect();
    let scratch = repo::scratch()?;
    let originals = originals(&scratch.0)?;
    let pictures: Vec<PathBuf> = std::fs::read_dir(Path::new(pack).join("animated"))
        .map_err(|error| format!("{pack}: {error}"))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| wanted.is_empty() || wanted.contains(code_points(path)))
        .collect();
    let (found, without): (Vec<_>, Vec<_>) = pictures
        .iter()
        .partition(|path| originals.contains_key(code_points(path)));
    let before = total(&pictures);
    let outcome = each_at_once(&found, AT_ONCE, |file| {
        replace(file, &originals[code_points(file)])
            .map_err(|problem| format!("{}: {problem}", file.display()))
    });
    println!(
        "{} animated emoji went from {before} to {} bytes; {} have no original and stay as they are.",
        pictures.len(),
        total(&pictures),
        without.len()
    );

    outcome
}

fn code_points(path: &Path) -> &str {
    path.file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
}

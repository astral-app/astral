use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use astral_tools_build::curl::{bearer, curl, each_at_once};
use astral_tools_build::{files, hex};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::repo;

const STORE: &str = "https://files.astral.llc";
const UPLOAD: &str = "https://api.astral.llc/v1/addon-pictures";
const AUDIENCE: &str = "https://api.astral.llc";
const SAMPLE: &str = "packages/addons/emoji-packs/fluent/emoji/*";
const LIST: &str = "catalog/pictures.txt";
const POINTER: &str = "version https://git-lfs.github.com/spec/v1";
const POINTER_LIMIT: u64 = 1024;
const BATCH: usize = 400;
const AT_ONCE: usize = 16;
pub const RETRIES: [&str; 3] = ["--retry", "5", "--retry-all-errors"];

/// A picture's digest and the path it is served at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Picture {
    pub digest: String,
    pub path: String,
}

impl Picture {
    fn line(&self) -> String {
        format!("{} {}\n", self.digest, self.path)
    }
}

/// The digest a Git LFS pointer names, or nothing when the text is not a pointer.
pub fn pointed_to(text: &str) -> Option<&str> {
    text.starts_with(POINTER)
        .then(|| {
            text.lines()
                .find_map(|line| line.strip_prefix("oid sha256:"))
        })
        .flatten()
        .map(str::trim)
}

/// Reads the list of stored pictures.
pub fn read_list(text: &str) -> BTreeSet<Picture> {
    text.lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(digest, path)| Picture {
            digest: digest.to_owned(),
            path: path.to_owned(),
        })
        .collect()
}

/// Says whether an answer's headers show the pictures' own store and not GitHub Pages.
pub fn from_store(headers: &str) -> bool {
    let found = headers
        .lines()
        .any(|line| line.starts_with("HTTP/") && line.split_whitespace().nth(1) == Some("200"));
    let pages = headers.lines().any(|line| {
        line.to_ascii_lowercase()
            .starts_with("x-github-request-id:")
    });

    found && !pages
}

fn append(variable: &str, line: &str) -> Result<(), String> {
    let Ok(path) = std::env::var(variable) else {
        println!("{line}");
        return Ok(());
    };

    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .and_then(|mut file| writeln!(file, "{line}"))
        .map_err(|error| format!("{path}: {error}"))
}

fn moment() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

pub fn served() -> Result<(), String> {
    let sample = repo::tracked_files(&[SAMPLE])?
        .into_iter()
        .next()
        .ok_or("The fluent pack has no pictures")?;
    let name = sample.rsplit('/').next().unwrap_or_default();
    let address = format!(
        "https://astral.llc/catalog/emoji-packs/fluent/emoji/{name}?t={}",
        moment()
    );
    let headers = curl(&[], &["--head", "--retry", "3", &address])?;

    if from_store(&String::from_utf8_lossy(&headers)) {
        append("GITHUB_OUTPUT", "served=true")?;
        append(
            "GITHUB_STEP_SUMMARY",
            "astral.llc serves the pack pictures from their own store.",
        )?;
    }

    Ok(())
}

fn catalog_pictures(site: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    files::walk(&site.join("catalog"), &|_| false, &mut |path| {
        let kept = path.strip_prefix(site).is_ok_and(|path| {
            path.components()
                .any(|part| matches!(part.as_os_str().to_str(), Some("emoji" | "animated")))
        });

        if kept && path.is_file() {
            found.push(path.to_owned());
        }
    });
    found.sort();

    found
}

fn pointer_in(file: &Path) -> Option<String> {
    let small = std::fs::metadata(file).ok()?.len() <= POINTER_LIMIT;
    let text = small
        .then(|| std::fs::read_to_string(file).ok())
        .flatten()?;

    pointed_to(&text).map(str::to_owned)
}

fn wanted(site: &Path, pictures: &[PathBuf]) -> Result<BTreeSet<Picture>, String> {
    pictures
        .iter()
        .map(|file| {
            let digest = match pointer_in(file) {
                Some(digest) => digest,
                None => {
                    let bytes = std::fs::read(file)
                        .map_err(|error| format!("{}: {error}", file.display()))?;
                    hex::lower(&Sha256::digest(bytes))
                }
            };

            let path = file
                .strip_prefix(site)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| format!("{} has no usable name", file.display()))?;

            Ok(Picture {
                digest,
                path: path.to_owned(),
            })
        })
        .collect()
}

fn stored() -> Result<BTreeSet<Picture>, String> {
    let address = format!("{STORE}/{LIST}?t={}", moment());
    let mut arguments = RETRIES.to_vec();
    arguments.extend(["--write-out", "\n%{http_code}", &address]);
    let answer = curl(&["Cache-Control: no-cache".to_owned()], &arguments)?;
    let answer = String::from_utf8_lossy(&answer);
    let (body, status) = answer.rsplit_once('\n').unwrap_or(("", &answer));

    match status {
        "200" => Ok(read_list(body)),
        "404" => Ok(BTreeSet::new()),
        other => Err(format!(
            "Could not read which pictures are stored (HTTP {other})"
        )),
    }
}

fn variable(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("{name} is not set"))
}

pub fn token() -> Result<String, String> {
    let asking = bearer(&variable("ACTIONS_ID_TOKEN_REQUEST_TOKEN")?);
    let address = format!(
        "{}&audience={AUDIENCE}",
        variable("ACTIONS_ID_TOKEN_REQUEST_URL")?
    );
    let answer = curl(&[asking], &["--fail", "--retry", "5", &address])?;
    let answer: Value = serde_json::from_slice(&answer).map_err(|error| error.to_string())?;
    let token = answer["value"]
        .as_str()
        .ok_or("GitHub gave no identity token")?;
    println!("::add-mask::{token}");

    Ok(token.to_owned())
}

fn send(token: &str, picture: &Picture, file: &Path) -> Result<(), String> {
    let headers = [bearer(token), format!("x-sha256: {}", picture.digest)];
    let address = format!("{UPLOAD}/{}", picture.path);
    let file = file.to_string_lossy();
    let mut arguments = vec!["--fail"];
    arguments.extend(RETRIES);
    arguments.extend(["--upload-file", &file, &address]);

    curl(&headers, &arguments)
        .map(drop)
        .map_err(|problem| format!("{}: {problem}", picture.path))
}

fn source_of(root: &Path, site: &Path, picture: &Picture) -> PathBuf {
    let file = site.join(&picture.path);

    match pointer_in(&file) {
        Some(digest) => root
            .join(".git/lfs/objects")
            .join(&digest[..2])
            .join(&digest[2..4])
            .join(digest),
        None => file,
    }
}

pub fn store() -> Result<(), String> {
    let root = repo::root()?;
    let site = root.join("site");
    let already_served = std::env::var("SERVED").is_ok_and(|served| served == "true");
    let pictures = catalog_pictures(&site);
    let wanted = wanted(&site, &pictures)?;
    let stored = stored()?;
    let missing: Vec<Picture> = wanted.difference(&stored).cloned().collect();
    append(
        "GITHUB_STEP_SUMMARY",
        &format!(
            "{} of {} pack pictures are new in the store.",
            missing.len(),
            wanted.len()
        ),
    )?;

    if !missing.is_empty() && already_served {
        let signed = variable("SIGNED")?;
        repo::run(
            &root,
            "git",
            &repo::strings(&["lfs", "fetch", "origin", signed.as_str()]),
        )?;
    }

    for batch in missing.chunks(BATCH) {
        let token = token()?;
        each_at_once(batch, AT_ONCE, |picture| {
            send(&token, picture, &source_of(&root, &site, picture))
        })?;
    }

    if wanted != stored {
        let list: String = wanted.iter().map(Picture::line).collect();
        let scratch = repo::scratch()?;
        let file = scratch.0.join("pictures.txt");
        std::fs::write(&file, &list).map_err(|error| format!("{}: {error}", file.display()))?;

        let picture = Picture {
            digest: hex::lower(&Sha256::digest(list.as_bytes())),
            path: LIST.to_owned(),
        };

        send(&token()?, &picture, &file)?;
    }

    if already_served {
        for file in pictures {
            std::fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        }
    }

    Ok(())
}

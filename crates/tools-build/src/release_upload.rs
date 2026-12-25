use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::curl::{bearer, curl, each_at_once};

const USAGE: &str = "usage: astral release-upload --release <id> <directory> (reads GITHUB_REPOSITORY and GH_TOKEN)";
const AT_ONCE: usize = 4;
const ATTEMPTS: usize = 5;
const PAUSE: Duration = Duration::from_secs(3);
const STALLED_BYTES_PER_SECOND: &str = "262144";
const STALLED_SECONDS: &str = "20";
const LONGEST_SECONDS: &str = "600";

struct Release {
    api: String,
    uploads: String,
    id: String,
    token: String,
}

/// The files directly inside a folder, the largest first so the last upload to finish started early.
pub fn largest_first(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<(u64, PathBuf)> = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let known = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            Some((known.len(), entry.path()))
        })
        .collect();
    files.sort_by_key(|(size, path)| (std::cmp::Reverse(*size), path.clone()));

    Ok(files.into_iter().map(|(_, path)| path).collect())
}

/// The id of an asset a failed attempt left behind under the same name.
pub fn leftover(assets: &Value, name: &str) -> Option<u64> {
    assets
        .as_array()?
        .iter()
        .find(|asset| asset["name"] == name)?["id"]
        .as_u64()
}

impl Release {
    fn curl(&self, arguments: &[&str]) -> Result<Vec<u8>, String> {
        let arguments: Vec<&str> = std::iter::once("--fail")
            .chain(arguments.iter().copied())
            .collect();

        curl(&[bearer(&self.token)], &arguments)
    }

    fn send(&self, file: &Path, name: &str) -> Result<(), String> {
        let listed = self.curl(&[
            "--max-time",
            "30",
            &format!("{}/{}/assets?per_page=100", self.api, self.id),
        ])?;
        let assets = serde_json::from_slice(&listed).map_err(|error| error.to_string())?;

        if let Some(stale) = leftover(&assets, name) {
            let address = format!("{}/assets/{stale}", self.api);
            self.curl(&["--max-time", "30", "--request", "DELETE", &address])?;
        }

        self.curl(&[
            "--speed-limit",
            STALLED_BYTES_PER_SECOND,
            "--speed-time",
            STALLED_SECONDS,
            "--max-time",
            LONGEST_SECONDS,
            "--request",
            "POST",
            "--header",
            "Content-Type: application/octet-stream",
            "--upload-file",
            &file.to_string_lossy(),
            &format!("{}/{}/assets?name={name}", self.uploads, self.id),
        ])
        .map(drop)
    }

    fn send_until_stored(&self, file: &Path) -> Result<(), String> {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{} has no usable name", file.display()))?;
        let mut last = String::new();

        for attempt in 1..=ATTEMPTS {
            match self.send(file, name) {
                Ok(()) => {
                    println!("Uploaded {name}");
                    return Ok(());
                }
                Err(problem) => {
                    println!("::warning::Attempt {attempt} to upload {name} failed: {problem}");
                    last = problem;
                    std::thread::sleep(PAUSE);
                }
            }
        }

        Err(format!("Could not upload {name}: {last}"))
    }
}

fn variable(name: &str) -> Result<String, String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{name} is not set\n{USAGE}"))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let [flag, id, directory] = arguments else {
        return Err(USAGE.to_owned());
    };

    if flag != "--release" || id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(USAGE.to_owned());
    }

    let server =
        std::env::var("GITHUB_API_URL").unwrap_or_else(|_| "https://api.github.com".to_owned());
    let api = format!("{server}/repos/{}/releases", variable("GITHUB_REPOSITORY")?);
    let release = Release {
        uploads: api.replace("api.github.com", "uploads.github.com"),
        api,
        id: id.clone(),
        token: variable("GH_TOKEN")?,
    };
    let files = largest_first(Path::new(directory))?;

    each_at_once(&files, AT_ONCE, |file| release.send_until_stored(file))
}

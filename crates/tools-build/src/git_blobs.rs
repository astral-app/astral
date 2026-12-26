use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

use crate::repo;

#[derive(Deserialize, Default)]
struct SignedFiles {
    #[serde(default)]
    files: BTreeMap<String, String>,
}

/// One `git` that answers for every file, since starting it anew takes longer than the reading.
struct Reader {
    git: Child,
    wanted: ChildStdin,
    found: BufReader<ChildStdout>,
}

static READER: Mutex<Option<Reader>> = Mutex::new(None);

impl Reader {
    fn start() -> Option<Self> {
        let mut git = Command::new("git")
            .current_dir(repo::path(&[]))
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;

        Some(Self {
            wanted: git.stdin.take()?,
            found: BufReader::new(git.stdout.take()?),
            git,
        })
    }

    /// The file, or nothing when that commit doesn't have it. An error means `git` stopped.
    fn read(&mut self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        writeln!(self.wanted, "{name}")?;
        self.wanted.flush()?;
        let mut header = String::new();

        if self.found.read_line(&mut header)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }

        let mut words = header.split_whitespace().rev();
        let Some(length) = words.next().and_then(|length| length.parse().ok()) else {
            return Ok(None);
        };
        let is_file = words.next() == Some("blob");
        let mut bytes = vec![0; length];
        self.found.read_exact(&mut bytes)?;
        self.found.read_exact(&mut [0])?;

        Ok(is_file.then_some(bytes))
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.git.kill();
        let _ = self.git.wait();
    }
}

pub fn blob(commit: &str, path: &str) -> Option<Vec<u8>> {
    if path.contains('\n') {
        return None;
    }

    let mut kept = READER.lock().unwrap_or_else(PoisonError::into_inner);
    let mut reader = kept.take().or_else(Reader::start)?;
    let found = reader.read(&format!("{commit}:{path}")).ok()?;
    *kept = Some(reader);

    found
}

pub fn text(commit: &str, path: &str) -> Option<String> {
    blob(commit, path).and_then(|bytes| String::from_utf8(bytes).ok())
}

pub fn signed_files(commit: &str, folder: &str) -> Option<BTreeMap<String, String>> {
    let signature: SignedFiles =
        toml::from_str(&text(commit, &format!("{folder}/signature"))?).ok()?;

    Some(signature.files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_folders_and_missing_names_are_told_apart() {
        let manifest = text("HEAD", "Cargo.toml").expect("the manifest");

        assert!(manifest.contains("[workspace]"));
        assert_eq!(blob("HEAD", "crates"), None);
        assert_eq!(blob("HEAD", "no such file"), None);
        assert_eq!(blob("HEAD", "Cargo.toml\nCargo.lock"), None);
        assert_eq!(text("HEAD", "Cargo.toml"), Some(manifest));
    }
}

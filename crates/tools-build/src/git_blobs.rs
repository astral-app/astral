use std::collections::BTreeMap;
use std::process::Command;

use serde::Deserialize;

use crate::repo;

#[derive(Deserialize, Default)]
struct SignedFiles {
    #[serde(default)]
    files: BTreeMap<String, String>,
}

pub fn blob(commit: &str, path: &str) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .current_dir(repo::path(&[]))
        .args(["show", &format!("{commit}:{path}")])
        .output()
        .ok()?;

    output.status.success().then_some(output.stdout)
}

pub fn text(commit: &str, path: &str) -> Option<String> {
    blob(commit, path).and_then(|bytes| String::from_utf8(bytes).ok())
}

pub fn signed_files(commit: &str, folder: &str) -> Option<BTreeMap<String, String>> {
    let signature: SignedFiles =
        toml::from_str(&text(commit, &format!("{folder}/signature"))?).ok()?;

    Some(signature.files)
}

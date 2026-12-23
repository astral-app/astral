use std::collections::BTreeSet;
use std::process::Command;

pub fn published() -> Option<BTreeSet<String>> {
    let output = Command::new("gh")
        .args([
            "release",
            "list",
            "--exclude-drafts",
            "--limit",
            "500",
            "--json",
            "tagName",
            "--jq",
            ".[].tagName",
        ])
        .output()
        .ok()?;

    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_owned)
            .collect()
    })
}

pub fn shipped(tags: Vec<String>, published: Option<&BTreeSet<String>>) -> Vec<String> {
    match published {
        Some(published) if !published.is_empty() => tags
            .into_iter()
            .filter(|tag| published.contains(tag))
            .collect(),
        _ => tags,
    }
}

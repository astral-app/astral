#!/usr/bin/env -S cargo -Zscript
---
[package]
edition = "2024"
---

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SECTIONS: [&str; 2] = ["dependencies", "build-dependencies"];

fn dependency_table(header: &str) -> Option<Option<&str>> {
    let inner = header.strip_prefix('[')?.strip_suffix(']')?;
    let inner = match inner.strip_prefix("target.") {
        Some(rest) => rest.rsplit_once("'.").or_else(|| rest.rsplit_once("\".")).map_or(rest, |(_, tail)| tail),
        None => inner,
    };
    SECTIONS.iter().find_map(|section| {
        if inner == *section {
            Some(None)
        } else {
            inner.strip_prefix(section)?.strip_prefix('.').map(Some)
        }
    })
}

fn quoted_path(text: &str) -> Option<&str> {
    let start = text.find("path")?;
    let rest = text[start + 4..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    rest.split_once('"').map(|(path, _)| path)
}

fn local_dependencies(folder: &Path) -> Vec<PathBuf> {
    let Ok(manifest) = std::fs::read_to_string(folder.join("Cargo.toml")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut table: Option<Option<String>> = None;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            table = dependency_table(line).map(|name| name.map(str::to_owned));
            continue;
        }
        let path = match &table {
            Some(Some(_)) if line.starts_with("path") => quoted_path(line),
            Some(None) => line.split_once('=').and_then(|(name, value)| {
                if name.trim().ends_with(".path") {
                    value.trim().strip_prefix('"').and_then(|rest| rest.split_once('"')).map(|(path, _)| path)
                } else if value.contains("path") {
                    quoted_path(value)
                } else {
                    None
                }
            }),
            _ => None,
        };
        if let Some(path) = path {
            found.push(folder.join(path));
        }
    }
    found
}

fn main() {
    let start = std::env::args().nth(1).expect("usage: closure.rs <crate folder>");
    let root = std::env::current_dir().expect("working directory").canonicalize().expect("canonical root");
    let mut seen = BTreeSet::new();
    let mut queue = vec![root.join(start)];
    while let Some(folder) = queue.pop() {
        let Ok(folder) = folder.canonicalize() else { continue };
        if seen.insert(folder.clone()) {
            queue.extend(local_dependencies(&folder));
        }
    }
    for folder in seen {
        println!("{}", folder.strip_prefix(&root).expect("inside the repository").display());
    }
}

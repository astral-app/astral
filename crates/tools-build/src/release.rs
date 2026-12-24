use crate::flags::Flags;
use crate::release_notes;
use crate::repo;
use crate::version_bump::{Level, next, replace_first_value};

const CRATES: [&[&str]; 5] = [
    &["crates", "core", "Cargo.toml"],
    &["crates", "tools", "Cargo.toml"],
    &["apps", "ios", "Cargo.toml"],
    &["apps", "android", "native", "Cargo.toml"],
    &["apps", "crash-intake", "Cargo.toml"],
];

const LOCKED_ALONE: [&[&str]; 2] = [&[], &["apps", "crash-intake"]];

pub fn last_release() -> Option<String> {
    let tags: Vec<String> = repo::git(&["tag", "--list", "v[0-9]*", "--sort=-v:refname"])
        .ok()?
        .lines()
        .map(str::trim)
        .filter(|tag| !tag.is_empty() && !tag.contains('-'))
        .map(str::to_owned)
        .collect();
    let published = crate::releases::published();

    crate::releases::shipped(tags, published.as_ref())
        .into_iter()
        .next()
}

fn breaking_or_feature(subject: &str) -> bool {
    let head = subject.split_once(": ").map_or("", |(head, _)| head);

    head.ends_with('!') || release_notes::parse(subject).is_some_and(|change| change.kind == "feat")
}

pub fn level_for(subjects: &[String]) -> Level {
    if subjects.iter().any(|subject| breaking_or_feature(subject)) {
        Level::Minor
    } else {
        Level::Patch
    }
}

fn subjects_since(tag: &str) -> Result<Vec<String>, String> {
    let log = repo::git(&[
        "log",
        "--no-merges",
        "--format=%B%x1e",
        &format!("{tag}..HEAD"),
    ])?;

    Ok(release_notes::subjects_in(&log))
}

fn set_value(parts: &[&str], from_section: &str, key: &str, version: &str) -> Result<(), String> {
    let path = repo::path(parts);
    let text = format!("\n{}", repo::read(&path)?);
    let from = text
        .find(from_section)
        .ok_or_else(|| format!("{}: no {from_section}", path.display()))?;
    let updated = replace_first_value(&text, from, key, version)
        .ok_or_else(|| format!("{}: no {key} after {from_section}", path.display()))?;

    std::fs::write(&path, &updated[1..]).map_err(|error| format!("{}: {error}", path.display()))
}

fn set_control_version(version: &str) -> Result<(), String> {
    let path = repo::path(&["apps", "ios", "control"]);
    let text = repo::read(&path)?;
    let updated: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("Version: ") {
                format!("Version: {version}")
            } else {
                line.to_owned()
            }
        })
        .collect();

    std::fs::write(&path, updated.join("\n") + "\n")
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn stamp_version(version: &str) -> Result<(), String> {
    std::fs::write(repo::path(&["version.txt"]), format!("{version}\n"))
        .map_err(|error| format!("version.txt: {error}"))?;
    set_control_version(version)
}

fn write_version(version: &str) -> Result<(), String> {
    stamp_version(version)?;

    for parts in CRATES {
        set_value(parts, "\n[package]", "version", version)?;
    }

    for folder in LOCKED_ALONE {
        repo::output(
            &repo::path(folder),
            "cargo",
            &["update", "--workspace"].map(str::to_owned),
        )?;
    }

    Ok(())
}

fn announce(version: &str) -> Result<(), String> {
    set_value(&[repo::CATALOG], "\n[astral]", "version", version)?;
    set_value(&[repo::CATALOG], "\n[astral]", "published", version)?;
    crate::signing::run(&[])?;
    println!("the catalog now offers astral {version}");

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("release")
        .boolean("minor")
        .boolean("patch")
        .boolean("dry-run")
        .boolean("next")
        .boolean("last")
        .string("catalog", "")
        .string("stamp", "")
        .string("record", "")
        .parse(arguments)?;

    let catalog = flags.get("catalog");

    if !catalog.is_empty() {
        return announce(&catalog);
    }

    let stamp = flags.get("stamp");

    if !stamp.is_empty() {
        return stamp_version(&stamp);
    }

    let record = flags.get("record");

    if !record.is_empty() {
        return write_version(&record);
    }

    let previous = last_release();

    if flags.flag("last") {
        println!("{}", previous.unwrap_or_default());
        return Ok(());
    }

    let current = match &previous {
        Some(tag) => tag.trim_start_matches('v').to_owned(),
        None => repo::read(&repo::path(&["version.txt"]))?.trim().to_owned(),
    };

    let subjects = match &previous {
        Some(tag) => subjects_since(tag)?,
        None => Vec::new(),
    };

    let level = match Level::from_flags(flags.flag("minor"), flags.flag("patch"))? {
        Some(level) => level,
        None if previous.is_none() => Level::Minor,
        None => level_for(&subjects),
    };

    let version = next(&current, level)?;

    if flags.flag("next") {
        println!("{version}");
        return Ok(());
    }

    println!(
        "astral {current} -> {version} ({level:?}, since {})",
        previous.as_deref().unwrap_or("the start")
    );
    println!("\n{}", release_notes::notes(&subjects));

    if !flags.flag("dry-run") {
        println!(
            "\nthe hourly Beta workflow releases this from main; start release.yml with version {version} to release it now"
        );
    }

    Ok(())
}

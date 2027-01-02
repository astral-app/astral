use std::path::{Path, PathBuf};

use astral_tools_checks::site_addons;
use sha2::{Digest, Sha256};

use crate::{files, hex, preview_card, previews, repo, side_by_side};

const DRAWN_AS: &str = "2";
const SCENE: &str = include_str!("preview_scene.toml");
const POINTER: &[u8] = b"version https://git-lfs.github.com/spec/v1";
const POINTED_TO: &str = "oid sha256:";
const SIGNATURE: &str = "signature";
const KEY_DIGITS: usize = 20;

struct Addon {
    kind: &'static str,
    identifier: String,
    folder: PathBuf,
}

fn is_pointer(contents: &[u8]) -> bool {
    contents.starts_with(POINTER)
}

fn digest_of(contents: &[u8]) -> String {
    String::from_utf8_lossy(contents)
        .lines()
        .filter(|_| is_pointer(contents))
        .find_map(|line| line.strip_prefix(POINTED_TO))
        .map_or_else(|| hex::lower(&Sha256::digest(contents)), str::to_owned)
}

fn sources(addon: &Addon) -> Vec<PathBuf> {
    if addon.folder.is_file() {
        return vec![addon.folder.clone()];
    }

    let mut found = Vec::new();
    files::walk(&addon.folder, &|_| false, &mut |file| {
        found.push(file.to_owned());
    });
    found.retain(|file| file.file_name().is_some_and(|name| name != SIGNATURE));
    found.sort();
    found
}

fn key_of(addon: &Addon) -> Result<String, String> {
    let mut hash = Sha256::new();
    hash.update(DRAWN_AS);
    hash.update(SCENE);

    if let Some(steps) = previews::steps_of(addon.kind, &addon.identifier) {
        hash.update(steps);
    }

    for file in sources(addon) {
        let contents =
            std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let name = file.strip_prefix(&addon.folder).unwrap_or(&file);
        hash.update(name.to_string_lossy().as_bytes());
        hash.update(digest_of(&contents));
    }

    let mut key = hex::lower(&hash.finalize());
    key.truncate(KEY_DIGITS);

    Ok(key)
}

fn fetch_pictures(addons: &[&Addon]) -> Result<(), String> {
    let root = repo::root()?;
    let pointing: Vec<String> = addons
        .iter()
        .filter(|addon| {
            sources(addon)
                .iter()
                .any(|file| std::fs::read(file).is_ok_and(|contents| is_pointer(&contents)))
        })
        .filter_map(|addon| addon.folder.strip_prefix(&root).ok())
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect();

    if pointing.is_empty() {
        return Ok(());
    }

    let wanted = pointing.join(",");
    repo::run(
        &root,
        "git",
        &repo::strings(&["lfs", "pull", "--include", &wanted]),
    )
}

fn kept_at(kept: &Path, addon: &Addon, key: &str) -> PathBuf {
    kept.join(format!("{}-{}-{key}", addon.kind, addon.identifier))
}

pub fn all(arguments: &[String]) -> Result<(), String> {
    let [pages, kept] = arguments else {
        return Err(previews::USAGE.into());
    };
    let [pages, kept] = [pages, kept].map(Path::new);
    let addons: Vec<Addon> = site_addons::listed()
        .into_iter()
        .map(|(kind, identifier, folder)| Addon {
            kind,
            identifier,
            folder,
        })
        .collect();
    let keyed = addons
        .iter()
        .map(|addon| Ok((addon, kept_at(kept, addon, &key_of(addon)?))))
        .collect::<Result<Vec<_>, String>>()?;
    let missing: Vec<_> = keyed
        .iter()
        .filter(|(_, folder)| !folder.join(previews::CARD).is_file())
        .collect();

    fetch_pictures(&missing.iter().map(|(addon, _)| *addon).collect::<Vec<_>>())?;

    let commands: Vec<Vec<String>> = missing
        .iter()
        .map(|(addon, folder)| {
            let [source, output] = [&addon.folder, folder].map(|path| path.to_string_lossy());
            repo::strings(&["previews", "one", addon.kind, &source, &output])
        })
        .collect();
    let drawn = side_by_side::run_mostly_waiting(&commands);

    if let Err(problems) = &drawn {
        eprintln!("{problems}");
    }

    for (addon, folder) in &keyed {
        let page = pages.join(addon.kind).join(&addon.identifier);

        if folder.join(previews::CARD).is_file() {
            files::copy_folder(folder, &page)?;
        } else {
            std::fs::create_dir_all(&page)
                .and_then(|()| std::fs::write(page.join(previews::CARD), preview_card::plain()?))
                .map_err(|error| format!("{}: {error}", page.display()))?;
        }
    }

    for entry in std::fs::read_dir(kept).into_iter().flatten().flatten() {
        if !keyed.iter().any(|(_, folder)| *folder == entry.path()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }

    println!(
        "{} pages, {} of them drawn now.",
        keyed.len(),
        commands.len()
    );

    Ok(())
}

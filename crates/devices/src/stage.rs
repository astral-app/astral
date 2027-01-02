use std::path::Path;

use astral_base::{chunking, one_file};
use astral_tools_build::files;
use astral_tools_build::git_blobs;
use astral_tools_build::languages;
use astral_tools_build::repo;
use astral_tools_build::signing;

const EMOJI_PACKS: &str = "emoji-packs";
const EMOJI_OF_BUNDLE: &str = "emoji-pack/";

fn stage_signed(mut paths: Vec<String>, folder: &Path, destination: &Path) -> Result<(), String> {
    paths.push("signature".into());

    for path in &paths {
        files::copy(&folder.join(path), &destination.join(path))?;
    }

    write_one_file(destination, &paths)
}

fn write_one_file(destination: &Path, paths: &[String]) -> Result<(), String> {
    if destination.parent().map(signing::name_of).as_deref() == Some(EMOJI_PACKS) {
        return Ok(());
    }

    let mut contents = Vec::new();

    for path in paths
        .iter()
        .filter(|path| !path.starts_with(EMOJI_OF_BUNDLE))
    {
        let file = destination.join(path);
        let read = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        contents.push((path.as_str(), read));
    }

    let packed = one_file::pack(contents.iter().map(|(path, read)| (*path, read.as_slice())))
        .ok_or_else(|| format!("{}: an addon file is too large", destination.display()))?;
    let target = destination.join(one_file::NAME);

    std::fs::write(&target, packed).map_err(|error| format!("{}: {error}", target.display()))
}

fn write_chunks(destination: &Path, relative: &str) -> Result<(), String> {
    let file = destination.join(relative);
    let contents = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;

    if contents.len() < chunking::CHUNKED_FROM {
        return Ok(());
    }

    let folder = destination.join(chunking::CHUNK_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;

    for chunk in chunking::chunks(&contents) {
        let target = folder.join(&chunk.digest);
        std::fs::write(&target, &contents[chunk.range])
            .map_err(|error| format!("{}: {error}", target.display()))?;
    }

    let index = destination.join(format!("{relative}{}", chunking::INDEX_EXTENSION));
    std::fs::write(&index, chunking::index(&contents))
        .map_err(|error| format!("{}: {error}", index.display()))
}

fn stage_chunked(paths: Vec<String>, folder: &Path, destination: &Path) -> Result<(), String> {
    stage_signed(paths.clone(), folder, destination)?;

    for path in paths {
        write_chunks(destination, &path)?;
    }

    Ok(())
}

#[derive(serde::Deserialize, Default)]
struct PreviousVersion {
    #[serde(default)]
    commit: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    base: String,
}

#[derive(serde::Deserialize, Default)]
struct ListedPlugin {
    #[serde(default)]
    previous: Vec<PreviousVersion>,
}

#[derive(serde::Deserialize, Default)]
struct ListedCatalog {
    #[serde(default)]
    plugins: Vec<ListedPlugin>,
}

fn stage_previous(previous: &PreviousVersion, target: &Path) -> Result<(), String> {
    let missing = || {
        format!(
            "{} at {}: signed files are missing",
            previous.folder, previous.commit
        )
    };

    let files = git_blobs::signed_files(&previous.commit, &previous.folder).ok_or_else(missing)?;
    let destination = target.join(&previous.base);
    let mut paths: Vec<String> = files.into_keys().collect();
    paths.push("signature".into());

    for path in &paths {
        let bytes = git_blobs::blob(&previous.commit, &format!("{}/{path}", previous.folder))
            .ok_or_else(missing)?;
        let file = destination.join(path);

        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }

        std::fs::write(&file, bytes).map_err(|error| format!("{}: {error}", file.display()))?;
    }

    write_one_file(&destination, &paths)?;

    for path in paths.iter().filter(|path| path.as_str() != "signature") {
        write_chunks(&destination, path)?;
    }

    Ok(())
}

fn stage_previous_versions(target: &Path) -> Result<(), String> {
    let catalog: ListedCatalog = toml::from_str(&repo::read(&repo::path(&[repo::CATALOG]))?)
        .map_err(|error| format!("{}: {error}", repo::CATALOG))?;

    for previous in catalog.plugins.iter().flat_map(|plugin| &plugin.previous) {
        if previous.base.contains("..") || !previous.base.starts_with("plugins/") {
            return Err(format!(
                "{}: unexpected base {}",
                repo::CATALOG,
                previous.base
            ));
        }

        stage_previous(previous, target)?;
    }

    Ok(())
}

pub fn stage_catalog(target: &Path) -> Result<(), String> {
    if target.exists() {
        std::fs::remove_dir_all(target).map_err(|error| error.to_string())?;
    }

    for folder in repo::plugin_folders()? {
        let manifest = signing::read_manifest(&folder)?;
        let destination = target.join("plugins").join(&manifest.id);
        stage_chunked(signing::signed_paths(&folder)?, &folder, &destination)?;
    }

    stage_previous_versions(target)?;

    for folder in repo::pack_folders()? {
        let manifest = signing::read_manifest(&folder)?;
        let kind = folder.parent().map(signing::name_of).unwrap_or_default();
        let destination = target.join(kind).join(&manifest.id);
        stage_signed(signing::pack_paths(&folder)?, &folder, &destination)?;
    }

    files::copy_glob(&repo::path(&["packages", "catalog", "index.toml*"]), target)?;
    files::copy_glob(
        &repo::path(&["packages", "catalog", languages::FOLDER, "*.toml"]),
        &target.join(languages::FOLDER),
    )?;
    files::copy_glob(
        &repo::path(&["packages", "addons", "themes", "*.toml"]),
        &target.join("themes"),
    )?;

    if let Some(dictionary) = astral_tools_build::dictionary::read() {
        astral_tools_build::dictionary::write_compressed(&dictionary, target)?;
    }

    Ok(())
}

pub fn stage_resources(target: &Path) -> Result<(), String> {
    if target.exists() {
        std::fs::remove_dir_all(target).map_err(|error| error.to_string())?;
    }

    let copies = vec![
        (
            repo::path(&["docs", "themes", "palettes", "*.toml"]),
            target.join("palettes"),
        ),
        (
            repo::path(&["packages", "catalog", "index.toml*"]),
            target.join("catalog"),
        ),
        (
            repo::path(&["packages", "addons", "themes", "*.toml"]),
            target.join("catalog/themes"),
        ),
        (
            repo::path(&astral_tools_build::dictionary::FILE),
            target.join("catalog"),
        ),
        (
            repo::path(&["packages", "assets", "*.svg"]),
            target.join("assets"),
        ),
        (
            repo::path(&["packages", "assets", "*.png"]),
            target.join("assets"),
        ),
    ];

    for (pattern, destination) in copies {
        files::copy_glob(&pattern, &destination)?;
    }

    let changelog = target.join("changelog.md");

    std::fs::write(
        &changelog,
        astral_tools_build::release_notes::current(None)?,
    )
    .map_err(|error| format!("{}: {error}", changelog.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [flag, target] if flag == "--catalog" => stage_catalog(Path::new(target)),
        [target] => stage_resources(Path::new(target)),
        _ => Err("usage: astral stage [--catalog] <directory>".into()),
    }
}

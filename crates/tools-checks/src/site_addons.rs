use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use astral_addon_rules::bundle;
use astral_core::render::shader;
use astral_core::settings::listing_page;
use astral_core::support::translations::tr;
use astral_tools_build::repo;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::sound_levels;

const GITHUB: &str = "https://github.com/astral-app/astral";
const PUBLISHED_CATALOG: &str = "https://astral.llc/catalog/";
const FETCHED_ON_USE: [&str; 2] = ["emoji", "animated"];
const RECENT_RELEASES: usize = 12;
const LISTED_RELEASES: usize = 5;

/// What a shader that takes the theme's colours is shown in.
const BORROWED_COLORS: [u32; 2] = [0x5B_D8B0, 0xA7_7BFF];

const ICON_PREVIEWS: usize = 60;
const EMOJI_SAMPLES: usize = 45;
const LIST_PICTURE: &str = "list.webp";
const LINK_CARD: &str = "card.png";
const FONT_FOLDER: &str = "fonts";
const SAMPLE_FACES: [&str; 3] = ["heading", "bold", "normal"];
pub const ASSET_PREFIX: &str = "asset:";
pub const SOUND_EXTENSIONS: [&str; 5] = ["mp3", "m4a", "wav", "caf", "aac"];

const SECTIONS: [(&str, &str); 8] = [
    ("plugins", "plugin"),
    ("themes", "theme"),
    ("icon-packs", "icon-pack"),
    ("emoji-packs", "emoji-pack"),
    ("font-packs", "font-pack"),
    ("sound-packs", "sound-pack"),
    ("shaders", "shader"),
    ("bundles", "bundle"),
];

fn packages() -> PathBuf {
    repo::path(&["packages"])
}

fn read_toml(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<Value>(&text).ok())
        .unwrap_or_else(|| json!({}))
}

fn ordered_table(path: &Path, table: &str) -> Vec<(String, String)> {
    let Some(document) = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
    else {
        return Vec::new();
    };

    let Some(entries) = document.get(table).and_then(toml_edit::Item::as_table_like) else {
        return Vec::new();
    };

    entries
        .iter()
        .filter_map(|(key, item)| Some((key.to_owned(), item.as_str()?.to_owned())))
        .collect()
}

fn text<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

fn asset(path: &Path) -> Value {
    Value::String(format!("{ASSET_PREFIX}{}", path.display()))
}

fn folder_of(kind: &str, entry: &Value) -> PathBuf {
    let addons = packages().join("addons");

    if kind != "plugin" {
        return addons.join(text(entry, "base").unwrap_or_default());
    }

    let id = text(entry, "id").unwrap_or_default();
    addons
        .join("plugins")
        .join(id.strip_prefix("astral.").unwrap_or(id))
}

const REMIX_FOLDERS: [&str; 3] = ["lib", "i18n", "tests"];
const REMIX_SETTINGS: &str = "settings.toml";
const REMIX_MEDIA: [&str; 7] = ["png", "webp", "mp3", "m4a", "aac", "wav", "caf"];
const REMIX_LARGEST_PACK: u64 = 20 * 1024 * 1024;
const SIGNATURE: &str = "signature";
const LFS_POINTER: &str = "version https://git-lfs.github.com/spec/";
const LFS_POINTER_LIMIT: u64 = 1024;

fn text_files(path: &Path, prefix: &str, found: &mut Map<String, Value>) {
    for entry in std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        let child = entry.path();

        if child.is_dir() {
            text_files(&child, &name, found);
        } else if (name.ends_with(".lua") || name.ends_with(".toml"))
            && let Ok(text) = std::fs::read_to_string(&child)
        {
            found.insert(name, Value::String(text));
        }
    }
}

fn is_media(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| REMIX_MEDIA.contains(&extension))
}

fn remix_media(path: &Path) -> Vec<String> {
    let mut files = Vec::new();
    files_under(path, "", &mut files);
    files.retain(|name| is_media(name));
    files.sort();
    files
}

fn holds_only_media(path: &Path) -> bool {
    let mut files = Vec::new();
    files_under(path, "", &mut files);
    files.iter().all(|name| is_media(name))
}

fn is_whole(path: &Path) -> bool {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .all(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();

            if entry.path().is_dir() {
                return REMIX_FOLDERS.contains(&name.as_str()) || holds_only_media(&entry.path());
            }

            name.ends_with(".luac")
                || is_media(&name)
                || matches!(
                    name.as_str(),
                    "main.lua" | "manifest.toml" | "signature" | REMIX_SETTINGS
                )
        })
}

fn remix_modules(path: &Path) -> Map<String, Value> {
    let mut modules = Map::new();

    for folder in REMIX_FOLDERS {
        text_files(&path.join(folder), folder, &mut modules);
    }

    if let Ok(settings) = std::fs::read_to_string(path.join(REMIX_SETTINGS)) {
        modules.insert(REMIX_SETTINGS.to_owned(), Value::String(settings));
    }

    modules
}

fn remix_source(kind: &str, path: &Path) -> Option<String> {
    (kind == "plugin" && is_whole(path))
        .then(|| std::fs::read_to_string(path.join("main.lua")).ok())
        .flatten()
}

fn files_under(path: &Path, prefix: &str, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());

        if entry.path().is_dir() {
            files_under(&entry.path(), &format!("{name}/"), found);
        } else if name != SIGNATURE {
            found.push(name);
        }
    }
}

/// How large a file is, going by its pointer when Git LFS left the content on the server.
fn file_size(path: &Path) -> u64 {
    let length = std::fs::metadata(path).map_or(0, |metadata| metadata.len());

    if length > LFS_POINTER_LIMIT {
        return length;
    }

    std::fs::read_to_string(path)
        .ok()
        .filter(|text| text.starts_with(LFS_POINTER))
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("size ")?.parse().ok())
        })
        .unwrap_or(length)
}

fn folder_size(path: &Path) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| {
            if entry.path().is_dir() {
                folder_size(&entry.path())
            } else {
                file_size(&entry.path())
            }
        })
        .sum()
}

fn remix_pack_files(kind: &str, path: &Path) -> Option<Vec<String>> {
    let has_no_code = kind == "bundle" || kind.ends_with("-pack");

    if !has_no_code || folder_size(path) > REMIX_LARGEST_PACK {
        return None;
    }

    let mut files = Vec::new();
    files_under(path, "", &mut files);
    files.sort();

    (!files.is_empty()).then_some(files)
}

fn remix_theme(kind: &str, path: &Path) -> Option<String> {
    (kind == "theme")
        .then(|| std::fs::read_to_string(path).ok())
        .flatten()
}

fn remix(kind: &str, entry: &Value, path: &Path) -> Option<Value> {
    let mut remix = json!({
        "kind": kind,
        "name": entry["name"],
        "description": entry["description"],
    });

    if let Some(source) = remix_source(kind, path) {
        let manifest = read_toml(&path.join("manifest.toml"));
        remix["authors"] = authors(entry, &manifest);
        remix["source"] = json!(source);
        remix["modules"] = Value::Object(remix_modules(path));
        remix["manifest"] = manifest;

        let media = remix_media(path);

        if !media.is_empty() {
            remix["files"] = json!(media);
            remix["base"] = entry["base"].clone();
        }
    } else if let Some(source) = remix_theme(kind, path) {
        remix["authors"] = authors(entry, &read_toml(path));
        remix["source"] = json!(source);
    } else {
        remix["files"] = json!(remix_pack_files(kind, path)?);
        remix["base"] = entry["base"].clone();
    }

    Some(remix)
}

fn catalog() -> Value {
    read_toml(&packages().join("catalog").join("index.toml"))
}

fn entries<'a>(catalog: &'a Value, section: &str) -> impl Iterator<Item = &'a Value> {
    catalog
        .get(section)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

pub fn listed() -> Vec<(&'static str, String, PathBuf)> {
    let catalog = catalog();

    SECTIONS
        .iter()
        .flat_map(|(section, kind)| entries(&catalog, section).map(move |entry| (*kind, entry)))
        .filter_map(|(kind, entry)| {
            Some((kind, text(entry, "id")?.to_owned(), folder_of(kind, entry)))
        })
        .collect()
}

fn authors(entry: &Value, manifest: &Value) -> Value {
    entry
        .get("authors")
        .or_else(|| manifest.get("authors"))
        .cloned()
        .unwrap_or_else(|| json!([]))
}

pub fn remixes() -> Value {
    let catalog = catalog();
    let mut remixes = Map::new();

    for (section, kind) in SECTIONS {
        for entry in entries(&catalog, section) {
            if let Some(remix) = remix(kind, entry, &folder_of(kind, entry)) {
                remixes.insert(text(entry, "id").unwrap_or_default().to_owned(), remix);
            }
        }
    }

    Value::Object(remixes)
}

pub fn plugin_count() -> usize {
    entries(&catalog(), "plugins").count()
}

fn shipped_size(path: &Path) -> u64 {
    if !path.is_dir() {
        return std::fs::metadata(path).map_or(0, |metadata| metadata.len());
    }

    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let compiled = name.ends_with(".lua") && path.join(format!("{name}c")).exists();
            name != "tests"
                && name != "i18n"
                && !FETCHED_ON_USE.contains(&name.as_str())
                && !compiled
        })
        .map(|entry| shipped_size(&entry.path()))
        .sum()
}

fn plugin_icon(entry: &Value, folder: &Path) -> Value {
    plugin_icon_file(entry, folder).map_or(Value::Null, |file| asset(&file))
}

pub fn plugin_icon_file(entry: &Value, folder: &Path) -> Option<PathBuf> {
    let assets = packages().join("assets");

    if let Some(icon) = text(entry, "icon") {
        let png = assets.join("plugin-icons").join(format!("{icon}.png"));

        if png.exists() {
            return Some(png);
        }
    }

    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let svg = assets.join("readme-icons").join(format!("{name}.svg"));

    svg.exists().then_some(svg)
}

fn plugin_settings(folder: &Path) -> Value {
    let schema = read_toml(&folder.join("settings.toml"));
    let strings = read_toml(&folder.join("i18n").join("en-US.toml"));

    let translated = |key: Option<&str>| {
        key.map(|key| Value::String(text(&strings, key).unwrap_or(key).to_owned()))
            .unwrap_or(Value::Null)
    };

    schema
        .get("setting")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|setting| text(setting, "type") != Some("notice"))
        .map(|setting| {
            compact(json!({
                "type": setting["type"],
                "title": translated(text(setting, "title")),
                "subtitle": translated(text(setting, "subtitle")),
            }))
        })
        .collect()
}

fn argb(value: &str) -> String {
    let (alpha, rgb) = value.split_at(2.min(value.len()));

    if alpha == "FF" {
        format!("#{rgb}")
    } else {
        format!("#{rgb}{alpha}")
    }
}

pub fn theme_details(path: &Path) -> Value {
    let theme = read_toml(path);
    let colors = ordered_table(path, "colors");
    let accent = colors
        .iter()
        .find(|(key, _)| key == "FF5865F2")
        .map(|(_, value)| argb(value))
        .or_else(|| {
            theme
                .pointer("/tint/color")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "#5865F2".to_owned());
    let mut seen = HashSet::new();
    let swatches: Vec<String> = colors
        .iter()
        .filter(|(_, value)| value.starts_with("FF"))
        .map(|(_, value)| argb(value))
        .filter(|swatch| seen.insert(swatch.clone()))
        .collect();

    compact(json!({
        "accent": accent,
        "gradient": theme.pointer("/background/gradient"),
        "swatches": swatches,
        "radiusScale": theme.pointer("/radius/scale"),
        "fontScale": theme.pointer("/font/scale"),
    }))
}

fn sorted_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn spread<T: Clone>(items: &[T], most: usize) -> Vec<T> {
    let step = (items.len() / most).max(1);
    items.iter().step_by(step).take(most).cloned().collect()
}

fn icon_previews(folder: &Path) -> Value {
    let icons: Vec<String> = sorted_names(&folder.join("icons"))
        .into_iter()
        .filter(|name| name.starts_with("ic_mana_"))
        .collect();
    let previews: Vec<Value> = spread(&icons, ICON_PREVIEWS)
        .iter()
        .map(|name| {
            let label = name
                .trim_start_matches("ic_mana_")
                .trim_end_matches("@3x.png")
                .replace('_', " ");
            json!({ "name": label, "src": asset(&folder.join("icons").join(name)) })
        })
        .collect();

    json!({ "count": icons.len(), "icons": previews })
}

fn sound_preview(name: &str, file: &Path) -> Value {
    let moment = listing_page::sound_moment(name).map(|(_, moment)| tr(moment));
    let mut preview = json!({ "name": name, "src": asset(file), "moment": moment });

    if let Some(heard) = sound_levels::heard(file) {
        preview["lengthMs"] = json!(heard.length_ms);
        preview["levels"] = json!(heard.levels);
    }

    preview
}

fn sound_previews(folder: &Path) -> Value {
    let mut sounds: Vec<Value> = sorted_names(&folder.join("sounds"))
        .into_iter()
        .filter_map(|name| {
            let (stem, extension) = name.rsplit_once('.')?;
            crate::site_addons::SOUND_EXTENSIONS
                .contains(&extension)
                .then(|| sound_preview(stem, &folder.join("sounds").join(&name)))
        })
        .collect();

    sounds.sort_by_key(|sound| text(sound, "name").map_or(usize::MAX, listing_page::moment_place));

    json!({ "sounds": sounds })
}

fn emoji_details(folder: &Path, base: &str) -> Value {
    let still = sorted_names(&folder.join("emoji"));
    let animated = sorted_names(&folder.join("animated"));
    let skin_tone = Regex::new("-1f3f[b-f]").expect("a valid pattern");
    let (shown, place) = if animated.is_empty() {
        (&still, "emoji")
    } else {
        (&animated, "animated")
    };
    let plain: Vec<String> = shown
        .iter()
        .filter(|name| !name.contains("-fe0f") && !skin_tone.is_match(name))
        .cloned()
        .collect();
    let samples: Vec<String> = spread(&plain, EMOJI_SAMPLES)
        .iter()
        .map(|name| format!("{PUBLISHED_CATALOG}{base}{place}/{name}"))
        .collect();

    json!({ "count": still.len(), "animatedCount": animated.len(), "samples": samples })
}

fn git(arguments: &[&str]) -> String {
    Command::new("git")
        .args(arguments)
        .current_dir(repo::path(&[]))
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

fn change(subject: &str, sha: &str) -> Value {
    let conventional = Regex::new(r"^(\w+)(?:\(([^)]*)\))?!?:\s*(.*)$").expect("a valid pattern");
    let pull_request = Regex::new(r"\s*\(#(\d+)\)$").expect("a valid pattern");
    let (kind, mut text) = conventional
        .captures(subject)
        .map_or(("", subject), |found| {
            (
                found.get(1).map_or("", |kind| kind.as_str()),
                found.get(3).map_or(subject, |text| text.as_str()),
            )
        });
    let number = pull_request.captures(text).map(|found| {
        let number: u64 = found[1].parse().unwrap_or_default();
        text = &text[..found.get(0).map_or(text.len(), |whole| whole.start())];
        number
    });
    let mut letters = text.chars();
    let text = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect::<String>())
        .unwrap_or_default();

    let kind = match kind {
        "feat" => "added",
        "fix" => "fixed",
        "perf" => "improved",
        _ => "changed",
    };

    compact(json!({ "type": kind, "text": text, "sha": &sha[..8.min(sha.len())], "pr": number }))
}

struct Commit {
    sha: String,
    date: String,
    subject: String,
}

fn version_bumps(manifest: &str) -> BTreeMap<String, String> {
    let bumped = Regex::new(r#"(?m)^\+version = "([^"]+)""#).expect("a valid pattern");

    git(&["log", "--format=%x1e%H", "-p", "-U0", "--", manifest])
        .split('\u{1e}')
        .skip(1)
        .filter_map(|block| {
            let sha = block.get(..40)?.to_owned();
            let version = bumped.captures(block)?[1].to_owned();
            Some((sha, version))
        })
        .collect()
}

fn in_scope(subject: &str, scopes: &[&str]) -> bool {
    let scoped = Regex::new(r"^\w+\(([^)]*)\)").expect("a valid pattern");

    scoped.captures(subject).is_some_and(|found| {
        found[1]
            .split(',')
            .any(|part| scopes.contains(&part.trim()))
    })
}

fn releases(path: &Path, manifest: &Path, scopes: &[&str]) -> (Vec<Value>, Option<String>) {
    let root = repo::path(&[]);

    let relative = |target: &Path| {
        target
            .strip_prefix(&root)
            .unwrap_or(target)
            .display()
            .to_string()
    };

    let bumps = version_bumps(&relative(manifest));
    let log = git(&["log", "--format=%H\t%aI\t%s", "--", &relative(path)]);
    let commits: Vec<Commit> = log
        .lines()
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            Some(Commit {
                sha: parts.next()?.to_owned(),
                date: parts.next()?.to_owned(),
                subject: parts.next().unwrap_or_default().to_owned(),
            })
        })
        .rev()
        .collect();
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut pending: Vec<&Commit> = Vec::new();

    for commit in &commits {
        pending.push(commit);

        let Some(version) = bumps.get(&commit.sha) else {
            continue;
        };

        let own: Vec<&Commit> = pending
            .iter()
            .copied()
            .filter(|entry| in_scope(&entry.subject, scopes))
            .collect();
        let listed = if own.is_empty() { vec![commit] } else { own };
        let changes: Vec<Value> = listed
            .iter()
            .rev()
            .map(|entry| change(&entry.subject, &entry.sha))
            .collect();
        pending.clear();

        if seen.insert(version.clone()) {
            found.push(json!({
                "version": version,
                "date": commit.date,
                "sha": &commit.sha[..8.min(commit.sha.len())],
                "changes": changes,
            }));
        }
    }

    let created = found
        .first()
        .and_then(|release| text(release, "date"))
        .map(str::to_owned);
    let recent = found.into_iter().rev().take(RECENT_RELEASES).collect();
    (recent, created)
}

fn permission_text(key: &str, strings: &Value) -> String {
    let name = format!("ASTRAL_PERMISSION_{}", key.to_uppercase().replace('.', "_"));
    text(strings, &name).unwrap_or(key).to_owned()
}

fn compact(mut value: Value) -> Value {
    if let Value::Object(map) = &mut value {
        map.retain(|_, field| !field.is_null());
    }

    value
}

fn font_details(folder: &Path, base: &str) -> Value {
    let faces = ordered_table(&folder.join("manifest.toml"), "faces");
    let sample = SAMPLE_FACES
        .iter()
        .find_map(|wanted| faces.iter().find(|(face, _)| face == wanted))
        .map(|(_, file)| {
            let is_shipped = folder.join(FONT_FOLDER).join(file).is_file();
            let source =
                is_shipped.then(|| format!("{PUBLISHED_CATALOG}{base}{FONT_FOLDER}/{file}"));
            json!({ "name": file, "src": source })
        });
    let faces: Vec<Value> = faces
        .iter()
        .map(|(face, file)| json!([face, file]))
        .collect();

    json!({ "faces": faces, "sample": sample })
}

fn shader_details(folder: &Path) -> Value {
    let manifest = read_toml(&folder.join("manifest.toml"));
    let source = std::fs::read_to_string(folder.join(bundle::SHADER_FILE)).unwrap_or_default();

    let colors: Vec<u32> = manifest["colors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|color| u32::from_str_radix(color.trim_start_matches('#'), 16).ok())
        .collect();

    let colors = if colors.is_empty() {
        BORROWED_COLORS.to_vec()
    } else {
        colors
    };

    let speed = manifest["speed"].as_f64().unwrap_or(1.0);

    json!({
        "source": shader::framed(&source).unwrap_or_default(),
        "inputs": shader::inputs(&colors, speed, manifest["wakes_on_messages"] == true),
        "opacity": manifest["opacity"].as_f64().unwrap_or(1.0),
    })
}

/// What the theme and each pack show on the site, for one published alone or as a part of a bundle.
fn details(kind: &str, path: &Path, base: &str) -> Option<(&'static str, Value)> {
    Some(match kind {
        "theme" => ("theme", theme_details(path)),
        "icon-pack" => ("iconPack", icon_previews(path)),
        "emoji-pack" => ("emojiPack", emoji_details(path, base)),
        "font-pack" => ("fontPack", font_details(path, base)),
        "sound-pack" => ("soundPack", sound_previews(path)),
        "shader" => ("shader", shader_details(path)),
        _ => return None,
    })
}

/// The parts a bundle's folder holds, in the order astral lists them.
pub fn bundle_parts(path: &Path) -> impl Iterator<Item = &'static bundle::Part> {
    bundle::PARTS
        .iter()
        .filter(move |part| path.join(part.path).exists())
}

pub fn part_kind(kind: &str) -> Option<&'static str> {
    bundle::PARTS
        .iter()
        .map(|part| part.kind)
        .find(|known| *known == kind)
}

fn all_details(kind: &str, path: &Path, base: &str) -> Vec<(&'static str, Value)> {
    if kind != "bundle" {
        return details(kind, path, base).into_iter().collect();
    }

    let kinds: Vec<&str> = bundle_parts(path).map(|part| part.kind).collect();

    std::iter::once(("parts", json!(kinds)))
        .chain(bundle_parts(path).filter_map(|part| {
            details(
                part.kind,
                &path.join(part.path),
                &format!("{base}{}", part.path),
            )
        }))
        .collect()
}

fn addon(kind: &str, section: &str, entry: &Value, permission_strings: &Value) -> Value {
    let path = folder_of(kind, entry);
    let is_folder = path.is_dir();

    let manifest_path = if is_folder {
        path.join("manifest.toml")
    } else {
        path.clone()
    };

    let manifest = read_toml(&manifest_path);
    let slug = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();

    let slug = if is_folder {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        slug
    };

    let (recent, created) = releases(&path, &manifest_path, &[&slug, section]);
    let description = text(entry, "description").unwrap_or_default();
    let ios_only = Regex::new(r"\biOS only\b")
        .expect("a valid pattern")
        .is_match(description);
    let permissions: Vec<Value> = manifest
        .get("permissions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|key| json!({ "key": key, "text": permission_text(key, permission_strings) }))
        .collect();
    let min_api = text(entry, "min_api_version").filter(|version| *version != "0.0.0");

    let folder_slash =
        if kind != "plugin" && text(entry, "base").is_some_and(|base| base.ends_with('/')) {
            "/"
        } else {
            ""
        };

    let relative = format!(
        "{}{folder_slash}",
        path.strip_prefix(repo::path(&[]))
            .unwrap_or(&path)
            .display()
    );
    let mut described = compact(json!({
        "id": entry["id"],
        "kind": kind,
        "name": entry["name"],
        "description": description,
        "version": entry["version"],
        "minApi": min_api,
        "authors": authors(entry, &manifest),
        "includes": entry.get("includes"),
        "icon": if kind == "plugin" { plugin_icon(entry, &path) } else { Value::Null },
        "platforms": if ios_only { json!(["iOS"]) } else { json!(["iOS", "Android"]) },
        "size": shipped_size(&path),
        "source": format!("{GITHUB}/tree/main/{relative}"),
        "remixable": remix(kind, entry, &path).is_some(),
        "updated": recent.first().and_then(|release| release.get("date")),
        "created": created,
        "releases": recent,
        "permissions": permissions,
        "settings": if kind == "plugin" { plugin_settings(&path) } else { json!([]) },
    }));

    for (name, value) in all_details(kind, &path, text(entry, "base").unwrap_or_default()) {
        described[name] = value;
    }

    described
}

pub fn addons() -> Value {
    let catalog = catalog();
    let permission_strings = read_toml(&packages().join("core").join("i18n").join("en-US.toml"));

    SECTIONS
        .iter()
        .flat_map(|(section, kind)| {
            entries(&catalog, section)
                .map(|entry| addon(kind, section, entry, &permission_strings))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The address a file of an addon has once `astral stage --catalog` published it.
fn published(source: &str, folder: &Path, base: &str) -> Option<String> {
    let Some(path) = source.strip_prefix(ASSET_PREFIX) else {
        return Some(source.to_owned());
    };

    let inside = Path::new(path).strip_prefix(folder).ok()?;
    Some(format!("{PUBLISHED_CATALOG}{base}{}", inside.display()))
}

fn samples(found: &Value, folder: &Path, base: &str) -> Vec<Value> {
    found
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|sample| {
            let source = sample.as_str().or_else(|| text(sample, "src"))?;
            let mut shown = json!({
                "name": text(sample, "name").unwrap_or_default(),
                "source": published(source, folder, base)?,
            });

            if let Some(length) = sample["lengthMs"].as_u64() {
                shown["length_ms"] = json!(length);
            }

            Some(shown)
        })
        .collect()
}

fn phone_release(release: &Value) -> Value {
    let changes: Vec<&str> = release["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|change| text(change, "text"))
        .collect();
    let date = text(release, "date").unwrap_or_default();

    json!({
        "version": release["version"],
        "date": date.split('T').next(),
        "changes": changes,
    })
}

fn theme_colors(theme: &Value) -> Vec<&str> {
    let mut colors: Vec<&str> = Vec::new();
    let all = std::iter::once(&theme["accent"])
        .chain(theme["gradient"].as_array().into_iter().flatten())
        .chain(theme["swatches"].as_array().into_iter().flatten());

    for color in all.filter_map(Value::as_str) {
        if !colors.contains(&color) {
            colors.push(color);
        }
    }

    colors
}

/// What the phone shows on an addon's page before it is installed, next to the signed catalog's fields.
pub fn listing(
    addon: &Value,
    folder: &Path,
    base: &str,
    about: &str,
    pictures: &[String],
) -> Value {
    let releases: Vec<Value> = addon["releases"]
        .as_array()
        .into_iter()
        .flatten()
        .take(LISTED_RELEASES)
        .map(phone_release)
        .collect();
    let options: Vec<&str> = addon["settings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|setting| text(setting, "title"))
        .collect();
    let mut shown = samples(&addon["iconPack"]["icons"], folder, base);
    shown.extend(samples(&addon["emojiPack"]["samples"], folder, base));

    json!({
        "about": about.trim(),
        "pictures": pictures,
        "options": options,
        "releases": releases,
        "samples": shown,
        "sounds": samples(&addon["soundPack"]["sounds"], folder, base),
        "colors": theme_colors(&addon["theme"]),
    })
}

fn with_shader(mut page: Value, kind: &str, folder: &Path) -> Value {
    let folder = match kind {
        "shader" => folder.to_owned(),
        "bundle" => folder.join("shader"),
        _ => return page,
    };

    if let Ok(source) = std::fs::read_to_string(folder.join(bundle::SHADER_FILE)) {
        let mut shader = read_toml(&folder.join("manifest.toml"));
        shader["source"] = json!(source);
        page["shader"] = shader;
    }

    page
}

fn copy_pictures(source: &Path, target: &Path) -> Result<(), String> {
    for name in sorted_names(source)
        .iter()
        .filter(|name| name.ends_with(".webp") || *name == LINK_CARD)
    {
        astral_tools_build::files::copy(&source.join(name), &target.join(name))?;
    }

    Ok(())
}

fn published_pictures(folder: &Path, address: &str) -> Vec<String> {
    sorted_names(folder)
        .iter()
        .filter(|name| name.ends_with(".webp") && *name != LIST_PICTURE)
        .map(|name| format!("{address}/{name}"))
        .collect()
}

fn part_pictures(bundle: &Value, target: &Path) -> Vec<Value> {
    bundle["includes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| {
            let (kind, id) = part.as_str()?.split_once('.')?;
            let address = format!("{PUBLISHED_CATALOG}pages/{kind}/{id}");
            let picture = published_pictures(&target.join(kind).join(id), &address)
                .into_iter()
                .next()?;

            Some(json!({ "addon": part, "picture": picture }))
        })
        .collect()
}

fn write_listings(target: &Path) -> Result<(), String> {
    let catalog = catalog();
    let permission_strings = json!({});
    let committed = packages().join("catalog").join("pages");

    for (section, kind) in SECTIONS {
        for id in entries(&catalog, section).filter_map(|entry| text(entry, "id")) {
            let place = Path::new(kind).join(id);
            copy_pictures(&committed.join(&place), &target.join(&place))?;
        }
    }

    for (section, kind) in SECTIONS {
        for entry in entries(&catalog, section) {
            let id = text(entry, "id").unwrap_or_default();
            let own = committed.join(kind).join(id);
            let shown = target.join(kind).join(id);
            let pictures =
                published_pictures(&shown, &format!("{PUBLISHED_CATALOG}pages/{kind}/{id}"));
            let about = std::fs::read_to_string(own.join("about.txt")).unwrap_or_default();
            let folder = folder_of(kind, entry);
            let page = listing(
                &addon(kind, section, entry, &permission_strings),
                &folder,
                text(entry, "base").unwrap_or_default(),
                &about,
                &pictures,
            );
            let mut page = with_shader(page, kind, &folder);

            if kind == "bundle" {
                page["parts"] = json!(part_pictures(entry, target));
            }

            let file = target.join(kind).join(format!("{id}.json"));
            let folder = target.join(kind);
            std::fs::create_dir_all(&folder)
                .map_err(|error| format!("{}: {error}", folder.display()))?;
            std::fs::write(&file, page.to_string())
                .map_err(|error| format!("{}: {error}", file.display()))?;
        }
    }

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if let [command, target] = arguments
        && command == "listings"
    {
        return write_listings(Path::new(target));
    }

    let output = match arguments.first().map(String::as_str) {
        Some("addons") => addons(),
        Some("remixes") => remixes(),
        Some("plugin-count") => json!(plugin_count()),
        Some("release") => crate::site_release::latest(),
        Some("sideload-tools") => crate::site_release::sideload_tools(),
        Some("studio-manifest") => crate::site_studio::manifest(),
        _ => {
            return Err(
                "usage: site addons | listings <directory> | remixes | plugin-count | release | sideload-tools | studio-manifest"
                    .into(),
            );
        }
    };

    println!("{output}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conventional_subject_becomes_a_change_without_its_pull_request() {
        assert_eq!(
            change(
                "fix(vencord-reviews): keep sort order (#1200)",
                "0123456789abcdef"
            ),
            json!({ "type": "fixed", "text": "Keep sort order", "sha": "01234567", "pr": 1200 })
        );
    }

    #[test]
    fn an_unscoped_subject_is_changed() {
        assert_eq!(
            change("bump everything", "abcdef0123")["type"],
            json!("changed")
        );
    }

    #[test]
    fn only_scoped_commits_count_for_an_addon() {
        assert!(in_scope("feat(arrange, themes): x", &["themes"]));
        assert!(!in_scope("feat: x", &["themes"]));
    }

    #[test]
    fn argb_drops_an_opaque_alpha() {
        assert_eq!(argb("FF5865F2"), "#5865F2");
        assert_eq!(argb("805865F2"), "#5865F280");
    }

    #[test]
    fn spread_samples_evenly() {
        let items: Vec<u32> = (0..10).collect();
        assert_eq!(spread(&items, 4), [0, 2, 4, 6]);
    }

    #[test]
    fn a_plugin_is_remixed_with_its_files_unless_some_cannot_come_along() {
        let folder = std::env::temp_dir().join(format!("astral-remix-{}", std::process::id()));

        let write = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };

        write("main.lua", "return 1");
        write("manifest.toml", "");
        write("signature", "");
        write("main.ios.luac", "");
        write("settings.toml", "[a]");
        write("lib/helper.lua", "return 2");
        write("i18n/en-US.toml", "A = 1");
        write("tests/snapshots/sheet.snap", "");
        write("tests/main-test.lua", "return 3");

        assert_eq!(remix_source("plugin", &folder).as_deref(), Some("return 1"));
        assert_eq!(remix_source("theme", &folder), None);
        assert_eq!(
            Value::Object(remix_modules(&folder)),
            json!({
                "settings.toml": "[a]",
                "lib/helper.lua": "return 2",
                "i18n/en-US.toml": "A = 1",
                "tests/main-test.lua": "return 3",
            })
        );

        assert!(remix_media(&folder).is_empty());

        write("sprout.png", "");
        write("assets/ding.mp3", "");
        assert_eq!(remix_source("plugin", &folder).as_deref(), Some("return 1"));
        assert_eq!(remix_media(&folder), ["assets/ding.mp3", "sprout.png"]);

        write("assets/notes.txt", "");
        assert_eq!(remix_source("plugin", &folder), None);

        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_left_on_the_lfs_server_counts_with_its_real_size() {
        let folder = std::env::temp_dir().join(format!("astral-lfs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("pointer.png"),
            "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 30000000\n",
        )
        .unwrap();
        std::fs::write(folder.join("small.png"), "size 5").unwrap();

        assert_eq!(folder_size(&folder), 30_000_006);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_theme_small_pack_and_bundle_can_be_remixed() {
        let remixes = remixes();

        assert_eq!(remixes["ember"]["kind"], "theme");
        assert!(text(&remixes["ember"], "source").is_some());
        assert_eq!(remixes["chimes"]["base"], "sound-packs/chimes/");

        let sounds = remixes["chimes"]["files"].as_array().unwrap();
        assert!(sounds.contains(&json!("manifest.toml")));
        assert!(!sounds.contains(&json!(SIGNATURE)));
        assert!(remixes.get("fluent").is_none());

        let parts = remixes["campfire"]["files"].as_array().unwrap();
        assert!(parts.contains(&json!("theme.toml")));
        assert!(parts.contains(&json!("sound-pack/manifest.toml")));
    }

    #[test]
    fn a_bundle_shows_what_each_of_its_parts_holds() {
        let folder = repo::path(&["packages", "addons", "bundles", "campfire"]);
        let details = all_details("bundle", &folder, "bundles/campfire/");
        let names: Vec<&str> = details.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["parts", "theme", "fontPack", "soundPack"]);
        assert_eq!(details[0].1, json!(["theme", "font-pack", "sound-pack"]));
        assert!(all_details("plugin", &folder, "").is_empty());
    }

    #[test]
    fn a_listing_points_at_published_files_and_keeps_plain_changes() {
        let addon = json!({
            "releases": [{ "version": "1.1", "date": "2026-12-01T10:00:00Z", "changes": [{ "type": "added", "text": "More sounds" }] }],
            "settings": [{ "type": "switch", "title": "Loud" }],
            "soundPack": { "sounds": [{ "name": "ping", "src": "asset:/repo/packs/chimes/sounds/ping.m4a" }] },
            "theme": { "accent": "#111111", "swatches": ["#111111", "#222222"] },
        });
        let page = listing(
            &addon,
            Path::new("/repo/packs/chimes"),
            "sound-packs/chimes/",
            "Soft chimes.\n",
            &[],
        );

        assert_eq!(page["about"], json!("Soft chimes."));
        assert_eq!(page["options"], json!(["Loud"]));
        assert_eq!(page["colors"], json!(["#111111", "#222222"]));
        assert_eq!(
            page["sounds"],
            json!([{ "name": "ping", "source": "https://astral.llc/catalog/sound-packs/chimes/sounds/ping.m4a" }])
        );
        assert_eq!(
            page["releases"],
            json!([{ "version": "1.1", "date": "2026-12-01", "changes": ["More sounds"] }])
        );
    }
}

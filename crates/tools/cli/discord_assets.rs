use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use crate::flags::Flags;
use crate::repo;

const PUBLIC: [&str; 4] = ["apps", "web", "public", "discord-assets"];
const LISTING: [&str; 6] = [
    "apps",
    "web",
    "src",
    "studio",
    "discord-assets",
    "names.toml",
];
const RIVE_PREFIX: &str = "rive_";
const KINDS: [Kind; 4] = [Kind::Lottie, Kind::Rive, Kind::Svg, Kind::Sound];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Lottie,
    Rive,
    Svg,
    Sound,
}

impl Kind {
    fn of(entry: &str) -> Option<Self> {
        match entry.rsplit_once('.')?.1 {
            "lottie" => Some(Self::Lottie),
            "riv" => Some(Self::Rive),
            "svg" => Some(Self::Svg),
            "mp3" => Some(Self::Sound),
            _ => None,
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Lottie => "lottie",
            Self::Rive => "rive",
            Self::Svg => "svg",
            Self::Sound => "sounds",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Lottie => "json",
            Self::Rive => "riv",
            Self::Svg => "svg",
            Self::Sound => "mp3",
        }
    }
}

fn snake(name: &str) -> String {
    let mut out = String::new();

    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            out.push('_');
        }

        out.push(match character {
            '-' => '_',
            other => other.to_ascii_lowercase(),
        });
    }

    out
}

pub fn asset_name(entry: &str) -> Option<(Kind, String)> {
    let kind = Kind::of(entry)?;
    let file = entry.rsplit('/').next()?;
    let stem = file.rsplit_once('.')?.0;
    let name = match kind {
        Kind::Lottie => stem.to_owned(),
        Kind::Rive => format!("{RIVE_PREFIX}{}", snake(stem)),
        Kind::Svg | Kind::Sound => stem.replace('-', "_"),
    };

    Some((kind, name))
}

pub fn lottie_json(dot_lottie: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(dot_lottie))
        .map_err(|error| error.to_string())?;
    let entry = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.starts_with("animations/") && name.ends_with(".json"))
        .min()
        .map(std::borrow::Cow::into_owned)
        .ok_or("the .lottie has no animation")?;
    let mut contents = Vec::new();
    archive
        .by_name(&entry)
        .map_err(|error| error.to_string())?
        .read_to_end(&mut contents)
        .map_err(|error| error.to_string())?;

    Ok(contents)
}

fn read_entry(
    archive: &mut zip::ZipArchive<std::fs::File>,
    entry: &str,
) -> Result<Vec<u8>, String> {
    let mut contents = Vec::new();
    archive
        .by_name(entry)
        .map_err(|error| format!("{entry}: {error}"))?
        .read_to_end(&mut contents)
        .map_err(|error| format!("{entry}: {error}"))?;

    Ok(contents)
}

pub type Assets = BTreeMap<(Kind, String), Vec<u8>>;

pub fn collect(path: &Path) -> Result<Assets, String> {
    let label = path.display().to_string();
    let file = std::fs::File::open(path).map_err(|error| format!("{label}: {error}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| format!("{label}: {error}"))?;
    let entries: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(std::borrow::Cow::into_owned)
        .collect();
    let mut assets = Assets::new();

    for entry in entries {
        let Some((kind, name)) = asset_name(&entry) else {
            continue;
        };

        if assets.contains_key(&(kind, name.clone())) {
            continue;
        }

        let bytes = read_entry(&mut archive, &entry)?;
        let bytes = match kind {
            Kind::Lottie => lottie_json(&bytes).map_err(|error| format!("{entry}: {error}"))?,
            _ => bytes,
        };
        assets.insert((kind, name), bytes);
    }

    Ok(assets)
}

const FORMATTED_WIDTH: usize = 120;

fn toml_array(key: &str, names: &[&String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    let single = format!("{key} = [{}]", quoted.join(", "));

    if single.len() <= FORMATTED_WIDTH {
        return format!("{single}\n");
    }

    let lines: String = quoted.iter().map(|name| format!("\t{name},\n")).collect();

    format!("{key} = [\n{lines}]\n")
}

pub fn listing(assets: &Assets) -> String {
    let mut tables = Vec::new();

    for kind in KINDS {
        let names: Vec<&String> = assets
            .keys()
            .filter(|(entry, _)| *entry == kind)
            .map(|(_, name)| name)
            .collect();
        tables.push(toml_array(kind.folder(), &names));
    }

    tables.join("\n")
}

fn write(assets: &Assets) -> Result<(), String> {
    let root = repo::path(&PUBLIC);
    let _ = std::fs::remove_dir_all(&root);

    for ((kind, name), bytes) in assets {
        let folder = root.join(kind.folder());
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        std::fs::write(folder.join(format!("{name}.{}", kind.extension())), bytes)
            .map_err(|error| error.to_string())?;
    }

    let listing_path = repo::path(&LISTING);
    if let Some(parent) = listing_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(listing_path, listing(assets)).map_err(|error| error.to_string())
}

fn plain(name: &str) -> String {
    name.trim_start_matches(RIVE_PREFIX)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

pub fn already_known(assets: &Assets, kind: Kind, name: &str) -> bool {
    if kind == Kind::Sound {
        return assets.contains_key(&(kind, name.to_owned()));
    }

    let flattened = plain(name);

    assets
        .keys()
        .any(|(known, existing)| *known == kind && flattened.ends_with(&plain(existing)))
}

pub fn keep_sounds(assets: &mut Assets, folder: &Path) -> Vec<String> {
    let mut kept = Vec::new();

    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some((Kind::Sound, name)) = asset_name(&file) else {
            continue;
        };

        if already_known(assets, Kind::Sound, &name) {
            continue;
        }

        if let Ok(bytes) = std::fs::read(entry.path()) {
            assets.insert((Kind::Sound, name.clone()), bytes);
            kept.push(name);
        }
    }

    kept.sort();
    kept
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("discord-assets")
        .string("ipa", "")
        .string("apk", "")
        .parse(arguments)?;
    let mut assets = Assets::new();

    for flag in ["ipa", "apk"] {
        let path = flags.get(flag);

        if !path.is_empty() {
            for ((kind, name), bytes) in collect(Path::new(&path))? {
                if !already_known(&assets, kind, &name) {
                    assets.insert((kind, name), bytes);
                }
            }
        }
    }

    if assets.is_empty() {
        return Err("usage: astral discord-assets --ipa <Discord.ipa> [--apk <base.apk>]".into());
    }

    let kept = keep_sounds(&mut assets, &repo::path(&PUBLIC).join(Kind::Sound.folder()));

    if !kept.is_empty() {
        println!("kept, not in this build: {}", kept.join(", "));
    }

    write(&assets)?;

    for kind in KINDS {
        println!(
            "{}: {}",
            kind.folder(),
            assets.keys().filter(|(entry, _)| *entry == kind).count()
        );
    }

    Ok(())
}

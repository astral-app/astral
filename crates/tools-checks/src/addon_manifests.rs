use crate::changes;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use astral_addon_rules::{
    AddonKind, description_problems, expected_id, manifest_problems, name_problems,
};

use astral_addon_rules::{apis, bundle};
use astral_tools_build::{files, problems, repo, signing::pack_paths};

const ADDONS: [&str; 2] = ["packages", "addons"];

const CATALOG_FIELDS: [&str; 8] = [
    "name",
    "description",
    "depends",
    "library",
    "platforms",
    "min_discord",
    "provides",
    "uses",
];

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folders(kind: &str) -> Vec<PathBuf> {
    let directory = repo::path(&[ADDONS[0], ADDONS[1], kind]);
    let mut found: Vec<PathBuf> = std::fs::read_dir(&directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    found.sort();

    found
}

fn addons() -> Vec<(AddonKind, String, PathBuf)> {
    let mut found = Vec::new();

    for (directory, kind) in [
        ("plugins", AddonKind::Plugin),
        ("internal", AddonKind::Internal),
        ("icon-packs", AddonKind::Pack),
        ("font-packs", AddonKind::Pack),
        ("emoji-packs", AddonKind::Pack),
        ("sound-packs", AddonKind::Pack),
        ("shaders", AddonKind::Pack),
        ("bundles", AddonKind::Bundle),
    ] {
        for folder in folders(directory) {
            let manifest = folder.join("manifest.toml");

            if manifest.is_file() {
                found.push((kind, stem(&folder), manifest));
            }
        }
    }

    for theme in folders("themes") {
        if theme
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            found.push((AddonKind::Theme, stem(&theme), theme));
        }
    }

    found
}

pub fn catalog_entries(text: &str) -> Result<BTreeMap<String, toml::Table>, String> {
    let catalog: toml::Table =
        toml::from_str(text).map_err(|error| format!("Failed to read the catalog: {error}"))?;

    Ok(catalog
        .into_iter()
        .filter_map(|(_, value)| value.as_array().cloned())
        .flatten()
        .filter_map(|entry| entry.as_table().cloned())
        .filter_map(|entry| Some((entry.get("id")?.as_str()?.to_owned(), entry)))
        .collect())
}

pub fn catalog_problems(
    manifest_text: &str,
    catalog: &BTreeMap<String, toml::Table>,
) -> Vec<String> {
    let Ok(manifest) = toml::from_str::<toml::Table>(manifest_text) else {
        return Vec::new();
    };

    let Some(entry) = manifest
        .get("id")
        .and_then(toml::Value::as_str)
        .and_then(|id| catalog.get(id))
    else {
        return Vec::new();
    };

    CATALOG_FIELDS
        .iter()
        .filter(|field| manifest.get(**field) != entry.get(**field))
        .map(|field| format!("{field} differs from packages/catalog/index.toml"))
        .collect()
}

pub fn unprovided_apis(manifests: &[(String, toml::Table)]) -> Vec<String> {
    let provided: Vec<String> = manifests
        .iter()
        .flat_map(|(_, manifest)| apis::api_entries(manifest, "provides"))
        .collect();

    manifests
        .iter()
        .flat_map(|(path, manifest)| {
            let uses = apis::api_entries(manifest, "uses");
            apis::unmet_uses(&uses, provided.iter())
                .into_iter()
                .map(|spec| {
                    format!("{path}: uses {spec}, which no addon in packages/addons provides")
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn bundle_problems(folder: &Path) -> Vec<String> {
    let paths = match pack_paths(folder) {
        Ok(paths) => paths,
        Err(error) => return vec![error],
    };

    let files: Vec<&str> = paths.iter().map(String::as_str).collect();

    bundle::problems(&stem(folder), &files, &|relative| {
        std::fs::read_to_string(folder.join(relative)).ok()
    })
}

/// Why a shader addon would not draw, or must not.
pub fn shader_problems(source: &str, speed: f64) -> Vec<String> {
    astral_core::render::shader::problem(source)
        .or_else(|| crate::shader_flashes::problem(source, speed))
        .map(|reason| format!("{}: {reason}", bundle::SHADER_FILE))
        .into_iter()
        .collect()
}

/// How fast the shader in `folder` runs, by its manifest or that of the bundle it is a part of.
fn shader_speed(folder: &Path) -> f64 {
    let own = |folder: &Path| -> Option<f64> {
        let text = repo::read(&folder.join(bundle::MANIFEST)).ok()?;
        let speed = text.parse::<toml::Table>().ok()?.get("speed")?.clone();

        speed
            .as_float()
            .or_else(|| speed.as_integer().map(|speed| speed as f64))
    };

    own(folder).unwrap_or(1.0)
}

fn shader_folder(kind: AddonKind, folder: &Path) -> Option<PathBuf> {
    match kind {
        AddonKind::Bundle => Some(folder.join("shader")).filter(|part| part.is_dir()),
        AddonKind::Pack => folder
            .parent()
            .is_some_and(|parent| parent.ends_with("shaders"))
            .then(|| folder.to_owned()),
        _ => None,
    }
}

/// What type of addon without code a path holds: a theme's file, or the folder of a pack, shader or bundle.
pub fn kind_of(path: &Path) -> Option<AddonKind> {
    if path.is_file() {
        return path
            .extension()
            .is_some_and(|extension| extension == "toml")
            .then_some(AddonKind::Theme);
    }

    if path.join("main.lua").is_file() {
        return None;
    }

    if bundle::PARTS
        .iter()
        .any(|part| path.join(part.path).exists())
    {
        return Some(AddonKind::Bundle);
    }

    let manifest = repo::read(&path.join(bundle::MANIFEST)).ok()?;
    let is_plugin = toml::from_str::<toml::Table>(&manifest)
        .is_ok_and(|manifest| manifest.contains_key("main"));

    (!is_plugin).then_some(AddonKind::Pack)
}

/// Everything wrong with one addon without code, wherever its folder is.
pub fn addon_problems(kind: AddonKind, path: &Path) -> Result<Vec<String>, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    let manifest = match kind {
        AddonKind::Theme => path.clone(),
        _ => path.join(bundle::MANIFEST),
    };
    let mut problems = manifest_problems(kind, &stem(&path), &repo::read(&manifest)?);

    if kind == AddonKind::Bundle {
        problems.extend(bundle_problems(&path));
    }

    for folder in [path.clone(), path.join("shader")] {
        let shader = folder.join(bundle::SHADER_FILE);

        if shader.is_file() {
            problems.extend(shader_problems(
                &repo::read(&shader)?,
                shader_speed(&folder),
            ));
        }
    }

    Ok(problems)
}

/// Bundles that share an id with an addon published on its own, which would win over the bundle's part.
pub fn shared_bundle_ids(ids: &[(AddonKind, String)]) -> Vec<String> {
    ids.iter()
        .filter(|(kind, _)| *kind == AddonKind::Bundle)
        .filter(|(_, id)| {
            ids.iter()
                .any(|(kind, other)| *kind != AddonKind::Bundle && other == id)
        })
        .map(|(_, id)| format!("bundle \"{id}\" has the id of another addon"))
        .collect()
}

fn part_files(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();

    files::walk(path, &|_| false, &mut |file| {
        let Ok(inside) = file.strip_prefix(path) else {
            return;
        };
        let name = inside.to_string_lossy().into_owned();

        if !["signature", bundle::MANIFEST].contains(&name.as_str())
            && let Ok(contents) = std::fs::read(file)
        {
            found.insert(name, contents);
        }
    });

    found
}

fn theme_look(path: &Path) -> Option<toml::Table> {
    let mut theme: toml::Table = repo::read(path).ok()?.parse().ok()?;

    for field in ["id", "name", "version", "description", "authors"] {
        theme.remove(field);
    }

    Some(theme)
}

fn same_look(part: &Path, own: &Path) -> bool {
    if part.is_file() {
        theme_look(part) == theme_look(own)
    } else {
        part_files(part) == part_files(own)
    }
}

/// Parts of a bundle that its `includes` leaves out, or that differ from the addon it names for them.
fn include_problems(entry: &toml::Table, folder: &Path) -> Vec<String> {
    let includes: Vec<&str> = entry
        .get("includes")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .collect();

    bundle::PARTS
        .iter()
        .map(|part| (part.kind, folder.join(part.path)))
        .filter(|(_, path)| path.exists())
        .filter_map(|(kind, path)| {
            let Some(id) = includes
                .iter()
                .find_map(|key| key.strip_prefix(kind)?.strip_prefix('.'))
            else {
                return Some(format!(
                    "its {kind} is not listed in includes in {}",
                    repo::CATALOG
                ));
            };
            let file = if path.is_file() {
                format!("{id}.toml")
            } else {
                id.to_owned()
            };
            let own = repo::path(&["packages", "addons", &format!("{kind}s"), &file]);

            (!same_look(&path, &own)).then(|| format!("its {kind} differs from {kind} {id}"))
        })
        .collect()
}

pub fn check() -> Result<(), String> {
    let catalog = catalog_entries(&repo::read(&repo::path(&[repo::CATALOG]))?)?;
    let mut problems = Vec::new();
    let mut parsed = Vec::new();

    let addons = addons();
    let ids: Vec<(AddonKind, String)> = addons
        .iter()
        .map(|(kind, folder, _)| (*kind, folder.clone()))
        .collect();
    problems.extend(shared_bundle_ids(&ids));

    for (kind, folder, manifest) in addons {
        if kind == AddonKind::Bundle {
            let folder = manifest.with_file_name("");

            let listed = folder
                .file_name()
                .and_then(|id| catalog.get(id.to_str()?))
                .map(|entry| include_problems(entry, &folder))
                .unwrap_or_default();

            for problem in bundle_problems(&folder).into_iter().chain(listed) {
                problems.push(format!("{}: {problem}", repo::relative(&folder)));
            }
        }

        if let Some(folder) = shader_folder(kind, &manifest.with_file_name(""))
            && changes::touches(&[&format!("{}/", repo::relative(&folder)), "crates/"])
        {
            let source = repo::read(&folder.join(bundle::SHADER_FILE))?;

            for problem in shader_problems(&source, shader_speed(&folder)) {
                problems.push(format!("{}: {problem}", repo::relative(&folder)));
            }
        }

        let text = repo::read(&manifest)?;

        if let Ok(table) = toml::from_str::<toml::Table>(&text) {
            parsed.push((repo::relative(&manifest), table));
        }

        let found = manifest_problems(kind, &folder, &text)
            .into_iter()
            .chain(astral_core::lua::plugins::capability::manifest_problems(
                &text,
            ))
            .chain(catalog_problems(&text, &catalog));

        for problem in found {
            problems.push(format!("{}: {problem}", repo::relative(&manifest)));
        }
    }

    problems.extend(unprovided_apis(&parsed));

    problems::report("addon manifests", &problems)
}

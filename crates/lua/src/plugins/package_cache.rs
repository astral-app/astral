use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};

use super::dependency::Dependency;
use super::package::{ApiVersion, Limits, Module, Package};

const CACHE_FILE: &str = "packages.bin";
const MAX_ENTRIES: usize = 512;

static FILE: OnceLock<PathBuf> = OnceLock::new();
static ENTRIES: Mutex<Option<BTreeMap<String, Entry>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    signature: Vec<u8>,
    manifest: (u64, i128),
    parsed: Parsed,
}

#[derive(Clone, Deserialize, Serialize)]
struct Parsed {
    identifier: String,
    name: String,
    version: String,
    min_api_version: String,
    description: String,
    icon: String,
    icon_svg: String,
    main: String,
    authors: Vec<(String, String)>,
    permissions: Vec<String>,
    network_hosts: Vec<String>,
    #[serde(default)]
    storage_limit: Option<usize>,
    #[serde(default)]
    synced_storage: Vec<String>,
    modules: Vec<(String, String, u64)>,
    shared_modules: Vec<String>,
    depends: Vec<(String, Option<String>)>,
    library: bool,
    idle_start: bool,
    #[serde(default)]
    activate_on: Vec<String>,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    uses: Vec<String>,
    settings_schema: Option<String>,
    strings: BTreeMap<String, String>,
    fallback_strings: BTreeMap<String, String>,
    string_ids: Vec<String>,
    locale: String,
}

pub fn configure(state: &Path) {
    let _ = FILE.set(state.join(CACHE_FILE));
}

fn entries() -> MutexGuard<'static, Option<BTreeMap<String, Entry>>> {
    let mut guard = ENTRIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.is_none() {
        let loaded = FILE
            .get()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| postcard::from_bytes(&bytes).ok())
            .unwrap_or_default();
        *guard = Some(loaded);
    }

    guard
}

fn key(directory: &str, preferred: &[String], limits: Limits) -> String {
    format!(
        "{directory}\n{}\n{} {} {} {} {}",
        preferred.join(","),
        limits.source,
        limits.modules,
        limits.name_length,
        limits.icon_svg,
        limits.authors
    )
}

fn manifest_stamp(root: &Path) -> Option<(u64, i128)> {
    let metadata = fs::metadata(root.join("manifest.toml")).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as i128;

    Some((metadata.len(), modified))
}

fn snapshot(package: &Package, root: &Path) -> Option<Parsed> {
    let modules = package
        .modules
        .iter()
        .map(|(name, module)| {
            let relative = module.path().strip_prefix(root).ok()?.to_str()?.to_owned();

            Some((name.clone(), relative, module.size()))
        })
        .collect::<Option<Vec<_>>>()?;

    Some(Parsed {
        identifier: package.identifier.clone(),
        name: package.name.clone(),
        version: package.version.clone(),
        min_api_version: package.min_api_version.to_string(),
        description: package.description.clone(),
        icon: package.icon.clone(),
        icon_svg: package.icon_svg.clone(),
        main: package.main.clone(),
        authors: package.authors.clone(),
        permissions: package.permissions.clone(),
        network_hosts: package.network_hosts.clone(),
        storage_limit: package.storage_limit,
        synced_storage: package.synced_storage.clone(),
        modules,
        shared_modules: package.shared_modules.clone(),
        depends: package
            .depends
            .iter()
            .map(|dependency| {
                (
                    dependency.id.clone(),
                    dependency.range.as_ref().map(ToString::to_string),
                )
            })
            .collect(),
        library: package.library,
        idle_start: package.idle_start,
        activate_on: package.activate_on.clone(),
        provides: package.provides.clone(),
        uses: package.uses.clone(),
        settings_schema: package.settings_schema.as_ref().map(ToString::to_string),
        strings: package.strings.clone(),
        fallback_strings: package.fallback_strings.clone(),
        string_ids: package.string_ids.clone(),
        locale: package.locale.clone(),
    })
}

fn restore(parsed: Parsed, directory: &str, limits: Limits) -> Option<Package> {
    let root = Path::new(directory);
    let depends = parsed
        .depends
        .into_iter()
        .map(|(id, range)| Dependency::ranged(&id, range.as_deref()))
        .collect::<Option<Vec<_>>>()?;

    let settings_schema = match parsed.settings_schema {
        Some(text) => Some(serde_json::from_str(&text).ok()?),
        None => None,
    };

    Some(Package {
        identifier: parsed.identifier,
        name: parsed.name,
        version: parsed.version,
        min_api_version: ApiVersion::parse(&parsed.min_api_version)?,
        description: parsed.description,
        icon: parsed.icon,
        icon_svg: parsed.icon_svg,
        main: parsed.main,
        directory: directory.to_owned(),
        authors: parsed.authors,
        permissions: parsed.permissions,
        network_hosts: parsed.network_hosts,
        storage_limit: parsed.storage_limit,
        synced_storage: parsed.synced_storage,
        modules: parsed
            .modules
            .into_iter()
            .map(|(name, relative, size)| {
                (name, Module::new(root.join(relative), size, limits.modules))
            })
            .collect(),
        shared_modules: parsed.shared_modules,
        depends,
        library: parsed.library,
        idle_start: parsed.idle_start,
        activate_on: parsed.activate_on,
        provides: parsed.provides,
        uses: parsed.uses,
        settings_schema,
        strings: parsed.strings,
        fallback_strings: parsed.fallback_strings,
        string_ids: parsed.string_ids,
        locale: parsed.locale,
        ..Package::default()
    })
}

pub fn cached(directory: &str, preferred: &[String], limits: Limits) -> Option<Package> {
    let root = Path::new(directory);
    let signature = fs::read(root.join("signature")).ok()?;
    let manifest = manifest_stamp(root)?;
    let parsed = entries()
        .as_ref()?
        .get(&key(directory, preferred, limits))
        .filter(|entry| entry.signature == signature && entry.manifest == manifest)?
        .parsed
        .clone();

    restore(parsed, directory, limits)
}

pub fn remember(directory: &str, preferred: &[String], limits: Limits, package: &Package) {
    let root = Path::new(directory);

    let (Ok(signature), Some(manifest)) = (fs::read(root.join("signature")), manifest_stamp(root))
    else {
        return;
    };

    let Some(parsed) = snapshot(package, root) else {
        return;
    };

    let mut guard = entries();
    let known = guard.get_or_insert_with(BTreeMap::new);

    if known.len() >= MAX_ENTRIES {
        known.clear();
    }

    known.insert(
        key(directory, preferred, limits),
        Entry {
            signature,
            manifest,
            parsed,
        },
    );
    CHANGED.store(true, Ordering::Release);
}

pub fn save() {
    if !CHANGED.swap(false, Ordering::AcqRel) {
        return;
    }

    let Some(file) = FILE.get() else {
        return;
    };

    let guard = entries();

    let Some(bytes) = guard
        .as_ref()
        .and_then(|known| postcard::to_stdvec(known).ok())
    else {
        return;
    };

    drop(guard);
    let staging = file.with_extension("tmp");

    if fs::write(&staging, bytes).is_ok() {
        let _ = fs::rename(&staging, file);
    }
}

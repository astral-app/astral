use core::ffi::{c_char, c_int};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::support::bridge::{AstralRustString, bytes};
pub use crate::support::locale::{best_locale, fill_placeholders};
use crate::support::pseudo_locale::{PSEUDO_LOCALE, pseudo_localize};

const TABLE_LIMIT: usize = 1 << 20;
const MODULE_DEPTH: usize = 4;

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct ApiVersion {
    major: u16,
    minor: u16,
    patch: u16,
}

impl ApiVersion {
    pub const fn next_patch(self) -> Self {
        Self::new(self.major, self.minor, self.patch.saturating_add(1))
    }

    pub const fn next_feature(self) -> Self {
        Self::new(self.major, self.minor.saturating_add(1), 0)
    }

    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;

        (parts.next().is_none()).then_some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Copy)]
pub struct Limits {
    pub source: usize,
    pub modules: usize,
    pub name_length: usize,
    pub icon_svg: usize,
    pub authors: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            source: 256 << 10,
            modules: 1 << 20,
            name_length: 48,
            icon_svg: 16384,
            authors: 12,
        }
    }
}

fn read_bytecode(source: &Path, limit: usize) -> Vec<u8> {
    let platform = crate::platform_constants::current();

    read_limited(
        &crate::platform_constants::bytecode_file(source, platform),
        limit,
    )
    .or_else(|| read_limited(&source.with_extension("luac"), limit))
    .unwrap_or_default()
}

pub struct Module {
    path: PathBuf,
    size: u64,
    limit: usize,
    code: OnceLock<Option<(Vec<u8>, Vec<u8>)>>,
}

impl Module {
    pub(crate) fn new(path: PathBuf, size: u64, limit: usize) -> Self {
        Module {
            path,
            size,
            limit,
            code: OnceLock::new(),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn size(&self) -> u64 {
        self.size
    }

    pub fn code(&self) -> Option<(&[u8], &[u8])> {
        self.code
            .get_or_init(|| self.read())
            .as_ref()
            .map(|(source, bytecode)| (source.as_slice(), bytecode.as_slice()))
    }

    fn read(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let source = fs::read(&self.path)
            .ok()
            .filter(|source| source.len() as u64 == self.size)?;
        let bytecode = read_bytecode(&self.path, self.limit);

        Some((source, bytecode))
    }
}

#[derive(Default)]
pub struct Package {
    pub identifier: String,
    pub name: String,
    pub version: String,
    pub min_api_version: ApiVersion,
    pub description: String,
    pub icon: String,
    pub icon_svg: String,
    pub main: String,
    pub directory: String,
    pub source: Vec<u8>,
    pub main_bytecode: Vec<u8>,
    pub authors: Vec<(String, String)>,
    pub permissions: Vec<String>,
    pub network_hosts: Vec<String>,
    pub storage_limit: Option<usize>,
    pub modules: BTreeMap<String, Module>,
    pub shared_modules: Vec<String>,
    pub depends: Vec<super::dependency::Dependency>,
    pub library: bool,
    pub idle_start: bool,
    pub activate_on: Vec<String>,
    pub provides: Vec<String>,
    pub uses: Vec<String>,
    pub settings_schema: Option<Value>,
    pub strings: BTreeMap<String, String>,
    pub fallback_strings: BTreeMap<String, String>,
    pub string_ids: Vec<String>,
    pub locale: String,
}

pub fn valid_plugin_identifier(identifier: &str) -> bool {
    (3..=80).contains(&identifier.len())
        && !identifier.contains("..")
        && identifier.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-'
        })
}

fn read_limited(path: &Path, limit: usize) -> Option<Vec<u8>> {
    let size = fs::metadata(path).ok()?.len();

    if size > limit as u64 {
        return None;
    }

    fs::read(path).ok()
}

fn read_table(path: &Path) -> Option<toml::Table> {
    let text = String::from_utf8(read_limited(path, TABLE_LIMIT)?).ok()?;

    text.parse::<toml::Table>().ok()
}

const SETTING_ANNOTATION: &str = "@setting";

fn settings_schema(root: &Path, main: &str, limit: usize) -> Option<Value> {
    let declared = read_limited(&root.join("settings.toml"), limit)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| parse_settings_schema(&text))
        .and_then(|schema| schema.as_array().cloned())
        .unwrap_or_default();
    let annotated = read_limited(&root.join(main), limit)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|source| annotated_settings(&source).ok())
        .unwrap_or_default();
    let combined: Vec<Value> = declared
        .into_iter()
        .chain(
            annotated
                .iter()
                .filter_map(|entry| serde_json::to_value(entry).ok()),
        )
        .collect();

    (!combined.is_empty()).then_some(Value::Array(combined))
}

pub fn annotated_settings(source: &str) -> Result<Vec<toml::Value>, String> {
    let mut found = Vec::new();

    for (index, line) in source.lines().enumerate() {
        let Some(rest) = line.trim_start().strip_prefix("--") else {
            continue;
        };
        let Some(entry) = rest.trim_start().strip_prefix(SETTING_ANNOTATION) else {
            continue;
        };
        let table: toml::Table =
            format!("setting = {}", entry.trim())
                .parse()
                .map_err(|error| {
                    format!(
                        "line {}: @setting needs an inline table: {error}",
                        index + 1
                    )
                })?;
        let setting = table
            .get("setting")
            .filter(|setting| setting.is_table())
            .ok_or_else(|| format!("line {}: @setting needs an inline table", index + 1))?;
        found.push(setting.clone());
    }

    Ok(found)
}

pub fn parse_settings_schema(text: &str) -> Option<Value> {
    let table = text.parse::<toml::Table>().ok()?;
    let entries = table.get("setting")?.as_array()?;

    serde_json::to_value(entries).ok()
}

fn string_at(table: &toml::Table, key: &str, fallback: &str) -> String {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or(fallback)
        .to_owned()
}

fn minimum_api_version(manifest: &toml::Table) -> Option<ApiVersion> {
    match manifest.get("min_api_version") {
        None => Some(ApiVersion::default()),
        Some(value) => ApiVersion::parse(value.as_str()?),
    }
}

fn truncate_codepoints(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

pub const PLURAL_FALLBACK: &str = "other";

fn plural_forms(key: &str, forms: &toml::Table) -> Vec<(String, String)> {
    let mut strings: Vec<(String, String)> = forms
        .iter()
        .filter_map(|(category, value)| {
            value
                .as_str()
                .map(|text| (format!("{key}.{category}"), text.to_owned()))
        })
        .collect();

    if let Some(other) = forms.get(PLURAL_FALLBACK).and_then(toml::Value::as_str) {
        strings.push((key.to_owned(), other.to_owned()));
    }

    strings
}

fn load_strings(path: &Path) -> BTreeMap<String, String> {
    read_table(path)
        .map(|table| {
            table
                .into_iter()
                .flat_map(|(key, value)| match value {
                    toml::Value::String(text) => vec![(key, text)],
                    toml::Value::Table(forms) => plural_forms(&key, &forms),
                    _ => Vec::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub const STRING_ID_LOCALE: &str = "en-US";
/// From this version on, private text only goes to hosts the manifest names.
pub const PRIVATE_TEXT_API: ApiVersion = ApiVersion::new(0, 15, 0);
pub const STRING_ID_API: ApiVersion = ApiVersion::new(0, 2, 0);

pub fn string_ids(folder: &Path) -> Vec<String> {
    load_strings(&folder.join("i18n").join(format!("{STRING_ID_LOCALE}.toml")))
        .into_keys()
        .collect()
}

fn load_pseudo_translations(package: &mut Package, folder: &Path) {
    package.fallback_strings = load_strings(&folder.join(format!("{STRING_ID_LOCALE}.toml")));
    package.string_ids = package.fallback_strings.keys().cloned().collect();
    package.strings = package
        .fallback_strings
        .iter()
        .map(|(key, text)| (key.clone(), pseudo_localize(text)))
        .collect();
    package.locale = PSEUDO_LOCALE.to_owned();
}

fn load_translations(package: &mut Package, preferred: &[String]) {
    let folder = Path::new(&package.directory).join("i18n");

    if preferred
        .first()
        .is_some_and(|locale| locale == PSEUDO_LOCALE)
    {
        load_pseudo_translations(package, &folder);
        return;
    }
    let available: Vec<String> = fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();
    let english: Vec<String> = available
        .iter()
        .filter(|locale| locale.starts_with("en"))
        .cloned()
        .collect();

    if let Some(locale) = best_locale(&available, preferred) {
        package.strings = load_strings(&folder.join(format!("{locale}.toml")));
        package.locale = locale;
    }

    let fallback = if english.iter().any(|locale| locale == "en-US") {
        Some("en-US".to_owned())
    } else {
        best_locale(&english, preferred)
    };

    if let Some(fallback) = fallback {
        package.fallback_strings = load_strings(&folder.join(format!("{fallback}.toml")));

        if fallback == STRING_ID_LOCALE {
            package.string_ids = package.fallback_strings.keys().cloned().collect();
        }
    }
}

fn module_name(relative: &Path) -> String {
    relative
        .with_extension("")
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(".")
}

fn walk(directory: &Path, relative: &Path, depth: usize, files: &mut Vec<PathBuf>) -> bool {
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };

    for entry in entries {
        let Ok(entry) = entry else { return false };
        let name = PathBuf::from(entry.file_name());
        let child = relative.join(&name);

        if depth == 0 && name == Path::new("tests") {
            continue;
        }

        let Ok(kind) = entry.file_type() else {
            return false;
        };

        if kind.is_dir() {
            if depth < MODULE_DEPTH && !walk(&entry.path(), &child, depth + 1, files) {
                return false;
            }
        } else if fs::metadata(entry.path()).is_ok_and(|metadata| metadata.is_file())
            && depth <= MODULE_DEPTH
        {
            files.push(child);
        }
    }

    true
}

fn load_modules(package: &mut Package, limit: usize) -> bool {
    let root = PathBuf::from(&package.directory);
    let mut files = Vec::new();

    if !walk(&root, Path::new(""), 0, &mut files) {
        return false;
    }

    let mut total = 0;

    for relative in files {
        if relative
            .extension()
            .is_none_or(|extension| extension != "lua")
            || relative == Path::new(&package.main)
        {
            continue;
        }

        let path = root.join(&relative);

        let Ok(size) = fs::metadata(&path).map(|metadata| metadata.len()) else {
            return false;
        };

        total += size;

        if total > limit as u64 {
            return false;
        }

        package
            .modules
            .insert(module_name(&relative), Module::new(path, size, limit));
    }

    true
}

fn authors_of(manifest: &toml::Table, limit: usize) -> Vec<(String, String)> {
    let Some(list) = manifest.get("authors").and_then(toml::Value::as_array) else {
        return Vec::new();
    };

    list.iter()
        .filter_map(|author| match author {
            toml::Value::String(name) => Some((name.clone(), String::new())),
            toml::Value::Table(table) => table
                .get("name")
                .and_then(toml::Value::as_str)
                .map(|name| (name.to_owned(), string_at(table, "id", ""))),
            _ => None,
        })
        .take(limit)
        .collect()
}

pub const EVENT_ACTIVATION: &str = "event:";
pub const COMMAND_ACTIVATION: &str = "command:";
pub const SCREEN_ACTIVATION: &str = "screen:";

fn activation_trigger(entry: &str) -> Option<String> {
    let (prefix, value) = [EVENT_ACTIVATION, COMMAND_ACTIVATION, SCREEN_ACTIVATION]
        .into_iter()
        .find_map(|prefix| entry.strip_prefix(prefix).map(|value| (prefix, value)))?;
    let value = if prefix == COMMAND_ACTIVATION {
        value.trim_start_matches('/')
    } else {
        value
    };
    (!value.is_empty()).then(|| format!("{prefix}{value}"))
}

fn activation_events(manifest: &toml::Table) -> Vec<String> {
    manifest
        .get("activate_on")
        .and_then(toml::Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(toml::Value::as_str)
                .filter_map(activation_trigger)
                .collect()
        })
        .unwrap_or_default()
}

pub use astral_addon_rules::apis::{api_name, api_satisfies};

fn api_list(manifest: &toml::Table, section: &str) -> Vec<String> {
    astral_addon_rules::apis::api_entries(manifest, section)
        .into_iter()
        .filter(|spec| api_name(spec).is_some())
        .collect()
}

impl Package {
    pub fn activates_on(&self, prefix: &str, value: &str) -> bool {
        self.activate_on
            .iter()
            .any(|entry| entry.strip_prefix(prefix) == Some(value))
    }

    pub fn activation_values<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        self.activate_on
            .iter()
            .filter_map(move |entry| entry.strip_prefix(prefix))
    }
}

pub fn load(directory: &str, preferred: &[String], limits: Limits) -> Option<Package> {
    let mut package = match super::package_cache::cached(directory, preferred, limits) {
        Some(package) => package,
        None => {
            let package = parse(directory, preferred, limits)?;
            super::package_cache::remember(directory, preferred, limits, &package);
            package
        }
    };
    let main = Path::new(directory).join(&package.main);

    package.source = read_limited(&main, limits.source)?;
    package.main_bytecode = read_bytecode(&main, limits.source * 2);

    Some(package)
}

fn parse(directory: &str, preferred: &[String], limits: Limits) -> Option<Package> {
    let root = Path::new(directory);
    let manifest = read_table(&root.join("manifest.toml"))?;
    let min_api_version = minimum_api_version(&manifest)?;

    let mut package = Package {
        identifier: string_at(&manifest, "id", ""),
        name: string_at(&manifest, "name", ""),
        main: string_at(&manifest, "main", "main.lua"),
        min_api_version,
        ..Package::default()
    };

    if !valid_plugin_identifier(&package.identifier)
        || package.name.is_empty()
        || package.main.contains('/')
    {
        return None;
    }

    if !root.join(&package.main).is_file() {
        return None;
    }

    package.directory = directory.to_owned();
    package.name = truncate_codepoints(&package.name, limits.name_length);
    package.version = string_at(&manifest, "version", "");
    package.description = string_at(&manifest, "description", "");
    package.icon = string_at(&manifest, "icon", "");
    let icon_svg = string_at(&manifest, "iconSvg", "");

    if icon_svg.len() < limits.icon_svg {
        package.icon_svg = icon_svg;
    }

    package.authors = authors_of(&manifest, limits.authors);
    let mut permissions: Vec<String> = manifest
        .get("permissions")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    permissions.sort();
    permissions.dedup();
    package.permissions = permissions;
    package.network_hosts = network_hosts_of(&manifest);
    package.storage_limit = storage_limit_of(&manifest);
    package.shared_modules = manifest
        .get("shared_modules")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    package.depends = manifest
        .get("depends")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(super::dependency::Dependency::from_toml)
                .collect()
        })
        .unwrap_or_default();
    package.library = manifest.get("library").and_then(toml::Value::as_bool) == Some(true);
    package.idle_start = manifest.get("start").and_then(toml::Value::as_str) == Some("idle");
    package.activate_on = activation_events(&manifest);
    package.provides = api_list(&manifest, "provides");
    package.uses = api_list(&manifest, "uses");
    package.settings_schema = settings_schema(root, &package.main, limits.source);
    load_translations(&mut package, preferred);

    if !load_modules(&mut package, limits.modules) {
        return None;
    }

    Some(package)
}

pub fn storage_limit_of(manifest: &toml::Table) -> Option<usize> {
    let kilobytes = manifest.get("storage_kb")?.as_integer()?;
    usize::try_from(kilobytes)
        .ok()
        .filter(|kilobytes| *kilobytes > 0)
        .map(|kilobytes| kilobytes << 10)
}

fn header(package: &Package) -> Value {
    json!({
        "identifier": package.identifier,
        "name": package.name,
        "version": package.version,
        "minApiVersion": package.min_api_version.to_string(),
        "description": package.description,
        "icon": package.icon,
        "iconSvg": package.icon_svg,
        "main": package.main,
        "directory": package.directory,
        "authors": package.authors,
        "permissions": package.permissions,
        "networkHosts": package.network_hosts,
        "storageKb": package.storage_limit.map(|limit| limit >> 10),
        "locale": package.locale,
        "strings": package.strings,
        "fallbackStrings": package.fallback_strings,
    })
}

fn list_of(data: *const c_char, length: usize) -> Vec<String> {
    bytes(data, length)
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| String::from_utf8_lossy(entry).into_owned())
        .collect()
}

fn none() -> AstralRustString {
    AstralRustString {
        bytes: core::ptr::null_mut(),
        length: 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_package_load(
    directory: *const c_char,
    directory_length: usize,
    preferred: *const c_char,
    preferred_length: usize,
    source_limit: usize,
    modules_limit: usize,
) -> AstralRustString {
    let directory = String::from_utf8_lossy(bytes(directory, directory_length)).into_owned();

    let limits = Limits {
        source: source_limit,
        modules: modules_limit,
        ..Limits::default()
    };

    let Some(package) = load(&directory, &list_of(preferred, preferred_length), limits) else {
        return none();
    };

    let mut frames = vec![
        header(&package).to_string().into_bytes(),
        package.source.clone(),
        package.main_bytecode.clone(),
    ];

    for (name, module) in &package.modules {
        let (source, bytecode) = module.code().unwrap_or_default();
        frames.push(name.clone().into_bytes());
        frames.push(source.to_vec());
        frames.push(bytecode.to_vec());
    }

    AstralRustString::frames(&frames)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_best_locale(
    available: *const c_char,
    available_length: usize,
    preferred: *const c_char,
    preferred_length: usize,
) -> AstralRustString {
    best_locale(
        &list_of(available, available_length),
        &list_of(preferred, preferred_length),
    )
    .map_or_else(none, |locale| AstralRustString::new(locale.into_bytes()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_fill_placeholders(
    text: *const c_char,
    text_length: usize,
    values: *const c_char,
    values_length: usize,
) -> AstralRustString {
    let pairs: Vec<String> = list_of_frames(bytes(values, values_length));
    let values: Vec<(String, String)> = pairs
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[name, value]| (name.clone(), value.clone()))
        .collect();
    let text = String::from_utf8_lossy(bytes(text, text_length));

    AstralRustString::new(fill_placeholders(&text, &values).into_bytes())
}

fn list_of_frames(data: &[u8]) -> Vec<String> {
    let mut entries = Vec::new();
    let mut at = 0;

    while at + 4 <= data.len() {
        let length =
            u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        at += 4;

        if length > data.len() - at {
            break;
        }

        entries.push(String::from_utf8_lossy(&data[at..at + length]).into_owned());
        at += length;
    }

    entries
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_lua_valid_plugin_identifier(
    identifier: *const c_char,
    length: usize,
) -> c_int {
    c_int::from(valid_plugin_identifier(&String::from_utf8_lossy(bytes(
        identifier, length,
    ))))
}

const MAX_NETWORK_HOSTS: usize = 32;
const ANY_NETWORK_HOST: &str = "*";

fn valid_network_host(host: &str) -> bool {
    let name = host.strip_prefix("*.").unwrap_or(host);

    host == ANY_NETWORK_HOST
        || !name.is_empty()
            && name.len() <= 253
            && name.contains('.')
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
}

fn network_hosts_of(manifest: &toml::Table) -> Vec<String> {
    let mut hosts: Vec<String> = manifest
        .get("network_hosts")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_ascii_lowercase)
                .filter(|host| valid_network_host(host))
                .take(MAX_NETWORK_HOSTS)
                .collect()
        })
        .unwrap_or_default();
    hosts.sort();
    hosts.dedup();

    hosts
}

/// Whether a manifest's hosts leave the `network` permission unlimited: none listed, or `*`.
pub fn reaches_any_host<Host: AsRef<str>>(hosts: &[Host]) -> bool {
    hosts.is_empty() || hosts.iter().any(|host| host.as_ref() == ANY_NETWORK_HOST)
}

impl Package {
    /// Whether the manifest names this host, so users can see that private text may go there.
    pub fn lists_network_host(&self, host: &str) -> bool {
        !self.network_hosts.is_empty() && self.allows_network_host(host)
    }

    pub fn allows_network_host(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();

        reaches_any_host(&self.network_hosts)
            || self
                .network_hosts
                .iter()
                .any(|allowed| match allowed.strip_prefix("*.") {
                    Some(base) => host
                        .strip_suffix(base)
                        .is_some_and(|sub| sub.len() > 1 && sub.ends_with('.')),
                    None => host == *allowed,
                })
    }
}

use core::ffi::{c_char, c_int, c_void};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use arc_swap::ArcSwapOption;
use astral_addon_rules::bundle;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::plugins::listing_texts::{self, Update};
use crate::plugins::repositories::{Repository, trusted};
use crate::plugins::signatures::{signed_files, verify, verify_directory};
use crate::plugins::source_health::{self, Health};
use crate::settings::store::{AstralSettingsHandle, store as settings_store};
use crate::support::address::is_https;
use crate::support::bridge::{AstralRustString, bytes, path};
use crate::support::chunking;
use crate::support::crypto::{hex, sha256};
use crate::support::disk;
use crate::support::files::{read_text, resolve_inside, write_atomically};
use crate::support::log::{ERROR, log};
use crate::support::one_file;
use crate::support::toml_json;
use crate::support::value_cache;
use astral_lua::plugins::dependency::Dependency;

const CATALOG_LIMIT: usize = 512 << 10;
const PUBLISHED_CATALOG: &str = "https://astral.llc/catalog/index.toml";
const CATALOG_FOLDER: &str = "https://astral.llc/catalog/";
/// A copy of the catalog on another host, for networks that do not let astral.llc through.
const SECOND_FOLDER: &str = "https://raw.githubusercontent.com/astral-app/astral/catalog-copy/";
const SIGNATURE_LIMIT: usize = 512;
const RELEASE_LIMIT: usize = 4 << 10;
const PLUGIN_SIGNATURE_LIMIT: usize = 2 << 20;
const FILE_LIMIT: usize = 1 << 20;
const PLUGIN_LIMIT: usize = 2 << 20;
const PACK_LIMIT: usize = 16 << 20;
const DOWNLOAD_WORKERS: usize = 8;
const FILES_ONE_BY_ONE: usize = 3;
const KEPT_AHEAD: usize = 4;
const COUNTS_SECONDS: i64 = 30 * 60;
const CATALOG_POLL: Duration = Duration::from_millis(250);
pub const KIND_PLUGIN: c_int = 0;
pub const KIND_THEME: c_int = 1;
pub const KIND_ICON_PACK: c_int = 2;
pub const KIND_EMOJI_PACK: c_int = 3;
pub const KIND_FONT_PACK: c_int = 4;
pub const KIND_SOUND_PACK: c_int = 5;
pub const KIND_BUNDLE: c_int = 6;
pub const KIND_SHADER: c_int = 7;

pub type Fetch = unsafe fn(*mut c_void, *const c_char, usize, *mut AstralRustString) -> c_int;

pub type Installed = unsafe fn(*mut c_void, c_int, *const c_char, usize);
pub type Changed = unsafe fn(*mut c_void);
pub type Release = unsafe fn(*mut c_void);

static COUNTS_ASKED: AtomicI64 = AtomicI64::new(0);
static USE_SECOND_FOLDER: AtomicBool = AtomicBool::new(false);

struct Config {
    settings: usize,
    state: PathBuf,
    resources: PathBuf,
    key: Vec<u8>,
    fetch: Fetch,
    fetch_context: usize,
    installed: Option<Installed>,
    installed_context: usize,
}

struct Notify {
    call: Option<Changed>,
    context: usize,
    release: Option<Release>,
}

impl Notify {
    #[optimize(size)]
    fn changed(&self) {
        if let Some(call) = self.call {
            unsafe { call(self.context as *mut c_void) };
        }
    }
}

impl Drop for Notify {
    #[optimize(size)]
    fn drop(&mut self) {
        if let Some(release) = self.release {
            unsafe { release(self.context as *mut c_void) };
        }
    }
}

/// What the last install of a package is doing, or why it did not work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum InstallStatus {
    Installing { percent: Option<u8> },
    Failed { reason: String },
}

pub type InstallEnd = Box<dyn FnOnce(Option<String>) + Send>;

struct Catalog {
    loading: bool,
    state: &'static str,
    error: String,
    entries: Value,
    installs: HashMap<String, InstallStatus>,
    waiting: HashMap<String, Vec<InstallEnd>>,
}

static CONFIG: ArcSwapOption<Config> = ArcSwapOption::const_empty();
static CATALOG: Mutex<Option<Catalog>> = Mutex::new(None);

#[optimize(size)]
fn config() -> Option<Arc<Config>> {
    CONFIG.load_full()
}

#[optimize(size)]
fn unread_catalog() -> Catalog {
    Catalog {
        loading: false,
        state: "idle",
        error: String::new(),
        entries: Value::Object(Map::new()),
        installs: HashMap::new(),
        waiting: HashMap::new(),
    }
}

#[optimize(size)]
fn with_catalog<T>(work: impl FnOnce(&mut Catalog) -> T) -> T {
    let mut guard = CATALOG
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    work(guard.get_or_insert_with(unread_catalog))
}

#[optimize(size)]
pub fn package_url(package: &Value) -> Option<String> {
    let base = package.get("base").and_then(Value::as_str)?;

    if base.starts_with("https://") {
        return Some(base.to_owned());
    }

    resolve_against(PUBLISHED_CATALOG, base)
}

#[optimize(size)]
pub fn current_catalog() -> Value {
    with_catalog(|catalog| catalog.entries.clone())
}

#[optimize(size)]
fn catalog_loaded() -> bool {
    with_catalog(|catalog| {
        catalog
            .entries
            .as_object()
            .is_some_and(|entries| !entries.is_empty())
    })
}

/// Why the last catalog could not be downloaded, empty when it was.
#[optimize(size)]
pub fn error() -> String {
    with_catalog(|catalog| catalog.error.clone())
}

#[optimize(size)]
fn catalog_failed() -> bool {
    with_catalog(|catalog| !catalog.loading && catalog.state == "failed")
}

/// Waits for the first catalog load to end, and says whether there is a catalog.
#[optimize(size)]
pub fn wait_for_catalog(limit: Duration) -> bool {
    let started = Instant::now();

    while !catalog_loaded() && !catalog_failed() && started.elapsed() < limit {
        std::thread::sleep(CATALOG_POLL);
    }

    catalog_loaded()
}

#[optimize(size)]
pub fn valid_package_identifier(identifier: &str) -> bool {
    !identifier.is_empty()
        && identifier.len() <= 128
        && !identifier.contains("..")
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[optimize(size)]
pub fn valid_plugin_identifier(identifier: &str) -> bool {
    (3..=80).contains(&identifier.len())
        && !identifier.contains("..")
        && identifier.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-')
        })
}

#[optimize(size)]
fn safe_relative(relative: &str) -> bool {
    !relative.is_empty()
        && relative.len() <= 512
        && !relative.contains(['\\', '\0'])
        && relative
            .strip_suffix('/')
            .unwrap_or(relative)
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

struct SignedPackage {
    key: Vec<u8>,
    identifier: String,
    base: String,
    signature: Vec<u8>,
    files: Vec<(String, String)>,
    whole: Whole,
}

type Whole = BTreeMap<String, Vec<u8>>;

#[derive(Debug, PartialEq, Eq)]
pub struct Published {
    pub version: String,
    pub daily: String,
}

impl Published {
    #[optimize(size)]
    pub fn from_release(release: &Value) -> Option<Self> {
        let text = |key: &str| release[key].as_str().unwrap_or_default().to_owned();
        let version = text("version");

        (!version.is_empty()).then(|| Self {
            version,
            daily: text("daily"),
        })
    }

    #[optimize(size)]
    pub fn from_cache(text: &str) -> Option<Self> {
        let mut lines = text.lines().map(|line| line.trim().to_owned());
        let version = lines.next().filter(|version| !version.is_empty())?;

        Some(Self {
            version,
            daily: lines.next().unwrap_or_default(),
        })
    }

    #[optimize(size)]
    pub fn to_cache(&self) -> String {
        format!("{}\n{}\n", self.version, self.daily)
    }
}

#[optimize(size)]
fn with_published(mut catalog: Value, published: Option<Published>) -> Value {
    if let Some(published) = published
        && let Some(astral) = catalog.get_mut("astral").and_then(Value::as_object_mut)
    {
        astral.insert("published".into(), Value::String(published.version));
        astral.insert("daily".into(), Value::String(published.daily));
    }

    catalog
}

impl Config {
    #[optimize(size)]
    fn catalog_url(&self) -> String {
        unsafe { settings_store(self.settings as *const AstralSettingsHandle) }
            .and_then(|mut store| store.get_string("astral", "catalog"))
            .unwrap_or_else(|| PUBLISHED_CATALOG.to_owned())
    }

    #[optimize(size)]
    fn bundled_catalog(&self) -> Option<Value> {
        let bundled = self.resources.join("catalog/index.toml");
        self.verified_file(
            &bundled,
            &bundled.with_extension("toml.sig"),
            &self.state.join("catalog").join("bundled.bin"),
        )
    }

    #[optimize(size)]
    fn fetch_content(&self, url: &str, maximum: usize) -> Result<Vec<u8>, String> {
        if let Some(file) = url.strip_prefix("file://") {
            let contents = std::fs::metadata(file)
                .ok()
                .filter(|metadata| metadata.len() <= maximum as u64)
                .and_then(|_| read_text(Path::new(file)))
                .filter(|contents| contents.len() <= maximum);
            return contents.ok_or_else(|| format!("could not read {file}"));
        }

        if !url.starts_with("https://") {
            return Err("downloads must use https".to_owned());
        }

        if !is_https(url) {
            return Err("invalid https URL".to_owned());
        }

        let url = &reachable_address(url, USE_SECOND_FOLDER.load(Ordering::Relaxed));
        let mut body = AstralRustString {
            bytes: core::ptr::null_mut(),
            length: 0,
        };

        let status = unsafe {
            (self.fetch)(
                self.fetch_context as *mut c_void,
                url.as_ptr().cast(),
                url.len(),
                &mut body,
            )
        };

        let data = bytes(body.bytes.cast(), body.length).to_vec();
        unsafe { crate::support::bridge::astral_rust_string_free(body) };

        match i64::from(status) {
            crate::network::status::OK if data.len() > maximum => {
                Err("download too large".to_owned())
            }
            crate::network::status::OK => Ok(data),
            0 => Err("request failed".to_owned()),
            status => Err(format!("HTTP {status}")),
        }
    }

    #[optimize(size)]
    fn resolve_reference(&self, reference: &str) -> Option<String> {
        resolve_against(&self.catalog_url(), reference)
    }

    fn pack_origin(&self, base: &str) -> Option<String> {
        self.resolve_reference(base)
            .map(|origin| {
                if origin.ends_with('/') {
                    origin
                } else {
                    format!("{origin}/")
                }
            })
            .filter(|origin| super::packs::served_origin(origin))
    }

    fn repoint_emoji_pack(&self, folder: &str, entry: &Value) -> bool {
        let (Some(identifier), Some(base), Some(version)) = (
            entry.get("id").and_then(Value::as_str),
            entry.get("base").and_then(Value::as_str),
            entry.get("version").and_then(Value::as_str),
        ) else {
            return false;
        };

        if !valid_package_identifier(identifier) {
            return false;
        }

        let installed = self.state.join(folder).join(identifier);
        let same_version = read_text(&installed.join("manifest.toml"))
            .and_then(|text| String::from_utf8(text).ok())
            .and_then(|text| toml_json::parse(&text))
            .is_some_and(|manifest| {
                manifest.get("version").and_then(Value::as_str) == Some(version)
            });
        let origin_file = installed.join(super::packs::ORIGIN_FILE);
        let current = read_text(&origin_file).and_then(|text| String::from_utf8(text).ok());

        let (true, Some(current), Some(origin)) = (same_version, current, self.pack_origin(base))
        else {
            return false;
        };

        current.trim() != origin && write_atomically(&origin_file, origin.as_bytes())
    }

    fn repoint_emoji_packs(&self, catalog: &Value) -> bool {
        ["emoji-packs", bundle::FOLDER]
            .into_iter()
            .flat_map(|folder| {
                catalog[folder]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(move |entry| (folder, entry))
            })
            .fold(false, |moved, (folder, entry)| {
                self.repoint_emoji_pack(folder, entry) | moved
            })
    }
}

/// Where to ask for a file of astral's catalog; other addresses stay as they are.
pub fn reachable_address(url: &str, use_second_folder: bool) -> String {
    url.strip_prefix(CATALOG_FOLDER)
        .filter(|_| use_second_folder)
        .map_or_else(|| url.to_owned(), |file| format!("{SECOND_FOLDER}{file}"))
}

#[optimize(size)]
pub fn release_url(catalog_url: &str) -> Option<String> {
    let rest = catalog_url.strip_prefix("https://")?;
    let authority = rest
        .split('/')
        .next()
        .filter(|authority| !authority.is_empty())?;
    let origin = format!("https://{authority}");
    is_https(&origin).then(|| format!("{origin}/release.json"))
}

#[optimize(size)]
fn resolve_against(source: &str, reference: &str) -> Option<String> {
    {
        if reference.is_empty() || reference.len() > 4096 || reference.contains(['\\', '\0']) {
            return None;
        }

        if reference.contains("://") {
            return Some(reference.to_owned());
        }

        if !safe_relative(reference) {
            return None;
        }

        if let Some(file) = source.strip_prefix("file://") {
            let parent = Path::new(file).parent().unwrap_or(Path::new("/"));
            let resolved = parent.join(reference);

            if resolved
                .components()
                .any(|part| part == Component::ParentDir)
            {
                return None;
            }

            return Some(format!("file://{}", resolved.display()));
        }

        if !is_https(source) {
            return None;
        }

        let directory = match source.rfind('/') {
            Some(slash) if slash >= 8 => &source[..=slash],
            _ => return Some(format!("{source}/{reference}")),
        };

        Some(format!("{directory}{reference}"))
    }
}

impl Config {
    #[optimize(size)]
    fn fetch_package_path(
        &self,
        base: &str,
        relative: &str,
        maximum: usize,
    ) -> Result<Vec<u8>, String> {
        let mut url = self
            .resolve_reference(base)
            .ok_or_else(|| "invalid package URL".to_owned())?;

        if !relative.is_empty() {
            if !url.ends_with('/') {
                url.push('/');
            }

            url.push_str(relative);
        }

        self.fetch_preferring_compressed(&url, maximum, || {
            with_catalog(|catalog| catalog.entries.clone())
        })
    }

    #[optimize(size)]
    fn fetch_preferring_compressed(
        &self,
        url: &str,
        maximum: usize,
        catalog: impl FnOnce() -> Value,
    ) -> Result<Vec<u8>, String> {
        let compressed = super::dictionary::bundled(&self.resources)
            .filter(|dictionary| dictionary.advertised_by(&catalog()))
            .and_then(|dictionary| {
                let data = self
                    .fetch_content(&format!("{url}{}", super::dictionary::EXTENSION), maximum)
                    .ok()?;
                dictionary.decompress(&data, maximum)
            });

        match compressed {
            Some(contents) => Ok(contents),
            None => self.fetch_content(url, maximum),
        }
    }

    #[optimize(size)]
    fn parse_verified(&self, key: &[u8], contents: &[u8], signature: &[u8]) -> Option<Value> {
        if !verify(key, contents, signature) {
            return None;
        }

        catalog_value(contents)
    }

    #[optimize(size)]
    fn verified_file(&self, index: &Path, sig: &Path, cache: &Path) -> Option<Value> {
        let contents = read_text(index)?;

        if !verify(&self.key, &contents, &read_text(sig)?) {
            return None;
        }

        let source = sha256(&contents);

        if let Some(cached) = std::fs::read(cache)
            .ok()
            .and_then(|bytes| value_cache::decode(source, &bytes))
        {
            return Some(cached);
        }

        let parsed = catalog_value(&contents)?;
        write_atomically(cache, &value_cache::encode(source, &parsed));
        Some(parsed)
    }
}

#[optimize(size)]
fn installed_file(installed: &Path, relative: &str) -> Option<Vec<u8>> {
    let root = installed.to_string_lossy();
    let resolved = resolve_inside(root.as_bytes(), relative.as_bytes())?;
    let file = path(resolved.as_ptr().cast(), resolved.len()).to_path_buf();
    let size = std::fs::metadata(&file).ok()?.len();

    if size > FILE_LIMIT as u64 {
        return None;
    }

    std::fs::read(&file).ok()
}

struct PackageStage<'a> {
    identifier: &'a str,
    base: &'a str,
    staging: &'a Path,
    installed: &'a Path,
    parts: fn(&str) -> usize,
    totals: [AtomicUsize; bundle::PARTS.len() + 1],
    limit: usize,
    whole: &'a Whole,
    flushes_later: bool,
}

impl PackageStage<'_> {
    /// Counts a file towards its part of the package, and says whether that part still fits.
    #[optimize(size)]
    fn fits(&self, relative: &str, size: usize) -> bool {
        let total = &self.totals[(self.parts)(relative)];

        total.fetch_add(size, Ordering::Relaxed) + size <= self.limit
    }
}

type Ahead = VecDeque<(String, Arc<OnceLock<Whole>>)>;

#[optimize(size)]
fn with_ahead<T>(work: impl FnOnce(&mut Ahead) -> T) -> T {
    static AHEAD: Mutex<Ahead> = Mutex::new(VecDeque::new());

    work(
        &mut AHEAD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

#[optimize(size)]
fn ahead_key(package: &Value) -> String {
    ["repository", "base", "version"]
        .map(|field| package.get(field).and_then(Value::as_str).unwrap_or(""))
        .join("\n")
}

/// Downloads a plugin whose page is open, so that installing it has nothing left to wait for.
#[optimize(size)]
pub fn fetch_ahead(package: &Value) {
    let Some(config) = config() else { return };
    let key = ahead_key(package);
    let slot = Arc::new(OnceLock::new());

    let is_new = with_ahead(|ahead| {
        if ahead.iter().any(|(known, _)| *known == key) {
            return false;
        }

        if ahead.len() >= KEPT_AHEAD {
            ahead.pop_front();
        }

        ahead.push_back((key, Arc::clone(&slot)));
        true
    });

    if is_new && !cfg!(target_os = "wasi") {
        let package = package.clone();
        crate::support::executor::spawn(move || {
            slot.get_or_init(|| config.fetch_whole(&package));
        });
    }
}

#[optimize(size)]
fn whole_package(_: &str) -> usize {
    0
}

#[optimize(size)]
fn part_index(relative: &str) -> usize {
    bundle::PARTS
        .iter()
        .position(|part| relative.starts_with(part.path))
        .map_or(0, |index| index + 1)
}

#[optimize(size)]
pub fn catalog_sequence(catalog: &Value) -> u64 {
    catalog
        .pointer("/astral/sequence")
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

/// The Discord build a stop list entry can name.
#[derive(Clone, Copy)]
pub enum DiscordBuild<'a> {
    PhoenixImage(&'a str),
    AndroidVersionCode(i64),
}

impl DiscordBuild<'_> {
    fn is_named_by(self, entry: &Value) -> bool {
        match self {
            Self::PhoenixImage(image) => entry
                .as_str()
                .or_else(|| entry.get("phoenix").and_then(Value::as_str))
                .is_some_and(|named| !image.is_empty() && named.eq_ignore_ascii_case(image)),
            Self::AndroidVersionCode(code) => {
                entry.get("android").and_then(Value::as_i64) == Some(code)
            }
        }
    }
}

/// Why the newest of these catalogs tells astral to leave this Discord build alone.
#[optimize(size)]
pub fn stop_reason(
    catalogs: impl IntoIterator<Item = Value>,
    build: DiscordBuild,
) -> Option<String> {
    let newest = catalogs.into_iter().max_by_key(catalog_sequence)?;
    let entry = newest
        .pointer("/compatibility/passive")?
        .as_array()?
        .iter()
        .find(|entry| build.is_named_by(entry))?;

    let reason = entry
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
        .unwrap_or("listed as passive in the catalog");

    Some(reason.to_owned())
}

fn catalog_value(contents: &[u8]) -> Option<Value> {
    let parsed = toml_json::parse(std::str::from_utf8(contents).ok()?)?;

    let section = |name: &str| {
        parsed
            .get(name)
            .filter(|value| value.is_object())
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()))
    };

    let entries = |name: &str| {
        let mut listed = Value::Array(
            parsed
                .get(name)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|entry| {
                    ["id", "name", "base"]
                        .iter()
                        .all(|field| entry.get(field).is_some_and(Value::is_string))
                })
                .cloned()
                .collect(),
        );
        super::compatible::mark_withdrawn(&mut listed, &parsed);
        listed
    };

    let mut result = Map::new();
    result.insert("astral".into(), section("astral"));
    result.insert("compatibility".into(), section("compatibility"));
    result.insert("plugins".into(), entries("plugins"));
    result.insert("themes".into(), entries("themes"));
    result.insert("icon-packs".into(), entries("icon-packs"));
    result.insert("emoji-packs".into(), entries("emoji-packs"));
    result.insert("font-packs".into(), entries("font-packs"));
    result.insert("sound-packs".into(), entries("sound-packs"));
    result.insert("shaders".into(), entries("shaders"));
    result.insert(bundle::FOLDER.into(), entries(bundle::FOLDER));
    result.insert("revoked".into(), super::revocations::entries(&parsed));
    Some(Value::Object(result))
}

impl Config {
    #[optimize(size)]
    fn cache(&self) -> (PathBuf, PathBuf) {
        let directory = self.state.join("catalog");
        (
            directory.join("index.toml"),
            directory.join("index.toml.sig"),
        )
    }

    #[optimize(size)]
    fn published_cache(&self) -> PathBuf {
        self.state.join("catalog").join("published.txt")
    }

    #[optimize(size)]
    fn download_catalog(&self, url: &str) -> Result<Value, String> {
        let catalog = self.download_from_either_folder(url)?;
        let published = self.published_release(url);

        if let Some(published) = &published {
            write_atomically(&self.published_cache(), published.to_cache().as_bytes());
        }

        Ok(with_published(catalog, published))
    }

    /// Asks the second host when the first has no catalog with astral's signature, and keeps to whichever had one.
    #[optimize(size)]
    fn download_from_either_folder(&self, url: &str) -> Result<Value, String> {
        USE_SECOND_FOLDER.store(false, Ordering::Relaxed);
        let first = self.download_signed_catalog(url, &self.key, self.cache());

        let Err(failure) = first else { return first };

        if url != PUBLISHED_CATALOG {
            return Err(failure);
        }

        USE_SECOND_FOLDER.store(true, Ordering::Relaxed);

        self.download_signed_catalog(url, &self.key, self.cache())
            .map_err(|_| {
                USE_SECOND_FOLDER.store(false, Ordering::Relaxed);
                failure
            })
    }

    #[optimize(size)]
    fn cached_published(&self) -> Option<Published> {
        read_text(&self.published_cache())
            .and_then(|text| Published::from_cache(&String::from_utf8_lossy(&text)))
    }

    #[optimize(size)]
    fn published_release(&self, catalog_url: &str) -> Option<Published> {
        let url = release_url(catalog_url)?;
        let contents = self.fetch_content(&url, RELEASE_LIMIT).ok()?;
        let release: Value = serde_json::from_slice(&contents).ok()?;

        Published::from_release(&release)
    }

    #[optimize(size)]
    fn download_signed_catalog(
        &self,
        url: &str,
        key: &[u8],
        (index, sig): (PathBuf, PathBuf),
    ) -> Result<Value, String> {
        let contents = self.fetch_preferring_compressed(url, CATALOG_LIMIT, || {
            self.bundled_catalog().unwrap_or_default()
        })?;
        let signature = self.fetch_content(&format!("{url}.sig"), SIGNATURE_LIMIT)?;
        let catalog = self
            .parse_verified(key, &contents, &signature)
            .ok_or_else(|| "catalog signature or TOML is invalid".to_owned())?;
        let accepted = index.with_extension("sequence");
        let sequence = catalog_sequence(&catalog);
        let highest = read_text(&accepted)
            .and_then(|text| String::from_utf8_lossy(&text).trim().parse::<u64>().ok())
            .unwrap_or(0);

        if sequence < highest {
            return Err(format!(
                "catalog {sequence} is older than catalog {highest}, already accepted"
            ));
        }

        if url.starts_with("https://") {
            let _ = disk::create_dir_all(index.parent().unwrap_or(Path::new("/")));
            write_atomically(&index, &contents);
            write_atomically(&sig, &signature);
            write_atomically(&accepted, sequence.to_string().as_bytes());
        }

        Ok(catalog)
    }

    #[optimize(size)]
    fn cached_catalog(&self) -> Option<Value> {
        let (index, sig) = self.cache();
        let catalog = self.verified_file(&index, &sig, &index.with_extension("bin"))?;
        Some(with_published(catalog, self.cached_published()))
    }

    #[optimize(size)]
    fn repository_folder(&self, repository: &Repository) -> PathBuf {
        self.state
            .join("catalog")
            .join("repositories")
            .join(repository.folder())
    }

    #[optimize(size)]
    fn repository_catalog(&self, repository: &Repository, online: bool) -> Option<Value> {
        let folder = self.repository_folder(repository);
        let cache = (folder.join("index.toml"), folder.join("index.toml.sig"));
        let downloaded =
            self.download_signed_catalog(&repository.url, repository.key.as_bytes(), cache.clone());

        if let Err(failure) = &downloaded {
            log(
                ERROR,
                "marketplace",
                &format!("Failed to load repository {}: {failure}", repository.url),
            );
        }

        match &downloaded {
            Ok(_) => source_health::loaded(&folder, crate::support::bridge::epoch_ms() / 1000),
            Err(failure) if online => source_health::failed(&folder, failure),
            Err(_) => {}
        }

        downloaded.ok().or_else(|| {
            self.parse_verified(
                repository.key.as_bytes(),
                &read_text(&cache.0)?,
                &read_text(&cache.1)?,
            )
        })
    }

    #[optimize(size)]
    fn fetch_listing_texts(
        &self,
        source: &str,
        file: &str,
        catalog: &Value,
    ) -> Result<Vec<u8>, String> {
        let url = resolve_against(source, file).ok_or_else(|| "invalid catalog URL".to_owned())?;

        self.fetch_preferring_compressed(&url, listing_texts::LIMIT, || catalog.clone())
    }

    #[optimize(size)]
    fn package_key(&self, package: &Value) -> Result<Vec<u8>, String> {
        let Some(url) = package.get("repository").and_then(Value::as_str) else {
            return Ok(self.key.clone());
        };

        trusted()
            .into_iter()
            .find(|repository| repository.url == url)
            .map(|repository| repository.key.into_bytes())
            .ok_or_else(|| "the package's repository is no longer trusted".to_owned())
    }

    #[optimize(size)]
    fn stop_list_reason(&self, build: DiscordBuild) -> Option<String> {
        let catalogs = [self.bundled_catalog(), self.cached_catalog()];

        stop_reason(catalogs.into_iter().flatten(), build)
    }

    #[optimize(size)]
    fn install_theme(&self, package: &Value) -> Result<(), String> {
        let identifier = package.get("id").and_then(Value::as_str).unwrap_or("");
        let base = package.get("base").and_then(Value::as_str).unwrap_or("");

        if !valid_package_identifier(identifier) || base.is_empty() {
            return Err("invalid theme package".to_owned());
        }

        let directory = self.state.join("themes");
        let file = directory.join(format!("{identifier}.toml"));
        let addon = super::signers::addon_name("themes", identifier);
        let signer = key_text(&self.package_key(package)?);
        refuse_takeover(package, &addon, &signer, &file)?;
        let contents = self.fetch_package_path(base, "", FILE_LIMIT)?;
        let signed_digest = package.get("sha256").and_then(Value::as_str);

        if signed_digest.is_some_and(|digest| digest != hex(&sha256(&contents))) {
            return Err("theme does not match its signature".to_owned());
        }

        if signed_digest.is_none() && USE_SECOND_FOLDER.load(Ordering::Relaxed) {
            return Err("the catalog has no signature for this theme".to_owned());
        }

        let theme = std::str::from_utf8(&contents)
            .ok()
            .and_then(toml_json::parse);
        let matches = theme.as_ref().is_some_and(|theme| {
            theme.get("id").and_then(Value::as_str) == Some(identifier)
                && theme.get("colors").is_some_and(Value::is_object)
        });

        if !matches {
            return Err("theme does not match the catalog".to_owned());
        }

        let _ = disk::create_dir_all(&directory);
        super::install_progress::commit(identifier)?;

        if !write_atomically(&file, &contents) {
            return Err("could not write theme".to_owned());
        }

        super::signers::record(&addon, &signer);

        Ok(())
    }

    #[optimize(size)]
    fn stage_files(
        &self,
        stage: &PackageStage,
        signature: &[u8],
        files: &[(String, String)],
    ) -> Result<(), String> {
        disk::create_dir_all(stage.staging)
            .map_err(|_| "could not prepare package files".to_owned())?;

        if !write_atomically(&stage.staging.join("signature"), signature) {
            return Err("could not prepare package files".to_owned());
        }

        let next = AtomicUsize::new(0);
        let failure: Mutex<Option<String>> = Mutex::new(None);
        super::install_progress::expect(stage.identifier, files.len());
        let running = super::install_progress::running();

        if cfg!(target_os = "wasi") {
            return files.iter().try_for_each(|(relative, digest)| {
                super::install_progress::check(&running)?;
                self.stage_file(stage, relative, digest)?;
                super::install_progress::advance(stage.identifier);
                Ok(())
            });
        }

        std::thread::scope(|scope| {
            for _ in 0..DOWNLOAD_WORKERS.min(files.len()) {
                scope.spawn(|| {
                    while let Some((relative, digest)) =
                        files.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        let mut failed = failure
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());

                        if failed.is_some() {
                            return;
                        }

                        drop(failed);

                        let staged = super::install_progress::check(&running)
                            .and_then(|()| self.stage_file(stage, relative, digest));

                        if let Err(error) = staged {
                            failed = failure
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            *failed = Some(error);
                            return;
                        }

                        super::install_progress::advance(stage.identifier);
                    }
                });
            }
        });
        failure
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .map_or(Ok(()), Err)
    }

    #[optimize(size)]
    fn fetch_chunk(&self, base: &str, digest: &str, length: usize) -> Option<Vec<u8>> {
        let relative = format!("{}/{digest}", chunking::CHUNK_FOLDER);
        self.fetch_package_path(base, &relative, chunking::MAX_CHUNK)
            .ok()
            .filter(|chunk| chunk.len() == length && hex(&sha256(chunk)) == digest)
    }

    #[optimize(size)]
    fn assemble_from_chunks(&self, base: &str, relative: &str, previous: &[u8]) -> Option<Vec<u8>> {
        let listing = self
            .fetch_package_path(
                base,
                &format!("{relative}{}", chunking::INDEX_EXTENSION),
                FILE_LIMIT,
            )
            .ok()?;
        let listed = chunking::parse_index(std::str::from_utf8(&listing).ok()?)?;
        let reusable: HashMap<String, &[u8]> = chunking::chunks(previous)
            .into_iter()
            .map(|chunk| (chunk.digest, &previous[chunk.range]))
            .collect();
        let mut contents = Vec::new();

        for (digest, length) in listed {
            match reusable.get(&digest) {
                Some(bytes) if bytes.len() == length => contents.extend_from_slice(bytes),
                _ => contents.extend(self.fetch_chunk(base, &digest, length)?),
            }

            if contents.len() > FILE_LIMIT {
                return None;
            }
        }

        Some(contents)
    }

    #[optimize(size)]
    fn download_file(
        &self,
        stage: &PackageStage,
        relative: &str,
        digest: &str,
    ) -> Result<Vec<u8>, String> {
        let previous = installed_file(stage.installed, relative);

        if let Some(previous) = previous.as_deref() {
            if hex(&sha256(previous)) == digest {
                return Ok(previous.to_vec());
            }

            if let Some(assembled) = self
                .assemble_from_chunks(stage.base, relative, previous)
                .filter(|assembled| hex(&sha256(assembled)) == digest)
            {
                return Ok(assembled);
            }
        }

        self.fetch_package_path(stage.base, relative, FILE_LIMIT)
    }

    #[optimize(size)]
    fn stage_file(&self, stage: &PackageStage, relative: &str, digest: &str) -> Result<(), String> {
        let staging_text = stage.staging.to_string_lossy();
        let destination = resolve_inside(staging_text.as_bytes(), relative.as_bytes())
            .ok_or_else(|| "could not write package files".to_owned())?;
        let destination = path(destination.as_ptr().cast(), destination.len()).to_path_buf();
        let store = super::store::root_beside(stage.installed.parent().unwrap_or(stage.installed));

        if super::store::has(&store, digest)
            && super::store::link_into(&store, digest, &destination)
        {
            let size =
                std::fs::metadata(&destination).map_or(0, |metadata| metadata.len() as usize);

            if !stage.fits(relative, size) {
                return Err("package download exceeds the size limit".to_owned());
            }

            return Ok(());
        }

        let contents = match stage.whole.get(relative) {
            Some(contents) if hex(&sha256(contents)) == digest => contents.clone(),
            _ => self.download_file(stage, relative, digest)?,
        };

        if !stage.fits(relative, contents.len()) {
            return Err("package download exceeds the size limit".to_owned());
        }

        if hex(&sha256(&contents)) != digest {
            return Err("downloaded files do not match their signature".to_owned());
        }

        let put = if stage.flushes_later {
            super::store::put_unflushed
        } else {
            super::store::put
        };
        let stored = put(&store, &contents)
            .is_some_and(|stored| super::store::link_into(&store, &stored, &destination));
        let written = stored
            || destination
                .parent()
                .is_some_and(|parent| disk::create_dir_all(parent).is_ok())
                && write_atomically(&destination, &contents);

        if !written {
            return Err("could not write package files".to_owned());
        }

        Ok(())
    }

    #[optimize(size)]
    fn fetch_whole(&self, package: &Value) -> Whole {
        let base = package.get("base").and_then(Value::as_str).unwrap_or("");

        self.fetch_package_path(base, one_file::NAME, PACK_LIMIT)
            .ok()
            .and_then(|packed| one_file::unpack(&packed))
            .unwrap_or_default()
    }

    #[optimize(size)]
    fn take_whole(&self, package: &Value) -> Whole {
        let ahead = with_ahead(|ahead| {
            let key = ahead_key(package);
            let at = ahead.iter().position(|(known, _)| *known == key)?;
            ahead.remove(at)
        });

        ahead
            .map(|(_, slot)| slot.get_or_init(|| self.fetch_whole(package)).clone())
            .filter(|whole| !whole.is_empty())
            .unwrap_or_else(|| self.fetch_whole(package))
    }

    #[optimize(size)]
    fn misses_many(root: &Path, identifier: &str, files: &[(String, String)]) -> bool {
        let installed = root.join(identifier);
        let store = super::store::root_beside(root);

        files
            .iter()
            .filter(|(relative, digest)| {
                !super::store::has(&store, digest)
                    && installed_file(&installed, relative)
                        .is_none_or(|contents| hex(&sha256(&contents)) != *digest)
            })
            .nth(FILES_ONE_BY_ONE)
            .is_some()
    }

    #[optimize(size)]
    fn signed_package(&self, package: &Value, folder: &str) -> Result<SignedPackage, String> {
        let identifier = package.get("id").and_then(Value::as_str).unwrap_or("");
        let base = package.get("base").and_then(Value::as_str).unwrap_or("");

        if !valid_package_identifier(identifier) || base.is_empty() {
            return Err("invalid package".to_owned());
        }

        let key = self.package_key(package)?;
        let root = self.state.join(folder);
        let asked_first = folder != "emoji-packs" && !root.join(identifier).exists();
        let mut whole = if asked_first {
            self.take_whole(package)
        } else {
            Whole::new()
        };
        let signature = match whole.remove("signature") {
            Some(signature) => signature,
            None => self.fetch_package_path(base, "signature", PLUGIN_SIGNATURE_LIMIT)?,
        };
        let files: Vec<(String, String)> = signed_files(&key, &signature)
            .ok_or_else(|| "package signature is invalid".to_owned())?
            .into_iter()
            .collect();

        if !files
            .iter()
            .any(|(relative, _)| relative == "manifest.toml")
        {
            return Err("package signature lists no manifest".to_owned());
        }

        if !asked_first && folder != "emoji-packs" && Self::misses_many(&root, identifier, &files) {
            whole = self.take_whole(package);
        }

        Ok(SignedPackage {
            key,
            identifier: identifier.to_owned(),
            base: base.to_owned(),
            signature,
            files,
            whole,
        })
    }

    #[optimize(size)]
    fn install_pack(&self, package: &Value, folder: &str) -> Result<String, String> {
        let SignedPackage {
            key,
            identifier,
            base,
            signature,
            files,
            whole,
        } = self.signed_package(package, folder)?;
        let is_bundle = folder == bundle::FOLDER;

        if is_bundle && let Some(file) = super::bundles::unexpected(&files) {
            return Err(format!("a bundle cannot hold {file}"));
        }

        let root = self.state.join(folder);
        let addon = super::signers::addon_name(folder, &identifier);
        let signer = key_text(&key);
        refuse_takeover(package, &addon, &signer, &root.join(&identifier))?;
        let staging = root.join(format!(".{identifier}.installing"));
        let _ = disk::remove_dir_all(&staging);
        let fetched_on_demand =
            folder == "emoji-packs" || is_bundle && super::bundles::holds_emoji(&files);
        let files: Vec<(String, String)> = files
            .into_iter()
            .filter(|(relative, _)| {
                let served = if is_bundle {
                    super::bundles::served_from_origin(relative)
                } else {
                    super::packs::served_from_origin(relative)
                };

                !fetched_on_demand || !served
            })
            .collect();

        let installed = root.join(&identifier);

        let stage = PackageStage {
            identifier: &identifier,
            base: &base,
            staging: &staging,
            installed: &installed,
            parts: if is_bundle { part_index } else { whole_package },
            totals: Default::default(),
            limit: PACK_LIMIT,
            whole: &whole,
            flushes_later: false,
        };

        if let Err(failure) = self.stage_files(&stage, &signature, &files) {
            let _ = disk::remove_dir_all(&staging);
            return Err(failure);
        }

        if fetched_on_demand {
            let origin = self.pack_origin(&base);

            let written = origin.is_some_and(|origin| {
                write_atomically(&staging.join(super::packs::ORIGIN_FILE), origin.as_bytes())
            });

            if !written {
                let _ = disk::remove_dir_all(&staging);
                return Err("could not record where the pack's images are served".to_owned());
            }
        }

        let matches = read_text(&staging.join("manifest.toml"))
            .and_then(|text| String::from_utf8(text).ok())
            .and_then(|text| toml_json::parse(&text))
            .is_some_and(|manifest| {
                manifest.get("id").and_then(Value::as_str) == Some(identifier.as_str())
            });

        if !matches {
            let _ = disk::remove_dir_all(&staging);
            return Err("pack does not match the catalog".to_owned());
        }

        if is_bundle && let Some(problem) = super::bundles::problem(&identifier, &files, &staging) {
            let _ = disk::remove_dir_all(&staging);
            return Err(problem);
        }

        if let Err(stopped) = super::install_progress::commit(&identifier) {
            let _ = disk::remove_dir_all(&staging);
            return Err(stopped);
        }

        super::packs::replace(&root, &identifier, &staging)?;
        super::signers::record(&addon, &signer);
        Ok(identifier)
    }

    #[optimize(size)]
    fn install_plugin(&self, package: &Value) -> Result<String, String> {
        let SignedPackage {
            key,
            identifier,
            base,
            signature,
            files,
            whole,
        } = self.signed_package(package, "plugins")?;

        if !valid_plugin_identifier(&identifier) {
            return Err("invalid plugin package".to_owned());
        }

        let identifier = identifier.as_str();
        let root = self.state.join("plugins");
        let staging = root.join(format!(".{identifier}.installing"));
        let _ = disk::remove_dir_all(&staging);

        let installed = root.join(identifier);
        let flushes_later = !installed.exists() && super::rollback::expect_flush(&root, identifier);

        let stage = PackageStage {
            identifier,
            base: &base,
            staging: &staging,
            installed: &installed,
            parts: whole_package,
            totals: Default::default(),
            limit: PLUGIN_LIMIT,
            whole: &whole,
            flushes_later,
        };

        if let Err(failure) = self.stage_files(&stage, &signature, &files) {
            let _ = disk::remove_dir_all(&staging);
            return Err(failure);
        }

        let manifest = read_text(&staging.join("manifest.toml"))
            .and_then(|text| String::from_utf8(text).ok())
            .and_then(|text| toml_json::parse(&text));
        let main = manifest
            .as_ref()
            .map(|manifest| {
                manifest
                    .get("main")
                    .and_then(Value::as_str)
                    .unwrap_or("main.lua")
                    .to_owned()
            })
            .unwrap_or_default();
        let staging_text = staging.to_string_lossy().into_owned();
        let valid = manifest
            .as_ref()
            .is_some_and(|manifest| manifest.get("id").and_then(Value::as_str) == Some(identifier))
            && !main.contains('/')
            && files.iter().any(|(relative, _)| *relative == main)
            && verify_directory(&key, staging_text.as_bytes(), &main, |contents| {
                hex(&sha256(contents)).into_bytes()
            });

        if !valid {
            let _ = disk::remove_dir_all(&staging);
            return Err("downloaded plugin files do not match their signature".to_owned());
        }

        let signer = key_text(&key);

        if let Err(refusal) = refuse_takeover(package, identifier, &signer, &installed) {
            let _ = disk::remove_dir_all(&staging);
            return Err(refusal);
        }

        if let Err(stopped) = super::install_progress::commit(identifier) {
            let _ = disk::remove_dir_all(&staging);
            return Err(stopped);
        }

        super::rollback::replace_keeping_previous(&root, identifier, &staging)?;
        super::signers::installed(&root, identifier, &signer);

        if flushes_later {
            let installed = identifier.to_owned();
            crate::support::executor::spawn(move || {
                super::rollback::flush_installed(&root, &installed);
            });
        }

        Ok(identifier.to_owned())
    }
}

/// Stops a package from another signer from replacing an installed addon, unless the user said yes to it.
#[optimize(size)]
fn refuse_takeover(
    package: &Value,
    addon: &str,
    signer: &str,
    installed: &Path,
) -> Result<(), String> {
    let approved = package["takes_over"].as_bool() == Some(true);

    if installed.exists() && super::signers::takes_over(addon, signer) && !approved {
        return Err("the installed addon comes from another signer".to_owned());
    }

    Ok(())
}

pub fn counts_due(now: i64, asked: i64) -> bool {
    asked <= 0 || now < asked || now - asked >= COUNTS_SECONDS
}

/// Asks for install counts and ratings when an addon that shows them is drawn, at most once per half hour.
#[optimize(size)]
pub fn keep_counts_fresh() {
    let now = crate::support::bridge::epoch_ms() / 1000;

    if config().is_none() || !counts_due(now, COUNTS_ASKED.load(Ordering::Relaxed)) {
        return;
    }

    COUNTS_ASKED.store(now, Ordering::Relaxed);
    super::install_counts::refresh(crate::settings::navigator::refresh);
    super::reviews::refresh_ratings(crate::settings::navigator::refresh);
}

#[optimize(size)]
fn refresh(notify: Notify) {
    let Some(config) = config() else { return };
    let started = with_catalog(|catalog| {
        if catalog.loading {
            return false;
        }

        catalog.loading = true;
        catalog.state = "loading";
        catalog.error.clear();
        true
    });

    if !started {
        return;
    }

    notify.changed();
    crate::support::executor::spawn(move || {
        let url = config.catalog_url();
        let downloaded = config.download_catalog(&url);
        let moved = downloaded
            .as_ref()
            .is_ok_and(|catalog| config.repoint_emoji_packs(catalog));

        if moved && let Some(current) = crate::app::state::app() {
            current.invalidate_packs();
        }

        let failure = downloaded.as_ref().err().cloned().unwrap_or_default();
        let result = downloaded
            .ok()
            .or_else(|| config.cached_catalog())
            .or_else(|| config.bundled_catalog());

        if !failure.is_empty() {
            log(
                ERROR,
                "marketplace",
                &format!("Failed to load catalog: {failure}"),
            );
        }

        let mut result = result;

        if let Some(official) = result.as_mut() {
            let mut texts = Update::begin(&config.state);
            texts.add(&url, official, &ENTRY_LISTS, |file| {
                config.fetch_listing_texts(&url, file, official)
            });

            for repository in trusted() {
                if let Some(extra) = config.repository_catalog(&repository, failure.is_empty()) {
                    texts.add(&repository.url, &extra, &ENTRY_LISTS, |file| {
                        config.fetch_listing_texts(&repository.url, file, &extra)
                    });
                    merge_repository(official, &extra, &repository);
                }
            }

            texts.finish();
        }

        with_catalog(|catalog| {
            if let Some(result) = result {
                catalog.entries = result;
            }

            let empty = catalog.entries.as_object().is_none_or(Map::is_empty);
            catalog.state = if empty { "failed" } else { "ready" };
            catalog.error = failure;
            catalog.loading = false;
        });
        notify.changed();
    });
}

#[optimize(size)]
fn key_text(key: &[u8]) -> String {
    String::from_utf8_lossy(key).trim().to_owned()
}

/// How well an added source has been loading.
#[optimize(size)]
pub fn repository_health(repository: &Repository) -> Health {
    config().map_or_else(Health::default, |config| {
        Health::read(&config.repository_folder(repository))
    })
}

/// The key a catalog package has to be signed with.
#[optimize(size)]
pub fn package_signer(package: &Value) -> Option<String> {
    config()?
        .package_key(package)
        .ok()
        .map(|key| key_text(&key))
}

pub fn archive_signer(archive: &super::addon_archive::Archive) -> Option<String> {
    let config = config()?;

    if archive.signed_by(&config.key) {
        return Some(key_text(&config.key));
    }

    trusted()
        .into_iter()
        .find(|repository| archive.signed_by(repository.key.as_bytes()))
        .map(|repository| repository.key)
}

pub fn fetch_archive(url: &str) -> Result<Vec<u8>, String> {
    let config = config().ok_or_else(|| "the marketplace is not ready".to_owned())?;

    if !is_https(url) {
        return Err("addon links must use https".to_owned());
    }

    config.fetch_content(url, super::addon_archive::ARCHIVE_LIMIT)
}

pub fn state_folder() -> Option<PathBuf> {
    config().map(|config| config.state.clone())
}

pub fn plugins_root() -> Option<PathBuf> {
    config().map(|config| config.state.join("plugins"))
}

/// Reads the loaded catalog without copying it.
pub fn with_entries<T>(read: impl FnOnce(&Value) -> T) -> T {
    with_catalog(|catalog| read(&catalog.entries))
}

pub struct UrlPackage {
    pub package: Value,
    pub signer: String,
    pub key: String,
}

#[optimize(size)]
fn signer_of(config: &Config, signature: &[u8]) -> Option<(Option<Repository>, String)> {
    if signed_files(&config.key, signature).is_some() {
        return Some((None, String::from_utf8_lossy(&config.key).into_owned()));
    }

    trusted()
        .into_iter()
        .find(|repository| signed_files(repository.key.as_bytes(), signature).is_some())
        .map(|repository| {
            let key = repository.key.clone();
            (Some(repository), key)
        })
}

#[optimize(size)]
pub fn probe_url_package(base: &str) -> Result<UrlPackage, String> {
    let config = config().ok_or_else(|| "the marketplace is not ready".to_owned())?;

    let base = if base.ends_with('/') {
        base.to_owned()
    } else {
        format!("{base}/")
    };

    if !is_https(&base) && !base.starts_with("file://") {
        return Err("plugin links must use https".to_owned());
    }

    let signature = config.fetch_content(&format!("{base}signature"), PLUGIN_SIGNATURE_LIMIT)?;
    let (repository, key) = signer_of(&config, &signature)
        .ok_or_else(|| "the plugin is not signed by a trusted key".to_owned())?;
    let files = signed_files(key.as_bytes(), &signature).unwrap_or_default();
    let digest = files
        .get("manifest.toml")
        .ok_or_else(|| "the signature lists no manifest".to_owned())?;
    let manifest_bytes = config.fetch_content(&format!("{base}manifest.toml"), FILE_LIMIT)?;

    if hex(&sha256(&manifest_bytes)) != *digest {
        return Err("the manifest does not match its signature".to_owned());
    }

    let manifest = std::str::from_utf8(&manifest_bytes)
        .ok()
        .and_then(toml_json::parse)
        .ok_or_else(|| "the manifest is not valid TOML".to_owned())?;
    let identifier = manifest
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if !valid_plugin_identifier(identifier) {
        return Err("the manifest has an invalid id".to_owned());
    }

    let mut package = serde_json::json!({
        "id": identifier,
        "name": manifest.get("name").and_then(Value::as_str).unwrap_or(identifier),
        "description": manifest.get("description").and_then(Value::as_str).unwrap_or_default(),
        "version": manifest.get("version").and_then(Value::as_str).unwrap_or_default(),
        "icon": manifest.get("icon").and_then(Value::as_str).unwrap_or_default(),
        "authors": manifest.get("authors").cloned().unwrap_or(Value::Array(Vec::new())),
        "base": base,
    });

    let signer = match &repository {
        Some(repository) => {
            package["repository"] = Value::String(repository.url.clone());
            repository.name.clone()
        }
        None => "astral".to_owned(),
    };

    Ok(UrlPackage {
        package,
        signer,
        key: key_text(key.as_bytes()),
    })
}

#[optimize(size)]
pub fn refresh_catalog() {
    refresh(Notify {
        call: None,
        context: 0,
        release: None,
    });
}

#[optimize(size)]
fn wait_while_loading(limit: Duration) {
    let started = Instant::now();

    while with_catalog(|catalog| catalog.loading) && started.elapsed() < limit {
        std::thread::sleep(CATALOG_POLL);
    }
}

/// Waits for the first catalog, and reads the one saved on this device when no newer one arrives in time.
#[optimize(size)]
pub fn wait_for_any_catalog(limit: Duration) {
    if wait_for_catalog(limit) {
        return;
    }

    let saved =
        config().and_then(|config| config.cached_catalog().or_else(|| config.bundled_catalog()));

    if let Some(saved) = saved {
        with_catalog(|catalog| {
            if catalog.entries.as_object().is_none_or(Map::is_empty) {
                catalog.entries = saved;
            }
        });
    }
}

/// Loads the catalog again and returns once it is in place, with the repositories trusted by now.
#[optimize(size)]
pub fn refresh_catalog_and_wait(limit: Duration) {
    wait_while_loading(limit);
    refresh_catalog();
    wait_while_loading(limit);
}

pub const ENTRY_LISTS: [&str; 8] = [
    "plugins",
    "themes",
    "icon-packs",
    "emoji-packs",
    "font-packs",
    "sound-packs",
    "shaders",
    bundle::FOLDER,
];

#[optimize(size)]
pub fn merge_repository(official: &mut Value, extra: &Value, repository: &Repository) {
    for list in ENTRY_LISTS {
        let known: Vec<String> = official
            .get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect();
        let additions: Vec<Value> = extra
            .get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| !known.iter().any(|known| known == id))
            })
            .filter_map(|entry| {
                let base =
                    resolve_against(&repository.url, entry.get("base").and_then(Value::as_str)?)?;
                let mut entry = entry.clone();
                let object = entry.as_object_mut()?;
                object.insert("base".into(), Value::String(base));
                object.insert("repository".into(), Value::String(repository.url.clone()));
                object.insert(
                    "repository_name".into(),
                    Value::String(repository.name.clone()),
                );
                Some(entry)
            })
            .collect();

        if let Some(entries) = official.get_mut(list).and_then(Value::as_array_mut) {
            entries.extend(additions);
        }
    }
}

const DEPENDENCY_DEPTH: usize = 4;

#[optimize(size)]
fn catalog_plugin(identifier: &str) -> Option<Value> {
    with_catalog(|catalog| {
        catalog.entries["plugins"]
            .as_array()?
            .iter()
            .find(|entry| entry["id"].as_str() == Some(identifier))
            .cloned()
    })
}

#[optimize(size)]
pub fn dependencies(package: &Value) -> Vec<Dependency> {
    package["depends"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Dependency::from_json)
        .collect()
}

#[optimize(size)]
fn installed_version(identifier: &str) -> Option<String> {
    crate::lua::host::find(identifier).map(|plugin| unsafe { (*plugin).package.version.clone() })
}

#[optimize(size)]
pub fn unmet(dependency: &Dependency, installed: Option<&str>) -> bool {
    installed.is_none_or(|version| !dependency.accepts(version))
}

#[optimize(size)]
pub fn resolve(dependency: &Dependency, listed: Option<Value>) -> Result<Value, String> {
    let Some(listed) = listed else {
        return Err(format!(
            "needs {}, which the catalog does not list",
            dependency.id
        ));
    };

    let version = listed["version"].as_str().unwrap_or_default();

    if !dependency.accepts(version) {
        return Err(format!(
            "needs {}, but the catalog has {version}",
            dependency.describe()
        ));
    }

    Ok(listed)
}

#[optimize(size)]
fn install_with_dependencies(
    config: &Config,
    package: &Value,
    depth: usize,
) -> Result<String, String> {
    for dependency in dependencies(package) {
        if !unmet(&dependency, installed_version(&dependency.id).as_deref()) {
            continue;
        }

        let listed = catalog_plugin(&dependency.id).filter(|_| depth > 0);
        let resolved = resolve(&dependency, listed)?;

        install_with_dependencies(config, &resolved, depth - 1).map_err(|failure| {
            format!("Failed to install dependency {}: {failure}", dependency.id)
        })?;
    }

    for spec in api_uses(package) {
        if crate::lua::host::plugin_apis::provider_of(&spec).is_some() {
            continue;
        }

        let provider = catalog_provider(&spec)
            .filter(|_| depth > 0)
            .ok_or_else(|| {
                format!("needs a plugin that provides {spec}, which the catalog does not list")
            })?;
        let provider_id = provider["id"].as_str().unwrap_or_default().to_owned();
        install_with_dependencies(config, &provider, depth - 1).map_err(|failure| {
            format!("Failed to install {provider_id}, which provides {spec}: {failure}")
        })?;
    }

    config.install_plugin(package)
}

#[optimize(size)]
fn api_section(package: &Value, section: &str) -> Vec<String> {
    match &package[section]["api"] {
        Value::String(single) => vec![single.clone()],
        Value::Array(many) => many
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

#[optimize(size)]
pub fn api_uses(package: &Value) -> Vec<String> {
    api_section(package, "uses")
}

#[optimize(size)]
pub fn provides_api(package: &Value, spec: &str) -> bool {
    api_section(package, "provides")
        .iter()
        .any(|provided| crate::lua::plugins::package::api_satisfies(provided, spec))
}

#[optimize(size)]
fn catalog_provider(spec: &str) -> Option<Value> {
    with_catalog(|catalog| {
        catalog.entries["plugins"]
            .as_array()?
            .iter()
            .find(|entry| provides_api(entry, spec))
            .cloned()
    })
}

#[optimize(size)]
fn is_installing(catalog: &Catalog, identifier: &str) -> bool {
    matches!(
        catalog.installs.get(identifier),
        Some(InstallStatus::Installing { .. })
    )
}

#[optimize(size)]
fn end_install(identifier: &str, failure: Option<String>) -> Vec<InstallEnd> {
    with_catalog(|catalog| {
        match failure {
            None => catalog.installs.remove(identifier),
            Some(reason) => catalog
                .installs
                .insert(identifier.to_owned(), InstallStatus::Failed { reason }),
        };

        catalog.waiting.remove(identifier).unwrap_or_default()
    })
}

/// Calls `end` once the running install of a package is over, at once when none runs, with why it did not work.
#[optimize(size)]
pub fn when_installed(identifier: &str, end: InstallEnd) {
    let over = with_catalog(|catalog| {
        if is_installing(catalog, identifier) {
            catalog
                .waiting
                .entry(identifier.to_owned())
                .or_default()
                .push(end);
            return None;
        }

        let failure = match catalog.installs.get(identifier) {
            Some(InstallStatus::Failed { reason }) => Some(reason.clone()),
            _ => None,
        };

        Some((end, failure))
    });

    if let Some((end, failure)) = over {
        end(failure);
    }
}

#[optimize(size)]
pub fn install_status(identifier: &str) -> Option<InstallStatus> {
    if super::install_progress::is_stopping(identifier) {
        return None;
    }

    let status = with_catalog(|catalog| catalog.installs.get(identifier).cloned())?;

    Some(match status {
        InstallStatus::Installing { .. } => InstallStatus::Installing {
            percent: super::install_progress::percent_of(identifier),
        },
        failed @ InstallStatus::Failed { .. } => failed,
    })
}

#[optimize(size)]
pub fn stop_install(identifier: &str) {
    super::install_progress::stop(identifier);
}

/// Forgets an install that stopped, unless the user asked for it again in the meantime.
#[optimize(size)]
fn end_stopped(identifier: &str) -> Option<Vec<InstallEnd>> {
    with_catalog(|catalog| {
        if !super::install_progress::is_stopping(identifier) {
            return None;
        }

        super::install_progress::finish(identifier);
        catalog.installs.remove(identifier);
        Some(catalog.waiting.remove(identifier).unwrap_or_default())
    })
}

#[optimize(size)]
fn install_once(config: &Config, package: &Value, kind: c_int) -> Result<String, String> {
    match kind {
        KIND_THEME => config
            .install_theme(package)
            .map(|()| package["id"].as_str().unwrap_or_default().to_owned()),
        KIND_ICON_PACK => config.install_pack(package, "icon-packs"),
        KIND_EMOJI_PACK => config.install_pack(package, "emoji-packs"),
        KIND_FONT_PACK => config.install_pack(package, "font-packs"),
        KIND_SOUND_PACK => config.install_pack(package, "sound-packs"),
        KIND_SHADER => config.install_pack(package, "shaders"),
        KIND_BUNDLE => config.install_pack(package, bundle::FOLDER),
        _ => install_with_dependencies(config, package, DEPENDENCY_DEPTH),
    }
}

#[optimize(size)]
fn install(package: Value, kind: c_int, notify: Notify) {
    let Some(config) = config() else { return };
    let identifier = package
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let fresh = package.get("fresh").and_then(Value::as_bool) == Some(true);

    if !valid_package_identifier(&identifier) || !(KIND_PLUGIN..=KIND_SHADER).contains(&kind) {
        return;
    }

    let claimed = with_catalog(|catalog| {
        if is_installing(catalog, &identifier) {
            super::install_progress::resume(&identifier);
            return false;
        }

        catalog.installs.insert(
            identifier.clone(),
            InstallStatus::Installing { percent: None },
        );
        true
    });

    if !claimed {
        notify.changed();
        return;
    }

    notify.changed();
    let notify = Arc::new(notify);
    let listener = Arc::clone(&notify);
    super::install_progress::begin(&identifier, Arc::new(move || listener.changed()));
    crate::support::executor::spawn(move || {
        super::install_progress::run_as(&identifier);

        let result = loop {
            let result = install_once(&config, &package, kind);
            let Err(failure) = &result else { break result };

            if let Some(waiting) = end_stopped(&identifier) {
                super::install_progress::run_as("");
                notify.changed();

                for end in waiting {
                    end(Some(super::install_progress::STOPPED.to_owned()));
                }

                return;
            }

            if !failure.ends_with(super::install_progress::STOPPED) {
                break result;
            }

            super::install_progress::restart(&identifier);
        };

        super::install_progress::run_as("");
        super::install_progress::finish(&identifier);
        let failure = result.as_ref().err().cloned();

        match result {
            Ok(installed) => {
                crate::lua::host::emit_event("addons.change");

                if fresh {
                    super::install_counts::count(&identifier);
                }

                if let Some(callback) = config.installed {
                    unsafe {
                        callback(
                            config.installed_context as *mut c_void,
                            kind,
                            installed.as_ptr().cast(),
                            installed.len(),
                        )
                    };
                }

                if kind == KIND_PLUGIN && super::crash_holds::release(&installed) {
                    crate::settings::pages::set_enabled(&installed, true);
                }
            }
            Err(failure) => log(
                ERROR,
                "marketplace",
                &format!("Failed to install {identifier}: {failure}"),
            ),
        }

        let waiting = end_install(&identifier, failure.clone());
        notify.changed();

        for end in waiting {
            end(failure.clone());
        }
    });
}

#[optimize(size)]
#[allow(clippy::too_many_arguments)]
pub unsafe fn astral_marketplace_configure(
    settings: *const AstralSettingsHandle,
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
    key: *const c_char,
    key_length: usize,
    fetch: Option<Fetch>,
    fetch_context: *mut c_void,
    installed: Option<Installed>,
    installed_context: *mut c_void,
) {
    let Some(fetch) = fetch else { return };

    let configured = Config {
        settings: settings as usize,
        state: path(state, state_length).to_path_buf(),
        resources: path(resources, resources_length).to_path_buf(),
        key: bytes(key, key_length).to_vec(),
        fetch,
        fetch_context: fetch_context as usize,
        installed,
        installed_context: installed_context as usize,
    };

    super::bundles::recover(&configured.state);
    super::worn_draft::clear(&configured.state);
    CONFIG.store(Some(Arc::new(configured)));
}

#[optimize(size)]
pub fn astral_marketplace_catalog() -> AstralRustString {
    AstralRustString::new(with_catalog(|catalog| catalog.entries.to_string()).into_bytes())
}

#[optimize(size)]
pub fn astral_marketplace_state() -> AstralRustString {
    AstralRustString::new(with_catalog(|catalog| catalog.state).as_bytes().to_vec())
}

#[optimize(size)]
pub fn astral_marketplace_error() -> AstralRustString {
    AstralRustString::new(error().into_bytes())
}

#[optimize(size)]
pub fn astral_marketplace_url() -> AstralRustString {
    AstralRustString::new(
        config()
            .map(|config| config.catalog_url())
            .unwrap_or_default()
            .into_bytes(),
    )
}

#[optimize(size)]
pub unsafe fn astral_marketplace_refresh(
    changed: Option<Changed>,
    context: *mut c_void,
    release: Option<Release>,
) {
    refresh(Notify {
        call: changed,
        context: context as usize,
        release,
    });
}

#[optimize(size)]
pub unsafe fn astral_marketplace_install(
    package: *const c_char,
    length: usize,
    kind: c_int,
    changed: Option<Changed>,
    context: *mut c_void,
    release: Option<Release>,
) {
    let notify = Notify {
        call: changed,
        context: context as usize,
        release,
    };

    let Ok(package) = serde_json::from_slice::<Value>(bytes(package, length)) else {
        return;
    };

    install(package, kind, notify);
}

#[optimize(size)]
pub fn stop_list_reason(build: DiscordBuild) -> Option<String> {
    config()?.stop_list_reason(build)
}

/// Saves the newest catalog for the next launch without waiting for the rest of the marketplace.
#[optimize(size)]
pub fn save_newest_catalog() {
    let Some(config) = config() else { return };

    crate::support::executor::spawn(move || {
        if let Err(failure) = config.download_catalog(&config.catalog_url()) {
            log(
                ERROR,
                "marketplace",
                &format!("Failed to fetch the newest stop list: {failure}"),
            );
        }
    });
}

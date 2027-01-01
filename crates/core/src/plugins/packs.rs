use core::ffi::{c_char, c_int};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use astral_addon_rules::bundle::{EMOJI_PART, SHADER_FILE};
use astral_icon_recipe::Recipe;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{bundles, restyled_icons, worn_draft};
use crate::settings::store::{AstralSettingsHandle, store as settings_store};
use crate::support::bridge::{AstralRustString, bytes, path};
use crate::support::disk;
use crate::support::files::{join_path, list_directory, read_text, resolve_inside};
use crate::support::toml_json;
use crate::support::translations::tr;

const ICON_PACKS: &str = "icon-packs";
const EMOJI_PACKS: &str = "emoji-packs";
const FONT_PACKS: &str = "font-packs";
const SOUND_PACKS: &str = "sound-packs";
const SHADERS: &str = "shaders";
pub const FOLDERS: [&str; 5] = [ICON_PACKS, EMOJI_PACKS, FONT_PACKS, SOUND_PACKS, SHADERS];
const SOUND_FOLDER: &[u8] = b"sounds";
pub const SOUND_EXTENSIONS: [&str; 5] = ["mp3", "m4a", "wav", "caf", "aac"];
const DISCORD_ICONS: &str = "ic_";

/// The upper layer of an icon in two colours. In the recipe's colour it would vanish into the lower one.
const UPPER_LAYER: &str = "__secondary";
const ICON_CACHE_LIMIT: usize = 4096;

#[derive(Default)]
struct Cache {
    loaded_emoji: Option<String>,
    emoji: EmojiFiles,
    loaded_icons: Option<String>,
    icon_directory: String,
    icon_aliases: HashMap<String, String>,
    icon_paths: HashMap<String, String>,
    icon_recipe: Option<Recipe>,
    loaded_sounds: Option<String>,
    sound_directory: String,
    sound_volume: f64,
}

pub struct AstralPacksHandle {
    settings: usize,
    state: Vec<u8>,
    resources: Vec<u8>,
    cache: Mutex<Cache>,
}

/// Puts a prepared pack in the place of the installed one. `bundles::recover` finishes one that was cut off.
#[optimize(size)]
pub fn replace(root: &Path, identifier: &str, staging: &Path) -> Result<(), String> {
    let target = root.join(identifier);
    let previous = root.join(format!(".{identifier}.previous"));
    let _ = disk::remove_dir_all(&previous);

    if target.exists() && disk::rename(&target, &previous).is_err() {
        let _ = disk::remove_dir_all(staging);
        return Err("could not replace the installed package".to_owned());
    }

    if disk::rename(staging, &target).is_err() {
        if previous.exists() {
            let _ = disk::rename(&previous, &target);
        }

        let _ = disk::remove_dir_all(staging);
        return Err("could not install the package".to_owned());
    }

    let _ = disk::remove_dir_all(&previous);
    Ok(())
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && name != "." && !name.contains("..") && !name.contains(['/', '\\', '\0'])
}

fn text(object: &Value, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

pub const EMOJI_FOLDER: &str = "emoji/";
pub const ANIMATED_FOLDER: &str = "animated/";
pub const ORIGIN_FILE: &str = "origin";

#[derive(Default)]
pub struct EmojiFiles {
    pub origin: String,
    pub still: HashMap<String, String>,
    pub animated: HashMap<String, String>,
}

pub fn served_origin(origin: &str) -> bool {
    origin.starts_with("https://") || origin.starts_with("file://")
}

pub fn served_from_origin(relative: &str) -> bool {
    relative.starts_with(EMOJI_FOLDER) || relative.starts_with(ANIMATED_FOLDER)
}

fn pack_file(directory: &str, name: &str) -> Option<String> {
    resolve_inside(directory.as_bytes(), name.as_bytes())
        .and_then(|file| read_text(path(file.as_ptr().cast(), file.len())))
        .and_then(|contents| String::from_utf8(contents).ok())
}

fn pack_origin(directory: &str) -> Option<String> {
    pack_file(directory, ORIGIN_FILE)
        .map(|origin| origin.trim().to_owned())
        .filter(|origin| served_origin(origin) && origin.ends_with('/'))
}

pub fn emoji_files(origin: String, signed: &Value) -> EmojiFiles {
    let mut files = EmojiFiles {
        origin,
        ..EmojiFiles::default()
    };

    for relative in signed["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.keys())
    {
        let (folder, list) = if relative.starts_with(EMOJI_FOLDER) {
            (EMOJI_FOLDER, &mut files.still)
        } else if relative.starts_with(ANIMATED_FOLDER) {
            (ANIMATED_FOLDER, &mut files.animated)
        } else {
            continue;
        };

        let name = &relative[folder.len()..];

        let Some((codepoints, _)) = name.rsplit_once('.') else {
            continue;
        };

        list.insert(
            coverage_key(&codepoints.to_ascii_lowercase()),
            relative.clone(),
        );
    }

    files
}

pub fn emoji_address(files: &EmojiFiles, key: &str, animate: bool) -> String {
    let Some(still) = files.still.get(key) else {
        return String::new();
    };

    let chosen = files.animated.get(key).filter(|_| animate).unwrap_or(still);

    format!("{}{chosen}", files.origin)
}

fn signed_list(directory: &str) -> Value {
    pack_file(directory, "signature")
        .and_then(|contents| toml_json::parse(&contents))
        .unwrap_or_default()
}

fn installed_emoji(directory: &str) -> Option<EmojiFiles> {
    pack_origin(directory).map(|origin| emoji_files(origin, &signed_list(directory)))
}

fn bundled_emoji(directory: &str) -> Option<EmojiFiles> {
    let bundle = directory.strip_suffix(EMOJI_PART.trim_end_matches('/'))?;
    let origin = pack_origin(bundle)?;

    Some(emoji_files(
        format!("{origin}{EMOJI_PART}"),
        &bundles::signed_emoji(&signed_list(bundle)),
    ))
}

fn emoji_of(pack: &Value) -> Option<EmojiFiles> {
    let directory = text(pack, "directory");

    if text(pack, "id") == worn_draft::ID {
        worn_draft::emoji(pack)
    } else if bundles::is_part(pack) {
        bundled_emoji(&directory)
    } else {
        installed_emoji(&directory)
    }
}

fn file_count(pack: &[u8], folder: &[u8]) -> usize {
    let folder = join_path(pack, folder);

    list_directory(path(folder.as_ptr().cast(), folder.len())).len()
}

fn read_manifest(pack: &[u8]) -> Option<Value> {
    let file = resolve_inside(pack, b"manifest.toml")?;

    read_text(path(file.as_ptr().cast(), file.len()))
        .and_then(|contents| String::from_utf8(contents).ok())
        .and_then(|contents| toml_json::parse(&contents))
        .filter(Value::is_object)
}

fn installed_at(directory: &str) -> u64 {
    std::fs::metadata(directory)
        .and_then(|folder| folder.modified())
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

fn icon_aliases(pack: &Value) -> HashMap<String, String> {
    pack.get("aliases")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, target)| Some((name.clone(), target.as_str()?.to_owned())))
        .filter(|(name, target)| safe_name(name) && safe_name(target))
        .collect()
}

fn icon_recipe(pack: &Value) -> Option<Recipe> {
    let recipe = Recipe::deserialize(pack.get("recipe")?).ok()?;

    recipe.check().ok().map(|()| recipe)
}

/// Discord's version and build number, as read at launch.
fn discord_release() -> String {
    crate::app::state::app()
        .map(|current| current.discord_version.clone())
        .unwrap_or_default()
}

fn icon_file(directory: &str, name: &str) -> Option<String> {
    [3, 2, 1]
        .into_iter()
        .filter(|_| !directory.is_empty())
        .filter_map(|scale| {
            resolve_inside(
                directory.as_bytes(),
                format!("icons/{name}@{scale}x.png").as_bytes(),
            )
        })
        .map(|file| String::from_utf8_lossy(&file).into_owned())
        .find(|file| std::path::Path::new(file).exists())
}

pub fn coverage_key(codepoints: &str) -> String {
    let mut key = String::new();

    for point in codepoints.split('-') {
        match point {
            "200d" => key.push('+'),
            "fe0f" => key.push('!'),
            _ => {
                if !key.is_empty() && !key.ends_with('+') {
                    key.push('-');
                }

                key.push_str(point);
            }
        }
    }

    key
}

impl AstralPacksHandle {
    fn setting_string(&self, key: &str, fallback: &str) -> String {
        unsafe { settings_store(self.settings as *const AstralSettingsHandle) }
            .and_then(|mut store| store.get_string("astral", key))
            .unwrap_or_else(|| fallback.to_owned())
    }

    /// The pack Discord wears: a studio's draft while there is one, and otherwise the chosen pack.
    fn active(&self, key: &str) -> String {
        if worn_draft::wears(key) {
            worn_draft::ID.to_owned()
        } else {
            self.setting_string(key, "discord")
        }
    }

    fn pack(&self, kind: &str, key: &str, active: &str) -> Option<Value> {
        if active == worn_draft::ID {
            return worn_draft::pack(path(self.state.as_ptr().cast(), self.state.len()), key);
        }

        self.list(kind)
            .into_iter()
            .rev()
            .find(|pack| text(pack, "id") == active)
    }

    fn list(&self, kind: &str) -> Vec<Value> {
        let description = match kind {
            EMOJI_PACKS => tr("ASTRAL_DISCORD_EMOJI"),
            FONT_PACKS => tr("ASTRAL_DISCORD_FONT"),
            SOUND_PACKS => tr("ASTRAL_DISCORD_SOUNDS"),
            SHADERS => tr("ASTRAL_NO_SHADER"),
            _ => tr("ASTRAL_DISCORD_ICONS"),
        };

        let mut result = vec![
            json!({"id": "discord", "name": "Discord", "description": description, "bundled": true}),
        ];
        let mut seen = HashSet::from(["discord".to_owned()]);

        for root in [&self.state, &self.resources] {
            let directory = join_path(root, kind.as_bytes());

            for entry in list_directory(path(directory.as_ptr().cast(), directory.len())) {
                let Some(pack) = resolve_inside(&directory, &entry) else {
                    continue;
                };

                let Some(manifest) = read_manifest(&pack) else {
                    continue;
                };

                self.add(
                    kind,
                    bundles::standalone(manifest),
                    &pack,
                    *root == self.resources,
                    &mut seen,
                    &mut result,
                );
            }
        }

        for bundle in bundles::installed(&self.state, &self.resources) {
            let pack = join_path(&bundle.directory, kind.trim_end_matches('s').as_bytes());

            if let Some(mut manifest) = read_manifest(&pack)
                && bundles::label(&mut manifest, &bundle)
            {
                self.add(
                    kind,
                    manifest,
                    &pack,
                    bundle.bundled,
                    &mut seen,
                    &mut result,
                );
            }
        }

        result
    }

    fn add(
        &self,
        kind: &str,
        mut manifest: Value,
        pack: &[u8],
        bundled: bool,
        seen: &mut HashSet<String>,
        result: &mut Vec<Value>,
    ) {
        let id = text(&manifest, "id");

        if !safe_name(&id) || text(&manifest, "name").is_empty() || seen.contains(&id) {
            return;
        }

        manifest["directory"] = json!(String::from_utf8_lossy(pack));
        manifest["bundled"] = json!(bundled);

        match kind {
            EMOJI_PACKS => {
                let Some(emoji) = emoji_of(&manifest) else {
                    return;
                };

                manifest["count"] = json!(emoji.still.len());
            }
            SOUND_PACKS => manifest["count"] = json!(file_count(pack, SOUND_FOLDER)),
            ICON_PACKS => manifest["count"] = json!(file_count(pack, b"icons")),
            _ => {}
        }

        seen.insert(id);
        result.push(manifest);
    }

    fn select(&self, kind: &str, key: &str, identifier: &str) -> bool {
        if !self
            .list(kind)
            .iter()
            .any(|pack| text(pack, "id") == identifier)
        {
            return false;
        }

        let Some(mut store) =
            (unsafe { settings_store(self.settings as *const AstralSettingsHandle) })
        else {
            return false;
        };

        store.set("astral", key, json!(identifier));

        if !store.save() {
            return false;
        }

        drop(store);
        worn_draft::give_way(key);
        self.invalidate();

        true
    }

    fn invalidate(&self) {
        *self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Cache::default();
    }

    fn animated(&self) -> bool {
        unsafe { settings_store(self.settings as *const AstralSettingsHandle) }
            .is_none_or(|mut store| store.get_boolean("astral", "emoji-animated", true))
    }

    fn sound_file(&self, name: &str) -> Option<(String, f64)> {
        if !safe_name(name) {
            return None;
        }

        let active = self.active("sound-pack");

        if active == "discord" {
            return None;
        }

        let cached = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (cache.loaded_sounds.as_deref() == Some(active.as_str()))
                .then(|| (cache.sound_directory.clone(), cache.sound_volume))
        };

        let (directory, volume) = cached.unwrap_or_else(|| {
            let pack = self.pack(SOUND_PACKS, "sound-pack", &active);
            let directory = pack
                .as_ref()
                .map(|pack| text(pack, "directory"))
                .unwrap_or_default();
            let volume = pack
                .as_ref()
                .and_then(|pack| pack.get("volume"))
                .and_then(Value::as_f64)
                .filter(|volume| (0.0..=1.0).contains(volume))
                .unwrap_or(1.0);
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.loaded_sounds = Some(active.clone());
            cache.sound_directory = directory.clone();
            cache.sound_volume = volume;
            (directory, volume)
        });

        if directory.is_empty() {
            return None;
        }

        let sounds = join_path(directory.as_bytes(), SOUND_FOLDER);

        SOUND_EXTENSIONS.iter().find_map(|extension| {
            let file = resolve_inside(&sounds, format!("{name}.{extension}").as_bytes())?;
            let file = String::from_utf8(file).ok()?;

            std::path::Path::new(&file)
                .is_file()
                .then_some((file, volume))
        })
    }

    /// The shader in use, and its source.
    fn shader(&self) -> Option<Value> {
        let active = self.active("shader");

        if active == "discord" {
            return None;
        }

        let mut chosen = self.pack(SHADERS, "shader", &active)?;
        chosen["source"] = json!(pack_file(&text(&chosen, "directory"), SHADER_FILE)?);

        Some(chosen)
    }

    /// Reads the pack in use, unless it has been read.
    fn icon_directory(&self, active: &str) -> String {
        let loaded = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (cache.loaded_icons.as_deref() == Some(active)).then(|| cache.icon_directory.clone())
        };

        loaded.unwrap_or_else(|| {
            let pack = self.pack(ICON_PACKS, "icon-pack", active);
            let found = pack
                .as_ref()
                .map(|pack| text(pack, "directory"))
                .unwrap_or_default();
            let aliases = pack.as_ref().map(icon_aliases).unwrap_or_default();
            let recipe = pack.as_ref().and_then(icon_recipe);
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.loaded_icons = Some(active.to_owned());
            cache.icon_directory = found.clone();
            cache.icon_aliases = aliases;
            cache.icon_recipe = recipe;
            cache.icon_paths.clear();
            found
        })
    }

    /// The icons that a recipe has redrawn, so that they bring their own colours.
    fn restyled_icons(&self) -> Vec<String> {
        let active = self.active("icon-pack");

        if active == "discord" {
            return Vec::new();
        }

        self.icon_directory(&active);

        let recipe = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .icon_recipe
            .clone();

        let build = discord_release();

        recipe
            .filter(|_| !build.is_empty())
            .map(|recipe| {
                let state = String::from_utf8_lossy(&self.state);

                restyled_icons::drawn(Path::new(&*state), &build, &recipe)
            })
            .unwrap_or_default()
    }

    fn icon_path(&self, name: &str) -> String {
        if !(name.starts_with("ic_") || name.starts_with("astral_")) || !safe_name(name) {
            return String::new();
        }

        let active = self.active("icon-pack");

        if active == "discord" {
            return String::new();
        }

        let directory = self.icon_directory(&active);
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(cached) = cache.icon_paths.get(name).cloned() {
            let recipe = cache.icon_recipe.clone().filter(|_| cached.is_empty());
            drop(cache);

            return recipe
                .and_then(|recipe| self.restyled(&recipe, name))
                .unwrap_or(cached);
        }

        if cache.icon_paths.len() >= ICON_CACHE_LIMIT {
            cache.icon_paths.clear();
        }

        let alias = cache.icon_aliases.get(name).map(String::as_str);
        let found = icon_file(&directory, name)
            .or_else(|| alias.and_then(|alias| icon_file(&directory, alias)))
            .unwrap_or_default();
        cache.icon_paths.insert(name.to_owned(), found.clone());
        let recipe = cache.icon_recipe.clone().filter(|_| found.is_empty());
        drop(cache);

        recipe
            .and_then(|recipe| self.restyled(&recipe, name))
            .unwrap_or(found)
    }

    fn restyled(&self, recipe: &Recipe, name: &str) -> Option<String> {
        let build = discord_release();

        if build.is_empty() || !name.starts_with(DISCORD_ICONS) || name.ends_with(UPPER_LAYER) {
            return None;
        }

        let state = String::from_utf8_lossy(&self.state);

        restyled_icons::path(Path::new(&*state), &build, recipe, name)
    }

    fn font_faces(&self) -> Value {
        let active = self.active("font-pack");

        if active == "discord" || !safe_name(&active) {
            return json!({});
        }

        let Some(pack) = self.pack(FONT_PACKS, "font-pack", &active) else {
            return json!({});
        };

        let directory = text(&pack, "directory");
        let mut faces = serde_json::Map::new();

        for face in crate::app::fonts::FACES {
            let Some(value) = pack
                .get("faces")
                .and_then(|faces| faces.get(face))
                .and_then(Value::as_str)
                .filter(|value| safe_name(value))
            else {
                continue;
            };

            let file = resolve_inside(directory.as_bytes(), format!("fonts/{value}").as_bytes())
                .map(|file| String::from_utf8_lossy(&file).into_owned())
                .filter(|file| std::path::Path::new(file).is_file());
            faces.insert(
                face.into(),
                file.map_or_else(|| json!({"name": value}), |file| json!({"file": file})),
            );
        }

        let installed = if active == worn_draft::ID {
            worn_draft::changes()
        } else {
            installed_at(&directory)
        };

        json!({"id": active, "installed": installed, "faces": faces})
    }

    fn emoji_url(&self, codepoints: &str) -> String {
        if codepoints.is_empty() || codepoints.len() > 96 {
            return String::new();
        }

        let lower = codepoints.to_ascii_lowercase();

        if !lower
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        {
            return String::new();
        }

        let active = self.active("emoji-pack");

        if active == "discord" {
            return String::new();
        }

        let animate = self.animated();
        let loaded = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .loaded_emoji
            .as_deref()
            == Some(active.as_str());

        if !loaded {
            let pack = self.pack(EMOJI_PACKS, "emoji-pack", &active);
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            cache.loaded_emoji = Some(active.clone());
            cache.emoji = pack.as_ref().and_then(emoji_of).unwrap_or_default();
        }

        let cache = self
            .cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        emoji_address(&cache.emoji, &coverage_key(&lower), animate)
    }
}

fn handle<'a>(packs: *const AstralPacksHandle) -> Option<&'a AstralPacksHandle> {
    unsafe { packs.as_ref() }
}

fn string_of<'a>(data: *const c_char, length: usize) -> &'a str {
    std::str::from_utf8(bytes(data, length)).unwrap_or("")
}

pub unsafe fn astral_packs_open(
    settings: *const AstralSettingsHandle,
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
) -> *mut AstralPacksHandle {
    Box::into_raw(Box::new(AstralPacksHandle {
        settings: settings as usize,
        state: bytes(state, state_length).to_vec(),
        resources: bytes(resources, resources_length).to_vec(),
        cache: Mutex::new(Cache::default()),
    }))
}

const PACK_KIND_EMOJI: c_int = 1;
const PACK_KIND_FONT: c_int = 2;
const PACK_KIND_SOUND: c_int = 3;
const PACK_KIND_SHADER: c_int = 4;

fn pack_kind(code: c_int) -> (&'static str, &'static str) {
    match code {
        PACK_KIND_EMOJI => (EMOJI_PACKS, "emoji-pack"),
        PACK_KIND_FONT => (FONT_PACKS, "font-pack"),
        PACK_KIND_SOUND => (SOUND_PACKS, "sound-pack"),
        PACK_KIND_SHADER => (SHADERS, "shader"),
        _ => (ICON_PACKS, "icon-pack"),
    }
}

pub unsafe fn astral_packs_font_faces(packs: *const AstralPacksHandle) -> AstralRustString {
    let faces = handle(packs)
        .map(AstralPacksHandle::font_faces)
        .unwrap_or_else(|| json!({}));

    AstralRustString::new(faces.to_string().into_bytes())
}

pub unsafe fn astral_packs_shader(packs: *const AstralPacksHandle) -> Option<Value> {
    handle(packs).and_then(AstralPacksHandle::shader)
}

pub unsafe fn astral_packs_list(packs: *const AstralPacksHandle, kind: c_int) -> AstralRustString {
    let list = handle(packs)
        .map(|packs| packs.list(pack_kind(kind).0))
        .unwrap_or_default();

    AstralRustString::new(Value::Array(list).to_string().into_bytes())
}

pub unsafe fn astral_packs_select(
    packs: *const AstralPacksHandle,
    kind: c_int,
    identifier: *const c_char,
    length: usize,
) -> c_int {
    let (kind, key) = pack_kind(kind);

    c_int::from(
        handle(packs).is_some_and(|packs| packs.select(kind, key, string_of(identifier, length))),
    )
}

pub fn restyled_icons(packs: *const AstralPacksHandle) -> Vec<String> {
    handle(packs)
        .map(AstralPacksHandle::restyled_icons)
        .unwrap_or_default()
}

pub fn sound_file(packs: *const AstralPacksHandle, name: &str) -> Option<(String, f64)> {
    handle(packs)?.sound_file(name)
}

pub unsafe fn astral_packs_invalidate(packs: *const AstralPacksHandle) {
    if let Some(packs) = handle(packs) {
        packs.invalidate();
    }
}

pub unsafe fn astral_packs_icon_path(
    packs: *const AstralPacksHandle,
    name: *const c_char,
    length: usize,
) -> AstralRustString {
    AstralRustString::new(
        handle(packs)
            .map(|packs| packs.icon_path(string_of(name, length)))
            .unwrap_or_default()
            .into_bytes(),
    )
}

pub unsafe fn astral_packs_emoji_url(
    packs: *const AstralPacksHandle,
    codepoints: *const c_char,
    length: usize,
) -> AstralRustString {
    AstralRustString::new(
        handle(packs)
            .map(|packs| packs.emoji_url(string_of(codepoints, length)))
            .unwrap_or_default()
            .into_bytes(),
    )
}

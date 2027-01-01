use core::ffi::{c_char, c_int, c_void};

use serde_json::{Value, json};

use super::ffi::{collect, raw, take_json, take_optional};
use super::host;
use super::state::{App, PackKind, app, signing_key, wire};
use crate::lua::host as lua_host;

use crate::plugins::marketplace::{
    KIND_BUNDLE, KIND_EMOJI_PACK, KIND_FONT_PACK, KIND_ICON_PACK, KIND_SHADER, KIND_SOUND_PACK,
};

use crate::support::bridge::AstralRustString;
use crate::support::generated_images;

pub const DEFAULT_THEME: &str = "discord";
const MARKETPLACE_THEME: c_int = 1;
const PLUGIN_ICON_PREFIX: &str = "astral_plugin_";
const PLUGIN_ICON_PIXELS: u32 = 96;
const PLUGIN_ICON_LIMIT: usize = 16_384;
const SURFACE_COUNT: usize = 3;
const RGBA_HEX_DIGITS: usize = 8;

pub fn active(current: &App) -> String {
    current.text("astral", "theme", DEFAULT_THEME)
}

pub fn list(current: &App) -> Value {
    let (state, state_length) = raw(&current.state);
    let (resources, resources_length) = raw(&current.resources);
    take_json(unsafe {
        crate::plugins::themes::astral_themes_list(state, state_length, resources, resources_length)
    })
}

pub(super) fn colors(style: &Value, key: &str) -> Vec<u32> {
    style
        .get(key)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|value| u32::try_from(value).ok())
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn number(style: &Value, key: &str) -> f64 {
    style.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn style_tokens(style: &Value) -> Vec<(String, Option<String>, [u8; 4])> {
    style
        .get("tokens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let [name, base, color] = entry.as_array()?.as_slice() else {
                return None;
            };

            let digits = color.as_str()?.strip_prefix('#')?;
            let value = u32::from_str_radix(digits, 16)
                .ok()
                .filter(|_| digits.len() == RGBA_HEX_DIGITS)?;
            Some((
                name.as_str()?.to_owned(),
                base.as_str().map(str::to_owned),
                value.to_be_bytes(),
            ))
        })
        .collect()
}

fn apply_tokens(style: &Value) {
    match super::token_tables::apply(&style_tokens(style)) {
        Ok(0) => {}
        Ok(count) => host::log(&format!("Themed {count} Phoenix colour tokens")),
        Err(reason) => host::log(&format!("Failed to theme Phoenix colour tokens: {reason}")),
    }
}

pub fn apply_style(style: &Value) {
    use crate::wire::theme;
    apply_tokens(style);

    if lua_host::theme_elements::set(lua_host::theme_elements::parse(
        style.get("elements").unwrap_or(&Value::Null),
    )) {
        super::platform::request_decoration_refresh();
    }

    let from = colors(style, "from");
    let to = colors(style, "to");
    let gradient = colors(style, "gradient");
    let count = from.len().min(to.len());

    unsafe {
        theme::astral_wire_set_palette(from.as_ptr(), to.as_ptr(), count);
        theme::astral_wire_set_background_gradient(gradient.as_ptr(), gradient.len());
    }

    theme::astral_wire_set_scales(number(style, "radius"), number(style, "font"));
    let animation = style
        .get("animation")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let image = style
        .get("image")
        .and_then(Value::as_str)
        .filter(|image| !super::theme_picture::is_missing(image))
        .unwrap_or_default();

    let (source, animated) = if animation.is_empty() {
        (image, false)
    } else {
        (animation, true)
    };

    let opacity = number(style, "imageOpacity");
    crate::wire::backdrop::set_background(source.as_bytes(), opacity, animated);
    super::living::apply(style);
    let tint = style
        .get("tint")
        .and_then(Value::as_u64)
        .and_then(|tint| u32::try_from(tint).ok())
        .unwrap_or(0);
    theme::astral_wire_set_tint(tint, number(style, "saturation"), number(style, "neutral"));
    let surfaces = style
        .get("surfaces")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    for (index, surface) in surfaces.iter().take(SURFACE_COUNT).enumerate() {
        let color = surface
            .get("color")
            .and_then(Value::as_u64)
            .and_then(|color| u32::try_from(color).ok())
            .unwrap_or(0);

        if color != 0 {
            theme::astral_wire_set_surface_tint(
                c_int::try_from(index).unwrap_or(0),
                color,
                number(surface, "saturation"),
            );
        }
    }
}

/// Changes what is behind the chats, and nothing else of the theme.
pub(super) fn redraw_background(change: impl FnOnce()) {
    let bytes = {
        let _held = wire();
        change();
        let mut bytes = Vec::new();
        collect_backdrop(&mut bytes);
        bytes
    };

    host::deliver(&bytes);
    host::wake_tweens();
}

pub fn apply(current: &App, identifier: &str) {
    let (state, state_length) = raw(&current.state);
    let (resources, resources_length) = raw(&current.resources);
    let (pointer, length) = raw(identifier);
    let mut style = take_json(unsafe {
        crate::plugins::themes::astral_themes_select(
            current.settings_handle(),
            state,
            state_length,
            resources,
            resources_length,
            pointer,
            length,
        )
    });

    if style.is_object() {
        super::glass::follow_theme(current, &mut style);
    }

    let bytes = {
        let _held = wire();
        let themed_before = crate::wire::theme::wire_theme_active() != 0;

        if style.is_object() {
            apply_style(&style);
        }

        let themed_after = crate::wire::theme::wire_theme_active() != 0;
        let mut bytes = Vec::new();

        if themed_before || themed_after {
            collect(&mut bytes, |buffer| unsafe {
                crate::wire::theme::astral_wire_recolor(buffer)
            });
            crate::wire::backdrop::note_recolored();
        }

        collect_backdrop(&mut bytes);
        bytes
    };

    host::deliver(&bytes);
    host::wake_tweens();
}

pub fn collect_backdrop(bytes: &mut Vec<u8>) {
    collect(bytes, |buffer| unsafe {
        crate::wire::backdrop::astral_wire_refresh_backdrop(buffer)
    });
}

pub fn import_unbound(current: &App, source: &str, fallback: &str) -> Option<String> {
    let (state, state_length) = raw(&current.state);
    let (resources, resources_length) = raw(&current.resources);
    let (source_pointer, source_length) = raw(source);
    let (fallback_pointer, fallback_length) = raw(fallback);
    take_optional(unsafe {
        crate::plugins::themes::astral_themes_import_unbound(
            current.settings_handle(),
            state,
            state_length,
            resources,
            resources_length,
            source_pointer,
            source_length,
            fallback_pointer,
            fallback_length,
        )
    })
}

pub fn fetch(url: &str) -> (c_int, Vec<u8>) {
    crate::network::http::fetch(url)
}

unsafe fn marketplace_fetch(
    _: *mut c_void,
    url: *const c_char,
    length: usize,
    body: *mut AstralRustString,
) -> c_int {
    let url = String::from_utf8_lossy(crate::support::bridge::bytes(url, length)).into_owned();
    let (status, bytes) = fetch(&url);

    if !body.is_null() {
        unsafe { *body = AstralRustString::new(bytes) };
    }

    status
}

fn pack_kind(kind: c_int) -> Option<PackKind> {
    match kind {
        KIND_ICON_PACK => Some(PackKind::Icons),
        KIND_EMOJI_PACK => Some(PackKind::Emoji),
        KIND_FONT_PACK => Some(PackKind::Fonts),
        KIND_SOUND_PACK => Some(PackKind::Sounds),
        KIND_SHADER => Some(PackKind::Shaders),
        _ => None,
    }
}

unsafe fn marketplace_installed(
    _: *mut c_void,
    kind: c_int,
    identifier: *const c_char,
    length: usize,
) {
    let identifier =
        String::from_utf8_lossy(crate::support::bridge::bytes(identifier, length)).into_owned();
    let Some(current) = app() else { return };

    if let Some(pack) = pack_kind(kind) {
        super::pack_installed(current, pack, &identifier);
        return;
    }

    if kind == KIND_BUNDLE {
        super::bundles::updated(current, &identifier);
        return;
    }

    if kind == MARKETPLACE_THEME {
        if active(current) == identifier {
            apply(current, &identifier);
        }

        return;
    }

    lua_host::remove(&identifier);
    crate::plugins::data_rollback::old_version_stopped(
        &std::path::Path::new(&current.state).join("plugins"),
        &identifier,
    );
    lua_host::rescan();
}

pub fn configure_marketplace(current: &App) {
    let (state, state_length) = raw(&current.state);
    let (resources, resources_length) = raw(&current.resources);
    let (key, key_length) = raw(signing_key());

    unsafe {
        crate::plugins::marketplace::astral_marketplace_configure(
            current.settings_handle(),
            state,
            state_length,
            resources,
            resources_length,
            key,
            key_length,
            Some(marketplace_fetch),
            core::ptr::null_mut(),
            Some(marketplace_installed),
            core::ptr::null_mut(),
        );
    }
}

fn installed_addons(current: &App) -> Value {
    json!({
        "plugins": lua_host::plugins_json(),
        "themes": list(current),
        "icon-packs": crate::settings::pages::host_list("iconPacks"),
        "emoji-packs": crate::settings::pages::host_list("emojiPacks"),
        "font-packs": crate::settings::pages::host_list("fontPacks"),
        "sound-packs": crate::settings::pages::host_list("soundPacks"),
        "shaders": crate::settings::pages::host_list("shaders"),
        "bundles": super::bundles::list(current),
    })
}

fn plugin_names(installed: &Value, identifiers: &[String]) -> String {
    let named = |identifier: &String| {
        installed["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|plugin| plugin["id"].as_str() == Some(identifier))
            .and_then(|plugin| plugin["name"].as_str())
            .unwrap_or(identifier)
            .to_owned()
    };

    identifiers.iter().map(named).collect::<Vec<_>>().join(", ")
}

pub fn export_backup(current: &App) -> String {
    let installed = installed_addons(current);

    let Some(mut store) = (unsafe { crate::settings::store::store(current.settings_handle()) })
    else {
        return String::new();
    };

    let export = crate::plugins::backup::export(
        &mut store,
        crate::lua::host::api::storage(),
        crate::plugins::on_disk::Places::of_this_phone().as_ref(),
        &current.version,
        &installed,
    );
    drop(store);

    if !export.left_out.is_empty() {
        host::toast(
            crate::support::translations::tr("ASTRAL_BACKUP_LEFT_OUT"),
            &plugin_names(&installed, &export.left_out),
        );
    }

    signed_backup(current, export.text)
}

fn signed_backup(current: &App, body: String) -> String {
    use crate::plugins::backup_signature::{sign, signing_key};

    signing_key(std::path::Path::new(&current.state))
        .and_then(|key| sign(&body, &key))
        .unwrap_or(body)
}

fn backup_signature_problem(contents: &str) -> Option<String> {
    use crate::plugins::backup_signature::{Checked, check};

    match check(contents) {
        Checked::Signed { .. } => None,
        Checked::Unsigned => {
            host::toast(
                crate::support::translations::tr("ASTRAL_BACKUP_UNSIGNED"),
                "",
            );
            None
        }
        Checked::Changed => {
            Some(crate::support::translations::tr("ASTRAL_BACKUP_CHANGED").to_owned())
        }
    }
}

pub fn apply_backup(current: &App, contents: &str) -> Option<String> {
    if let Some(problem) = backup_signature_problem(contents) {
        return Some(problem);
    }

    let installed = installed_addons(current);

    let Some(mut store) = (unsafe { crate::settings::store::store(current.settings_handle()) })
    else {
        return Some("astral is not ready".to_owned());
    };

    let outcome = crate::plugins::backup::import(
        &mut store,
        crate::lua::host::api::storage(),
        crate::plugins::on_disk::Places::of_this_phone().as_ref(),
        contents.as_bytes(),
        &installed,
    );
    drop(store);

    let import = match outcome {
        Ok(import) => import,
        Err(failure) => return Some(failure.to_owned()),
    };

    restore_themes(current, &import.themes);
    crate::lua::host::exceptions::situation_changed();
    super::tweaks::apply(current);
    install_restored(&import.installs);

    for plugin in installed["plugins"].as_array().into_iter().flatten() {
        let Some(identifier) = plugin
            .get("id")
            .and_then(Value::as_str)
            .filter(|identifier| !identifier.is_empty())
        else {
            continue;
        };

        let fallback = plugin
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        lua_host::set_enabled(
            identifier,
            current.flag("plugins", &format!("{identifier}.enabled"), fallback),
        );
    }

    let restored = active(current);
    super::soft_restart_without_reload(current);

    if !import.installs.is_empty() || !import.unlisted.is_empty() {
        await_restored(current, &restored);
    }

    super::backup_restore::finish(&import.sources, import.unlisted);
    None
}

/// Keeps a restored theme chosen while the addon that has it is still being installed, which then shows it.
fn await_restored(current: &App, identifier: &str) {
    if active(current) == identifier {
        return;
    }

    current.set("astral", "theme", json!(identifier));

    if super::own_themes::listed(current, identifier).is_some() {
        apply(current, identifier);
    }
}

fn restore_themes(current: &App, themes: &[Value]) {
    for theme in themes {
        if !super::own_themes::save(current, theme) {
            host::log(&format!(
                "Failed to restore the theme {}",
                super::own_themes::text(theme, "id")
            ));
        }
    }
}

pub fn install_restored(installs: &[Value]) {
    for install in installs {
        let kind = PackageKind::parse(
            install
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        marketplace_install(
            install.get("package").unwrap_or(&Value::Null),
            kind,
            refresh_navigator(),
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Plugin,
    Theme,
    IconPack,
    EmojiPack,
    FontPack,
    SoundPack,
    Shader,
    Bundle,
}

impl PackageKind {
    pub fn parse(kind: &str) -> PackageKind {
        match kind {
            "theme" => PackageKind::Theme,
            "icon-pack" => PackageKind::IconPack,
            "emoji-pack" => PackageKind::EmojiPack,
            "font-pack" => PackageKind::FontPack,
            "sound-pack" => PackageKind::SoundPack,
            "shader" => PackageKind::Shader,
            "bundle" => PackageKind::Bundle,
            _ => PackageKind::Plugin,
        }
    }

    const fn code(self) -> c_int {
        match self {
            PackageKind::Plugin => 0,
            PackageKind::Theme => MARKETPLACE_THEME,
            PackageKind::IconPack => KIND_ICON_PACK,
            PackageKind::EmojiPack => KIND_EMOJI_PACK,
            PackageKind::FontPack => KIND_FONT_PACK,
            PackageKind::SoundPack => KIND_SOUND_PACK,
            PackageKind::Shader => KIND_SHADER,
            PackageKind::Bundle => KIND_BUNDLE,
        }
    }
}

pub type Changed = std::sync::Arc<dyn Fn() + Send + Sync>;

pub fn refresh_navigator() -> Changed {
    std::sync::Arc::new(super::refresh_settings)
}

unsafe fn notify_changed(context: *mut c_void) {
    if let Some(changed) = unsafe { context.cast::<Changed>().as_ref() } {
        changed();
    }
}

unsafe fn release_changed(context: *mut c_void) {
    if !context.is_null() {
        drop(unsafe { Box::from_raw(context.cast::<Changed>()) });
    }
}

fn changed_context(changed: Changed) -> *mut c_void {
    Box::into_raw(Box::new(changed)).cast()
}

pub fn marketplace_install(package: &Value, kind: PackageKind, changed: Changed) {
    let json = host::json_text(package);
    let (pointer, length) = raw(&json);

    unsafe {
        crate::plugins::marketplace::astral_marketplace_install(
            pointer,
            length,
            kind.code(),
            Some(notify_changed),
            changed_context(changed),
            Some(release_changed),
        );
    }
}

pub fn marketplace_refresh(changed: Changed) {
    unsafe {
        crate::plugins::marketplace::astral_marketplace_refresh(
            Some(notify_changed),
            changed_context(changed),
            Some(release_changed),
        )
    };
}

const GENERATED_IMAGES_KEPT: usize = 128;

fn prune_generated_images(directory: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    let files: Vec<std::path::PathBuf> = entries.flatten().map(|entry| entry.path()).collect();

    if files.len() <= GENERATED_IMAGES_KEPT {
        return;
    }

    for file in files {
        let registered = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| generated_images::image(stem).is_some());

        if !registered {
            let _ = std::fs::remove_file(file);
        }
    }
}

pub fn generated_image_path(name: &str) -> String {
    if !generated_images::is_name(name) {
        return String::new();
    }

    if let Some(picture) = super::theme_picture::path(name) {
        return picture.to_string_lossy().into_owned();
    }

    let Some(current) = app() else {
        return String::new();
    };

    let directory = std::path::Path::new(&current.state).join("plugin-images");
    let path = directory.join(format!("{name}.png"));

    if path.is_file() {
        return path.to_string_lossy().into_owned();
    }

    let Some(png) = generated_images::image(name) else {
        return String::new();
    };

    prune_generated_images(&directory);
    let written = std::fs::create_dir_all(&directory).is_ok()
        && crate::support::files::write_atomically(&path, &png);

    if written {
        path.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

pub fn plugin_icon_path(name: &str) -> String {
    let Some(identifier) = name.strip_prefix(PLUGIN_ICON_PREFIX) else {
        return String::new();
    };

    if !crate::plugins::package::valid_plugin_identifier(identifier) {
        return String::new();
    }

    let Some(current) = app() else {
        return String::new();
    };

    let plugins = lua_host::plugins_json();

    let Some(plugin) = plugins
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin.get("id").and_then(Value::as_str) == Some(identifier))
    else {
        return String::new();
    };

    let svg = plugin
        .get("iconSvg")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if svg.is_empty() || svg.len() > PLUGIN_ICON_LIMIT {
        return String::new();
    }

    let directory = format!("{}/plugin-icons", current.state);
    let source = format!("{directory}/{identifier}.svg");
    let image = format!("{directory}/{identifier}@3x.png");
    let current_source = std::fs::read_to_string(&source).is_ok_and(|cached| cached == svg);

    if current_source && std::path::Path::new(&image).is_file() {
        return image;
    }

    let Some(png) = crate::render::svg::png(svg.as_bytes(), PLUGIN_ICON_PIXELS, PLUGIN_ICON_PIXELS)
    else {
        return String::new();
    };

    let written = std::fs::create_dir_all(&directory).is_ok()
        && crate::support::files::write_atomically(std::path::Path::new(&image), &png)
        && crate::support::files::write_atomically(std::path::Path::new(&source), svg.as_bytes());
    if written { image } else { String::new() }
}

pub fn plugin_icon_uri(plugin: &Value) -> Option<String> {
    let identifier = plugin.get("id").and_then(Value::as_str).unwrap_or_default();
    let svg = plugin
        .get("iconSvg")
        .and_then(Value::as_str)
        .unwrap_or_default();
    (!svg.is_empty() && crate::plugins::package::valid_plugin_identifier(identifier))
        .then(|| format!("res://{PLUGIN_ICON_PREFIX}{identifier}"))
}

const SNOWFLAKE_LENGTHS: core::ops::RangeInclusive<usize> = 15..=20;
const DEFAULT_AVATARS: usize = 6;

pub fn author_avatar(user_id: &str, index: usize) -> String {
    let fallback = format!(
        "https://cdn.discordapp.com/embed/avatars/{}.png",
        index % DEFAULT_AVATARS
    );

    if !SNOWFLAKE_LENGTHS.contains(&user_id.len())
        || !user_id.bytes().all(|byte| byte.is_ascii_digit())
    {
        return fallback;
    }

    let Some(avatar) = crate::discord::cache::user(user_id)
        .and_then(|user| {
            user.get("avatar")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .filter(|avatar| !avatar.is_empty())
    else {
        return fallback;
    };

    format!("https://cdn.discordapp.com/avatars/{user_id}/{avatar}.png?size=64")
}

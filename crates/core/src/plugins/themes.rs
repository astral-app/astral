use core::ffi::c_char;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use super::{bundles, worn_draft};
use crate::settings::store::{AstralSettingsHandle, store as settings_store};
use crate::support::bridge::{AstralRustString, bytes, optional, path};

use crate::support::files::{
    join_path, list_directory, read_text, resolve_inside, write_atomically,
};

use crate::support::toml_json;
use crate::support::translations::tr;
use crate::wire::theme::astral_wire_surface_of;

const RGB_HEX_LENGTH: usize = 6;
const ARGB_HEX_LENGTH: usize = 8;

const DISCORD_BLURPLE: u32 = 0xFF58_65F2;
const SURFACE_BACKGROUNDS: usize = 0;
const SURFACE_TEXT: usize = 1;
const SURFACE_ACCENTS: usize = 2;
const SURFACE_NAMES: [&str; 3] = ["backgrounds", "text", "accents"];

fn text(object: &Value, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn background_url(background: &Value, key: &str) -> String {
    let url = text(background, key);

    if url.starts_with("https://") || crate::app::theme_picture::local_name(&url).is_some() {
        url
    } else {
        String::new()
    }
}

fn object(parent: &Value, key: &str) -> Value {
    parent
        .get(key)
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()))
}

fn number(parent: &Value, key: &str) -> f64 {
    parent.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

pub(crate) fn color(hex: &str) -> u32 {
    let hex = hex.strip_prefix('#').unwrap_or(hex);

    let full = if hex.len() == RGB_HEX_LENGTH {
        format!("FF{hex}")
    } else {
        hex.to_owned()
    };

    if full.len() != ARGB_HEX_LENGTH || !full.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return 0;
    }

    u32::from_str_radix(&full, 16).unwrap_or(0)
}

fn argb(value: &str) -> String {
    let normalised = super::css_color::parse(value);
    let hex = normalised.as_deref().unwrap_or(value);
    let hex = hex.strip_prefix('#').unwrap_or(hex);

    match hex.len() {
        RGB_HEX_LENGTH => format!("FF{hex}"),
        ARGB_HEX_LENGTH if hex.is_ascii() => format!("{}{}", &hex[6..], &hex[..6]),
        _ => String::new(),
    }
}

fn semantic(entry: &Value, theme: &str, raw: &Value) -> u32 {
    let Some([name, opacity]) = entry
        .get(theme)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    else {
        return 0;
    };

    let (Some(name), Some(opacity)) = (name.as_str(), opacity.as_f64()) else {
        return 0;
    };

    let base = color(&argb(&text(raw, name)));
    let alpha = (f64::from(base >> 24) * opacity.clamp(0.0, 1.0)).round() as u32;
    (base & 0xFF_FFFF) | (alpha << 24)
}

fn is_light(color: u32) -> bool {
    let [_, red, green, blue] = color.to_be_bytes().map(u16::from);

    red.max(green).max(blue) + red.min(green).min(blue) > 0xFF
}

fn dark_schemes(raw: &Value, tokens: &Value) -> HashSet<u32> {
    entries(tokens)
        .flat_map(|(_, entry)| ["dark", "ash", "onyx"].map(|base| semantic(entry, base, raw)))
        .filter(|color| !is_light(*color))
        .collect()
}

pub fn theme_style(theme: &Value, raw: &Value, tokens: &Value) -> Value {
    let mut mapped: BTreeMap<u32, u32> = BTreeMap::new();

    for (key, value) in entries(&object(theme, "colors")) {
        let (from, to) = (color(key), value.as_str().map_or(0, color));

        if from != 0 && to != 0 {
            mapped.insert(from, to);
        }
    }

    let original = mapped.clone();
    let on_dark = dark_schemes(raw, tokens);

    for (_, entry) in entries(tokens) {
        let Some(to) = original.get(&semantic(entry, "dark", raw)) else {
            continue;
        };

        for base in ["ash", "onyx", "light"] {
            let source = semantic(entry, base, raw);

            let turns_light = base == "light" && on_dark.contains(&source) && is_light(*to);

            if source != 0 && !turns_light {
                mapped.entry(source).or_insert(*to);
            }
        }
    }

    let background = object(theme, "background");
    let gradient: Vec<u32> = background
        .get("gradient")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|stop| stop.as_str().map_or(0, color))
        .filter(|stop| *stop != 0)
        .collect();
    let tint = object(theme, "tint");
    let surfaces: Vec<Value> = SURFACE_NAMES
        .iter()
        .map(|name| {
            let surface = object(&tint, name);
            json!({"color": color(&text(&surface, "color")), "saturation": number(&surface, "saturation")})
        })
        .collect();
    json!({
        "from": mapped.keys().collect::<Vec<_>>(),
        "to": mapped.values().collect::<Vec<_>>(),
        "gradient": gradient,
        "image": background_url(&background, "image"),
        "animation": background_url(&background, "animation"),
        "imageOpacity": number(&background, "opacity"),
        "living": living(&object(theme, "living")),
        "radius": number(&object(theme, "radius"), "scale"),
        "font": number(&object(theme, "font"), "scale"),
        "tint": color(&text(&tint, "color")),
        "saturation": number(&tint, "saturation"),
        "neutral": number(&tint, "neutral"),
        "surfaces": surfaces,
        "tokens": token_overrides(&object(theme, "tokens")),
        "elements": element_rules(theme),
        "glass": glass(&object(theme, "glass")),
    })
}

fn living(table: &Value) -> Value {
    let colors: Vec<u32> = table
        .get("colors")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| entry.as_str().map_or(0, color))
        .filter(|entry| *entry != 0)
        .collect();

    json!({
        "scene": text(table, "scene"),
        "colors": colors,
        "speed": number(table, "speed"),
        "opacity": number(table, "opacity"),
    })
}

fn glass(table: &Value) -> Value {
    json!({ "style": text(table, "style"), "tint": color(&text(table, "tint")) })
}

const ELEMENT_COLORS: [&str; 3] = ["background", "text_color", "border_color"];

fn element_rules(theme: &Value) -> Vec<Value> {
    theme
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|rule| {
            let mut converted = rule.clone();

            for key in ELEMENT_COLORS {
                if let Some(hex) = rule.get(key).and_then(Value::as_str) {
                    converted.insert(key.to_owned(), json!(color(hex)));
                }
            }

            Value::Object(converted)
        })
        .collect()
}

fn token_color(value: &Value) -> Option<String> {
    let text = super::css_color::parse(value.as_str()?)?;
    let digits = text.strip_prefix('#').unwrap_or(&text).to_ascii_lowercase();

    match digits.len() {
        RGB_HEX_LENGTH => Some(format!("#{digits}ff")),
        ARGB_HEX_LENGTH => Some(format!("#{digits}")),
        _ => None,
    }
}

fn imported_token(name: &str, replacement: &Value) -> String {
    let valid = name
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
    let css = |value: &Value| value.as_str().and_then(super::css_color::parse);

    let bases: Vec<(&str, String)> = match replacement {
        Value::Array(values) => {
            let dark = values.first().and_then(css);
            let light = values.get(1).and_then(css);
            ["ash", "dark", "onyx"]
                .into_iter()
                .filter_map(|base| Some((base, dark.clone()?)))
                .chain(light.map(|light| ("light", light)))
                .collect()
        }
        other => css(other).map(|all| vec![("", all)]).unwrap_or_default(),
    };

    if !valid || bases.is_empty() {
        return String::new();
    }

    let mut section = format!("\n[tokens.{name}]\n");

    for (base, value) in bases {
        let key = if base.is_empty() { "all" } else { base };
        section.push_str(&format!("{key} = '{value}'\n"));
    }

    section
}

fn token_overrides(table: &Value) -> Vec<Value> {
    let mut found = Vec::new();

    for (name, value) in entries(table) {
        if let Some(color) = token_color(value) {
            found.push(json!([name, Value::Null, color]));
            continue;
        }

        for (base, color) in entries(value) {
            if let Some(color) = token_color(color) {
                let base = if base == "all" {
                    Value::Null
                } else {
                    Value::String(base.clone())
                };

                found.push(json!([name, base, color]));
            }
        }
    }

    found
}

fn slug(name: &str) -> String {
    let mut result = String::new();

    for character in name.bytes().map(|byte| byte.to_ascii_lowercase()) {
        if character.is_ascii_alphanumeric() {
            result.push(character as char);
        } else if !result.is_empty() && !result.ends_with('-') {
            result.push('-');
        }
    }

    if result.ends_with('-') {
        result.pop();
    }

    if result.is_empty() {
        "imported".to_owned()
    } else {
        result
    }
}

struct Themes<'a> {
    state: &'a [u8],
    resources: &'a [u8],
}

impl Themes<'_> {
    fn path(&self, joined: &[u8]) -> std::path::PathBuf {
        path(joined.as_ptr().cast(), joined.len()).to_path_buf()
    }

    fn directory(&self) -> Vec<u8> {
        join_path(self.state, b"themes")
    }

    fn list(&self) -> Vec<Value> {
        let mut result = vec![
            json!({"id": "discord", "name": "Discord", "description": tr("ASTRAL_DISCORD_COLORS"), "colors": {}, "bundled": true}),
        ];
        let mut seen: HashSet<String> = HashSet::from(["discord".to_owned()]);

        for root in [self.state, self.resources] {
            let folder = join_path(root, b"themes");

            for name in list_directory(&self.path(&folder)) {
                if !name.ends_with(b".toml") || name.len() <= 5 {
                    continue;
                }

                let Some(file) = resolve_inside(&folder, &name) else {
                    continue;
                };

                if let Some(theme) = self
                    .read(&file, root == self.resources)
                    .map(bundles::standalone)
                    && seen.insert(text(&theme, "id"))
                {
                    result.push(theme);
                }
            }
        }

        for bundle in bundles::installed(self.state, self.resources) {
            let file = join_path(&bundle.directory, b"theme.toml");

            if let Some(mut theme) = self.read(&file, bundle.bundled)
                && bundles::label(&mut theme, &bundle)
                && seen.insert(text(&theme, "id"))
            {
                result.push(theme);
            }
        }

        result
    }

    fn read(&self, file: &[u8], bundled: bool) -> Option<Value> {
        let contents = read_text(&self.path(file))?;
        let mut theme = toml_json::parse(std::str::from_utf8(&contents).ok()?)?;

        if text(&theme, "id").is_empty()
            || text(&theme, "name").is_empty()
            || !theme.get("colors").is_some_and(Value::is_object)
        {
            return None;
        }

        theme["path"] = Value::String(String::from_utf8_lossy(file).into_owned());
        theme["bundled"] = Value::Bool(bundled);
        Some(theme)
    }

    fn palette(&self, name: &str) -> Value {
        let file = join_path(
            self.resources,
            format!("palettes/discord-{name}.toml").as_bytes(),
        );
        read_text(&self.path(&file))
            .and_then(|source| String::from_utf8(source).ok())
            .and_then(|source| toml_json::parse(&source))
            .map_or_else(
                || Value::Object(Map::new()),
                |parsed| object(&parsed, "colors"),
            )
    }

    fn style(&self, theme: &Value) -> Value {
        theme_style(theme, &self.palette("raw"), &self.palette("semantic"))
    }

    /// The draft that is shown while `wanted` stays the chosen theme. Another choice ends the draft.
    fn worn_instead_of(
        &self,
        settings: *const AstralSettingsHandle,
        wanted: &str,
    ) -> Option<Value> {
        let chosen = unsafe { settings_store(settings) }
            .and_then(|mut store| store.get_string("astral", "theme"))
            .unwrap_or_else(|| "discord".to_owned());

        if chosen != wanted {
            worn_draft::give_way(worn_draft::THEME);
        }

        worn_draft::theme(&self.path(self.state))
    }

    unsafe fn import_unbound(
        &self,
        settings: *const AstralSettingsHandle,
        source: &[u8],
        fallback: &str,
    ) -> Option<&'static str> {
        let Ok(parsed) = serde_json::from_slice::<Value>(source) else {
            return Some("not an Unbound theme");
        };

        if !parsed.is_object() {
            return Some("not an Unbound theme");
        }

        let pick = |first: &str, second: &str| {
            let value = object(&parsed, first);

            if value.as_object().is_some_and(Map::is_empty) {
                object(&parsed, second)
            } else {
                value
            }
        };

        let raw = pick("raw", "rawColors");
        let tokens = pick("semantic", "semanticColors");

        if raw.as_object().is_some_and(Map::is_empty)
            && tokens.as_object().is_some_and(Map::is_empty)
        {
            return Some("the theme has no raw or semantic colours to convert");
        }

        let base = self.palette("raw");
        let semantics = self.palette("semantic");
        let mut colors: BTreeMap<u32, u32> = BTreeMap::new();

        for (name, replacement) in entries(&raw) {
            let from = color(&argb(&text(&base, name)));
            let to = replacement.as_str().map_or(0, |value| color(&argb(value)));

            if from != 0 && to != 0 && from != to {
                colors.insert(from, to);
            }
        }

        let mut overrides = String::new();

        for (name, replacement) in entries(&tokens) {
            overrides.push_str(&imported_token(name, replacement));
            let from = semantic(&object(&semantics, name), "dark", &base);

            let value = match replacement {
                Value::Array(values) => values.first().cloned().unwrap_or(Value::Null),
                other => other.clone(),
            };

            let to = value.as_str().map_or(0, |value| color(&argb(value)));

            if from != 0 && to != 0 && from != to {
                colors.insert(from, to);
            }
        }

        if colors.is_empty() && overrides.is_empty() {
            return Some("none of the theme's colours match Discord's palette");
        }

        let mut name = text(&parsed, "name");

        if name.is_empty() {
            name = fallback.to_owned();
        }

        let from_css = text(&parsed, "format") == "css";
        let identifier = format!(
            "{}-{}",
            if from_css { "css" } else { "unbound" },
            slug(&name)
        );

        let description = match text(&parsed, "description") {
            given if !given.is_empty() => given,
            _ if from_css => "Imported from a Vencord or BetterDiscord theme".to_owned(),
            _ => "Imported from an Unbound theme".to_owned(),
        };

        let mut out = format!(
            "id = {}\nname = {}\nversion = '0.0.1'\ndescription = {}\n\n[colors]\n",
            Value::String(identifier.clone()),
            Value::String(name),
            Value::String(description)
        );
        let mut tints = [0u32; 3];
        let mut chroma = [0f64; 3];

        for (from, to) in &colors {
            out.push_str(&format!("{from:08X} = '{to:08X}'\n"));
            let rgb = [(to >> 16) & 255, (to >> 8) & 255, to & 255];
            let mut score =
                f64::from(rgb.iter().max().unwrap_or(&0) - rgb.iter().min().unwrap_or(&0)) / 255.0;

            if *from == DISCORD_BLURPLE {
                score += 1.0;
            }

            let surface = (astral_wire_surface_of(*from).max(0) as usize).min(2);

            if score > chroma[surface] {
                tints[surface] = *to;
                chroma[surface] = score;
            }
        }

        let tint = [
            tints[SURFACE_ACCENTS],
            tints[SURFACE_BACKGROUNDS],
            tints[SURFACE_TEXT],
        ]
        .into_iter()
        .find(|tint| *tint != 0)
        .unwrap_or(0);

        if tint != 0 {
            out.push_str(&format!(
                "\n[tint]\ncolor = '#{:06X}'\nsaturation = 0.4\nneutral = 0.3\n",
                tint & 0xFF_FFFF
            ));
        }

        let background = object(&parsed, "background");
        let url = text(&background, "url");

        if url.starts_with("https://") {
            let opacity = background
                .get("opacity")
                .and_then(Value::as_f64)
                .filter(|value| *value > 0.0)
                .unwrap_or(1.0);
            out.push_str(&format!(
                "\n[background]\nimage = {}\nopacity = {opacity}\n",
                Value::String(url)
            ));
        }

        if tints[SURFACE_BACKGROUNDS] != 0 && chroma[SURFACE_BACKGROUNDS] > 0.03 {
            out.push_str(&format!(
                "\n[tint.backgrounds]\ncolor = '#{:06X}'\nsaturation = 0.35\n",
                tints[SURFACE_BACKGROUNDS] & 0xFF_FFFF
            ));
        }

        if tints[SURFACE_TEXT] != 0 && chroma[SURFACE_TEXT] > 0.03 {
            out.push_str(&format!(
                "\n[tint.text]\ncolor = '#{:06X}'\nsaturation = 0.4\n",
                tints[SURFACE_TEXT] & 0xFF_FFFF
            ));
        }

        out.push_str(&overrides);

        let directory = self.directory();
        let target = join_path(&directory, format!("{identifier}.toml").as_bytes());
        let _ = std::fs::create_dir_all(self.path(&directory));

        if !Path::new(&self.path(&directory)).is_dir()
            || !write_atomically(&self.path(&target), out.as_bytes())
        {
            return Some("could not save the theme");
        }

        let Some(mut store) = (unsafe { settings_store(settings) }) else {
            return Some("could not select the imported theme");
        };

        store.set("astral", "theme", Value::String(identifier));

        if !store.save() {
            return Some("could not select the imported theme");
        }

        None
    }
}

fn themes<'a>(
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
) -> Themes<'a> {
    Themes {
        state: bytes(state, state_length),
        resources: bytes(resources, resources_length),
    }
}

pub unsafe fn astral_themes_list(
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
) -> AstralRustString {
    AstralRustString::new(
        Value::Array(themes(state, state_length, resources, resources_length).list())
            .to_string()
            .into_bytes(),
    )
}

pub unsafe fn astral_themes_select(
    settings: *const AstralSettingsHandle,
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
    identifier: *const c_char,
    identifier_length: usize,
) -> AstralRustString {
    let themes = themes(state, state_length, resources, resources_length);
    let wanted = std::str::from_utf8(bytes(identifier, identifier_length)).unwrap_or("");

    if let Some(draft) = themes.worn_instead_of(settings, wanted) {
        return AstralRustString::new(themes.style(&draft).to_string().into_bytes());
    }

    let list = themes.list();
    let selected = list
        .iter()
        .rev()
        .find(|theme| text(theme, "id") == wanted)
        .unwrap_or(&list[0]);
    let style = themes.style(selected);

    if let Some(mut store) = unsafe { settings_store(settings) }
        && store.set("astral", "theme", Value::String(text(selected, "id")))
    {
        store.save();
    }

    AstralRustString::new(style.to_string().into_bytes())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn astral_themes_import_unbound(
    settings: *const AstralSettingsHandle,
    state: *const c_char,
    state_length: usize,
    resources: *const c_char,
    resources_length: usize,
    source: *const c_char,
    source_length: usize,
    fallback: *const c_char,
    fallback_length: usize,
) -> AstralRustString {
    let themes = themes(state, state_length, resources, resources_length);
    let fallback = std::str::from_utf8(bytes(fallback, fallback_length)).unwrap_or("Imported");
    let error = unsafe { themes.import_unbound(settings, bytes(source, source_length), fallback) };
    optional(error.map(|error| error.as_bytes().to_vec()))
}

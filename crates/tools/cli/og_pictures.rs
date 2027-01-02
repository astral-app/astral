use std::path::{Path, PathBuf};

use astral_tools_checks::site_addons::{plugin_icon_file, theme_details};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::repo;

const TILE_PIXELS: u32 = 192;
const PREVIEW_WIDTH: u32 = 1200;
const PREVIEW_HEIGHT: u32 = 420;
const PACK_ICONS: usize = 24;
const PACK_COLUMNS: usize = 12;
const SURFACE: &str = "#1A1321";
const TINTS: [&str; 4] = ["#9CB9F7", "#BCABF9", "#DCA0E6", "#F5A8C8"];
const VIOLET: &str = TINTS[1];

const PALETTE: &str = "<path d='M12 3a9 9 0 1 0 0 18c1.1 0 1.5-.8 1.5-1.6 0-1.2-1-1.6-1-2.6 0-.9.7-1.3 1.6-1.3H16a5 5 0 0 0 5-5c0-4.1-4-7.5-9-7.5Z'/><circle cx='7.5' cy='11' r='1'/><circle cx='10' cy='7' r='1'/><circle cx='15' cy='7.5' r='1'/>";
const BOX: &str = "<path d='M3 7.5 12 3l9 4.5v9L12 21l-9-4.5Z'/><path d='m3 7.5 9 4.5 9-4.5'/><path d='M12 12v9'/>";
const SPEAKER: &str = "<path d='M4 9.5h3.5L12 5.5v13l-4.5-4H4Z'/><path d='M16 9a4 4 0 0 1 0 6'/><path d='M18.5 6.5a7.5 7.5 0 0 1 0 11'/>";
const SPARKLE: &str =
    "<path d='M12 3c.6 4.2 2.8 6.4 7 7-4.2.6-6.4 2.8-7 7-.6-4.2-2.8-6.4-7-7 4.2-.6 6.4-2.8 7-7Z'/>";
const LETTERS: &str = "<path d='m3 18 4.5-12L12 18'/><path d='M4.5 14h6'/><circle cx='17' cy='14.5' r='3.5'/><path d='M20.5 11v7'/>";
const GRID: &str = "<rect x='4' y='4' width='6.5' height='6.5' rx='1.5'/><rect x='13.5' y='4' width='6.5' height='6.5' rx='1.5'/><rect x='4' y='13.5' width='6.5' height='6.5' rx='1.5'/><rect x='13.5' y='13.5' width='6.5' height='6.5' rx='1.5'/>";
const SMILE: &str = "<circle cx='12' cy='12' r='9'/><path d='M8.5 14a4 4 0 0 0 7 0'/><path d='M9 9.5v.01'/><path d='M15 9.5v.01'/>";
const PLUG: &str = "<path d='M9 3v5'/><path d='M15 3v5'/><path d='M6 8h12v3a6 6 0 0 1-12 0Z'/><path d='M12 17v4'/>";

/// The colour the website gives an addon's tile, as `tintOf` and addons.css choose it.
pub fn tint_of(identifier: &str) -> &'static str {
    let hash = identifier.encode_utf16().fold(0_u32, |value, unit| {
        value.wrapping_mul(31).wrapping_add(u32::from(unit))
    });

    match hash % 8 {
        0 | 6 => TINTS[0],
        1 | 7 => TINTS[1],
        2 | 4 => TINTS[2],
        _ => TINTS[3],
    }
}

fn data_uri(path: &Path) -> Option<String> {
    let kind = match path.extension()?.to_str()? {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    let bytes = std::fs::read(path).ok()?;

    Some(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}

fn tile(tint: &str, glyph: &str) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 96 96'><rect width='96' height='96' rx='22' fill='{SURFACE}'/><rect width='96' height='96' rx='22' fill='{tint}' fill-opacity='.2'/>{glyph}</svg>"
    )
}

fn masked(picture: &str, tint: &str) -> String {
    format!(
        "<mask id='m' mask-type='alpha'><image href='{picture}' x='23' y='23' width='50' height='50'/></mask><rect width='96' height='96' fill='{tint}' mask='url(#m)'/>"
    )
}

fn stroked(paths: &str, tint: &str) -> String {
    format!(
        "<g transform='translate(21 21) scale(2.25)' fill='none' stroke='{tint}' stroke-width='1.9' stroke-linecap='round' stroke-linejoin='round'>{paths}</g>"
    )
}

pub fn tile_svg(section: &str, identifier: &str, entry: &toml::Value) -> String {
    let paths = match section {
        "themes" => PALETTE,
        "bundles" => BOX,
        "sound-packs" => SPEAKER,
        "shaders" => SPARKLE,
        "font-packs" => LETTERS,
        "icon-packs" => GRID,
        "emoji-packs" => SMILE,
        _ => {
            let tint = tint_of(identifier);
            let picture = serde_json::to_value(entry)
                .ok()
                .and_then(|entry| plugin_icon_file(&entry, &folder_of(&entry)))
                .and_then(|icon| data_uri(&icon));

            return match picture {
                Some(picture) => tile(tint, &masked(&picture, tint)),
                None => tile(tint, &stroked(PLUG, tint)),
            };
        }
    };
    let tint = theme_of(section, entry)
        .and_then(|theme| theme["accent"].as_str().map(str::to_owned))
        .unwrap_or_else(|| VIOLET.to_owned());

    tile(&tint, &stroked(paths, &tint))
}

fn folder_of(entry: &Value) -> PathBuf {
    repo::path(&[entry["folder"]
        .as_str()
        .or_else(|| entry["base"].as_str())
        .unwrap_or_default()])
}

fn addon_path(entry: &toml::Value) -> Option<PathBuf> {
    let base = entry.get("base")?.as_str()?;

    Some(repo::path(&["packages", "addons", base]))
}

fn theme_of(section: &str, entry: &toml::Value) -> Option<Value> {
    let path = addon_path(entry)?;

    let file = match section {
        "themes" => path,
        "bundles" => path.join("theme.toml"),
        _ => return None,
    };

    file.is_file().then(|| theme_details(&file))
}

fn message(y: u32, name: u32, lines: &[u32], accent: &str, title: &str, body: &str) -> String {
    let written: String = lines
        .iter()
        .zip(0_u32..)
        .map(|(width, line)| {
            format!(
                "<rect x='150' y='{}' width='{width}' height='16' rx='8' fill='{body}' fill-opacity='.75'/>",
                y + 38 + line * 30
            )
        })
        .collect();

    format!(
        "<circle cx='92' cy='{}' r='34' fill='{accent}'/><rect x='150' y='{y}' width='{name}' height='20' rx='10' fill='{title}'/>{written}",
        y + 32
    )
}

/// A chat in the theme's own colours.
pub fn theme_svg(theme: &Value) -> String {
    let swatches: Vec<&str> = theme["swatches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let color = |at: usize, otherwise: &'static str| swatches.get(at).copied().unwrap_or(otherwise);
    let accent = theme["accent"].as_str().unwrap_or("#5865F2");
    let title = color(1, "#FBFBFB");
    let body = color(2, "#EFEFF1");
    let gradient = |at: usize| theme["gradient"][at].as_str();
    let from = gradient(0).unwrap_or(SURFACE);
    let to = gradient(1).unwrap_or(from);
    let dots: String = swatches
        .iter()
        .take(8)
        .zip(0_u32..)
        .map(|(swatch, place)| {
            format!(
                "<circle cx='{}' cy='364' r='18' fill='{swatch}' stroke='#FFFFFF' stroke-opacity='.18' stroke-width='2'/>",
                1020 - place * 48
            )
        })
        .collect();

    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {PREVIEW_WIDTH} {PREVIEW_HEIGHT}'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'><stop offset='0' stop-color='{from}'/><stop offset='1' stop-color='{to}'/></linearGradient></defs><rect width='{PREVIEW_WIDTH}' height='{PREVIEW_HEIGHT}' fill='url(#g)'/>{first}{second}<rect x='58' y='332' width='560' height='64' rx='32' fill='{title}' fill-opacity='.09'/><rect x='92' y='356' width='210' height='16' rx='8' fill='{body}' fill-opacity='.4'/><circle cx='660' cy='364' r='30' fill='{accent}'/>{dots}</svg>",
        first = message(44, 180, &[620, 430], accent, title, body),
        second = message(188, 240, &[760], accent, title, body),
    )
}

fn icon_pack_svg(folder: &Path) -> Option<String> {
    let mut icons: Vec<PathBuf> = std::fs::read_dir(folder.join("icons"))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("ic_mana_"))
        })
        .collect();
    icons.sort();
    let every = (icons.len() / PACK_ICONS).max(1);
    let drawn: String = icons
        .iter()
        .step_by(every)
        .take(PACK_ICONS)
        .filter_map(|icon| data_uri(icon))
        .enumerate()
        .map(|(place, picture)| {
            format!(
                "<image href='{picture}' x='{}' y='{}' width='56' height='56'/>",
                42 + place % PACK_COLUMNS * 96,
                118 + place / PACK_COLUMNS * 128
            )
        })
        .collect();

    Some(format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {PREVIEW_WIDTH} {PREVIEW_HEIGHT}'><rect width='{PREVIEW_WIDTH}' height='{PREVIEW_HEIGHT}' fill='{SURFACE}'/>{drawn}</svg>"
    ))
}

pub fn preview_svg(section: &str, entry: &toml::Value) -> Option<String> {
    if section == "icon-packs" {
        return icon_pack_svg(&addon_path(entry)?);
    }

    theme_of(section, entry).map(|theme| theme_svg(&theme))
}

fn write(path: &Path, svg: &str, width: u32, height: u32) -> Result<(), String> {
    let picture = astral_graphics::svg::png(svg.as_bytes(), width, height)
        .ok_or_else(|| format!("Failed to draw {}", path.display()))?;

    std::fs::write(path, picture)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

/// Draws the pictures Discord shows for a link to an addon: its tile, and what a theme or icon pack looks like.
pub fn draw(
    section: &str,
    identifier: &str,
    entry: &toml::Value,
    output: &Path,
) -> Result<(), String> {
    write(
        &output.join(format!("{identifier}-tile.png")),
        &tile_svg(section, identifier, entry),
        TILE_PIXELS,
        TILE_PIXELS,
    )?;

    match preview_svg(section, entry) {
        Some(preview) => write(
            &output.join(format!("{identifier}-preview.png")),
            &preview,
            PREVIEW_WIDTH,
            PREVIEW_HEIGHT,
        ),
        None => Ok(()),
    }
}

use std::path::Path;

use astral_core::settings::listing_page::{moment_place, sound_moment, sound_title};
use astral_core::support::translations::tr;
use astral_graphics::svg;
use astral_tools_checks::site_addons::SOUND_EXTENSIONS;
use astral_tools_checks::sound_levels;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

use crate::render::{Fonts, png};

const SCALE: f32 = 2.0;
const PADDING: f64 = 16.0;
const GAP: f64 = 8.0;
const BACKGROUND: &str = "#1A1321";
const TILE: u32 = 0xFF2A_2232;
const WORDS: u32 = 0xFFE9_E4F0;
const INSET: f64 = 12.0;
const EDGE: f64 = 8.0;
const BAR: f64 = 0.6;
const LINE: f64 = 17.0;

pub struct Shape {
    pub width: f64,
    pub height: f64,
    pub columns: usize,
    pub rows: usize,
}

pub const CARD: Shape = Shape {
    width: 600.0,
    height: 315.0,
    columns: 2,
    rows: 4,
};

pub const SCREEN: Shape = Shape {
    width: 295.0,
    height: 640.0,
    columns: 1,
    rows: 10,
};

struct Sound {
    words: String,
    levels: Vec<u8>,
}

fn read(folder: &Path) -> Vec<Sound> {
    let mut files: Vec<_> = std::fs::read_dir(folder.join("sounds"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort_by_key(|file| {
        let name = file.file_stem().and_then(|name| name.to_str());
        name.map_or(usize::MAX, moment_place)
    });

    files
        .iter()
        .filter_map(|file| {
            let kind = file.extension()?.to_str()?;
            let name = file.file_stem()?.to_str()?;
            SOUND_EXTENSIONS.contains(&kind).then_some(())?;

            Some(Sound {
                words: sound_moment(name)
                    .map_or_else(|| sound_title(name), |(_, moment)| tr(moment).to_owned()),
                levels: sound_levels::heard(file)?.levels,
            })
        })
        .collect()
}

struct Place {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

fn places(count: usize, shape: &Shape) -> Vec<Place> {
    let gaps = |count: usize| GAP * (count - 1) as f64;
    let rows = count.div_ceil(shape.columns).clamp(1, shape.rows);
    let width = (shape.width - 2.0 * PADDING - gaps(shape.columns)) / shape.columns as f64;
    let height = (shape.height - 2.0 * PADDING - gaps(rows)) / rows as f64;

    (0..count.min(rows * shape.columns))
        .map(|place| Place {
            left: PADDING + (width + GAP) * (place % shape.columns) as f64,
            top: PADDING + (height + GAP) * (place / shape.columns) as f64,
            width,
            height,
        })
        .collect()
}

fn tile(sound: &Sound, place: &Place) -> String {
    let Place {
        left,
        top,
        width,
        height,
    } = *place;
    let step = (width - 2.0 * INSET) / sound.levels.len().max(1) as f64;
    let wide = step * BAR;
    let tallest = height - LINE - 2.0 * EDGE;
    let middle = top + EDGE + LINE + tallest / 2.0;
    let round = wide / 2.0;
    let bars: String = sound
        .levels
        .iter()
        .enumerate()
        .map(|(index, level)| {
            let tall = (tallest * f64::from(*level) / 100.0).max(wide);
            let x = left + INSET + step * index as f64;
            let y = middle - tall / 2.0;
            format!("<rect x='{x:.2}' y='{y:.2}' width='{wide:.2}' height='{tall:.2}' rx='{round:.2}' fill='url(#sound)'/>")
        })
        .collect();

    format!(
        "<linearGradient id='sound' gradientUnits='userSpaceOnUse' x1='{left}' y1='0' x2='{}' y2='0'><stop offset='0' stop-color='#5BD8B0'/><stop offset='1' stop-color='#A77BFF'/></linearGradient>\
         <rect x='{left}' y='{top}' width='{width}' height='{height}' rx='10' fill='#2A2232'/>{bars}",
        left + width
    )
    .replace("sound'", &format!("sound{left}-{top}'"))
    .replace("#sound)", &format!("#sound{left}-{top})"))
}

fn label(words: &str, place: &Place, fonts: &Fonts) -> Result<String, String> {
    let width = place.width - 2.0 * INSET;
    let spec = json!({
        "type": "view", "width": width, "height": LINE, "background": TILE,
        "children": [{ "type": "text", "text": words, "size": 12, "bold": true, "color": WORDS }],
    });
    let drawn = png("insert", &spec, width as f32, SCALE, fonts, true)?;
    let [left, top] = [place.left + INSET, place.top + EDGE - 1.0];

    Ok(format!(
        "<image x='{left}' y='{top}' width='{width}' height='{LINE}' href='data:image/png;base64,{}'/>",
        STANDARD.encode(drawn)
    ))
}

pub fn draw(folder: &Path, shape: &Shape) -> Result<Vec<u8>, String> {
    let sounds = read(folder);
    let fonts = Fonts::load("", "")?;
    let mut tiles = String::new();

    for (sound, place) in sounds.iter().zip(&places(sounds.len(), shape)) {
        tiles.push_str(&tile(sound, place));
        tiles.push_str(&label(&sound.words, place, &fonts)?);
    }

    let Shape { width, height, .. } = *shape;
    let picture = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {width} {height}'><rect width='{width}' height='{height}' fill='{BACKGROUND}'/>{tiles}</svg>"
    );
    let sharp = f64::from(SCALE);

    svg::png(
        picture.as_bytes(),
        (width * sharp) as u32,
        (height * sharp) as u32,
    )
    .ok_or_else(|| "Failed to draw the sounds".to_owned())
}

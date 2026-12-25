use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::host::{self, Request};
use super::state::{App, app};
use super::{own_themes, theme_editor};
use crate::lua::host::capture::{Captured, MAX_BYTES};
use crate::support::files;
use crate::support::generated_images;
use crate::support::translations::tr;

const SCHEME: &str = "res://";
const FOLDER: &str = "theme-pictures";
const EXTENSION: &str = "jpg";
const FIELD: &str = "background-image";
const MAX_SIDE: i64 = 2048;
const CANCELLED: &str = "cancelled";
const SAMPLE_SIDE: u32 = 48;
const HUES: usize = 12;
const DEGREES_PER_HUE: f32 = 360.0 / HUES as f32;
const OFFERED_COLORS: usize = 4;
const SMALLEST_SHARE: f32 = 0.02;
const DULL_CHROMA: f32 = 0.12;

static PENDING: AtomicU64 = AtomicU64::new(0);

pub fn local_name(address: &str) -> Option<&str> {
    address
        .strip_prefix(SCHEME)
        .filter(|name| generated_images::is_name(name))
}

fn folder(current: &App) -> PathBuf {
    Path::new(&current.state).join(FOLDER)
}

fn file(current: &App, name: &str) -> PathBuf {
    folder(current).join(name).with_extension(EXTENSION)
}

pub fn path(name: &str) -> Option<PathBuf> {
    app()
        .filter(|_| generated_images::is_name(name))
        .map(|current| file(current, name))
        .filter(|path| path.is_file())
}

pub fn is_missing(address: &str) -> bool {
    local_name(address).is_some_and(|name| path(name).is_none())
}

pub fn image_of(theme: &Value) -> &str {
    theme["background"]["image"].as_str().unwrap_or_default()
}

pub fn without_picture(mut theme: Value) -> Value {
    if local_name(image_of(&theme)).is_some()
        && let Some(background) = theme["background"].as_object_mut()
    {
        background.remove("image");
    }

    theme
}

pub fn choose() -> bool {
    let request = crate::lua::host::NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    PENDING.store(request, Ordering::Relaxed);

    host::request(Request::PickPhoto {
        request,
        max_side: MAX_SIDE,
    })
    .flag()
}

pub fn finish(request: u64, picture: Result<&[u8], &str>) -> bool {
    if request == 0
        || PENDING
            .compare_exchange(request, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return false;
    }

    match picture {
        Ok(bytes) => {
            if !app().is_some_and(|current| keep(current, bytes)) {
                host::toast(tr("ASTRAL_THEME_PICTURE_FAILED"), "");
            }
        }
        Err(CANCELLED) => {}
        Err(_) => host::toast(tr("ASTRAL_THEME_PICTURE_FAILED"), ""),
    }

    true
}

pub fn finish_capture(request: u64, outcome: &Result<Captured, &str>) -> bool {
    finish(
        request,
        outcome
            .as_ref()
            .map(|captured| captured.data)
            .map_err(|reason| *reason),
    )
}

fn keep(current: &App, bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > MAX_BYTES || accents(bytes).is_none() {
        return false;
    }

    let name = generated_images::name_of(bytes);

    let Some(field) = theme_editor::field(FIELD) else {
        return false;
    };

    std::fs::create_dir_all(folder(current)).is_ok()
        && files::write_atomically(&file(current, &name), bytes)
        && theme_editor::set(
            current,
            field,
            Some(json!(format!("{SCHEME}{name}"))),
            tr("ASTRAL_THEME_EDITOR_NAME"),
        )
}

pub fn forget_unused(current: &App) {
    let Ok(entries) = std::fs::read_dir(folder(current)) else {
        return;
    };

    let used: Vec<String> = own_themes::all(current)
        .values()
        .filter_map(|theme| local_name(image_of(theme)).map(str::to_owned))
        .collect();

    for path in entries.flatten().map(|entry| entry.path()) {
        let name = path.file_stem().and_then(|stem| stem.to_str());

        if name.is_some_and(|name| !used.iter().any(|used| used == name)) {
            files::remove(&path);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Hue {
    weight: f32,
    red: f32,
    green: f32,
    blue: f32,
}

fn hue_and_chroma(red: f32, green: f32, blue: f32) -> (f32, f32) {
    let highest = red.max(green).max(blue);
    let chroma = highest - red.min(green).min(blue);

    if chroma <= 0.0 {
        return (0.0, 0.0);
    }

    let sixth = if highest == red {
        ((green - blue) / chroma).rem_euclid(6.0)
    } else if highest == green {
        (blue - red) / chroma + 2.0
    } else {
        (red - green) / chroma + 4.0
    };

    (sixth * 60.0, chroma)
}

pub fn accents(picture: &[u8]) -> Option<Vec<String>> {
    let sample = crate::render::convert::to_rgba(picture, SAMPLE_SIDE)?;
    let mut hues = [Hue::default(); HUES];

    for pixel in sample.data.as_chunks::<4>().0 {
        let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(|part| f32::from(part) / 255.0);
        let (degrees, chroma) = hue_and_chroma(red, green, blue);

        if chroma < DULL_CHROMA {
            continue;
        }

        let hue = &mut hues[(degrees / DEGREES_PER_HUE) as usize % HUES];
        hue.weight += chroma;
        hue.red += red * chroma;
        hue.green += green * chroma;
        hue.blue += blue * chroma;
    }

    let total: f32 = hues.iter().map(|hue| hue.weight).sum();
    let mut found: Vec<Hue> = hues
        .into_iter()
        .filter(|hue| hue.weight > 0.0 && hue.weight >= total * SMALLEST_SHARE)
        .collect();
    found.sort_by(|left, right| right.weight.total_cmp(&left.weight));

    Some(
        found
            .into_iter()
            .take(OFFERED_COLORS)
            .map(|hue| {
                let [red, green, blue] = [hue.red, hue.green, hue.blue]
                    .map(|part| (part / hue.weight * 255.0).round() as u8);

                format!("#{red:02X}{green:02X}{blue:02X}")
            })
            .collect(),
    )
}

static OFFERED: std::sync::Mutex<Option<(String, Vec<String>)>> = std::sync::Mutex::new(None);

pub fn offered_accents(theme: &Value) -> Vec<String> {
    let Some((name, path)) = local_name(image_of(theme)).and_then(|name| Some((name, path(name)?)))
    else {
        return Vec::new();
    };

    let mut offered = OFFERED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if let Some((_, colors)) = offered.as_ref().filter(|(known, _)| known == name) {
        return colors.clone();
    }

    let colors = std::fs::read(path)
        .ok()
        .and_then(|bytes| accents(&bytes))
        .unwrap_or_default();
    *offered = Some((name.to_owned(), colors.clone()));

    colors
}

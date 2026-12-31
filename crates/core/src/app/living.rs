use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use super::theme::{colors, number};
use super::theme_editor::{Field, Kind};
use crate::render::shader;
use crate::support::generated_images;
use crate::wire::backdrop::{LivingLayer, set_living};
use crate::wire::insert::InsertMotion;
use crate::wire::shader::Painting;

const WIDTH: u32 = 360;
const HEIGHT: u32 = 640;
const LAYERS: usize = 3;
const DEFAULT_OPACITY: f64 = 0.6;
const MIN_SPEED: f64 = 0.25;
const MAX_SPEED: f64 = 3.0;
pub const NONE: &str = "none";

static WORN: Mutex<Value> = Mutex::new(Value::Null);
static TRIED: Mutex<Option<Value>> = Mutex::new(None);

pub const FIELD: Field = Field {
    key: "living-scene",
    section: "living",
    name: "scene",
    title: "ASTRAL_THEME_LIVING",
    kind: Kind::Text,
};

/// A drawing in three layers. Each layer drifts for its own time, so the picture as a whole takes minutes to repeat.
pub struct Scene {
    pub name: &'static str,
    pub title: &'static str,
    colors: [u32; LAYERS],
    shapes: [&'static str; LAYERS],
    drifts: [Drift; LAYERS],
}

struct Drift {
    x: f64,
    y: f64,
    scale: f64,
    opacity: f64,
    duration_ms: f64,
}

const fn drift(x: f64, y: f64, scale: f64, opacity: f64, duration_ms: f64) -> Drift {
    Drift {
        x,
        y,
        scale,
        opacity,
        duration_ms,
    }
}

pub const SCENES: [Scene; 3] = [
    Scene {
        name: "aurora",
        title: "ASTRAL_THEME_LIVING_AURORA",
        colors: [0x0034_D399, 0x0022_D3EE, 0x00A7_8BFA],
        shapes: [
            "<ellipse cx='110' cy='170' rx='90' ry='330' transform='rotate(18 110 170)' fill='url(#soft)'/>",
            "<ellipse cx='230' cy='150' rx='70' ry='300' transform='rotate(10 230 150)' fill='url(#soft)'/>",
            "<ellipse cx='310' cy='230' rx='110' ry='320' transform='rotate(24 310 230)' fill='url(#soft)'/>",
        ],
        drifts: [
            drift(-46.0, 0.0, 1.35, 0.45, 9000.0),
            drift(42.0, 14.0, 1.3, 0.35, 12_500.0),
            drift(-38.0, -18.0, 1.4, 0.5, 15_500.0),
        ],
    },
    Scene {
        name: "waves",
        title: "ASTRAL_THEME_LIVING_WAVES",
        colors: [0x000E_A5E9, 0x0025_63EB, 0x0006_B6D4],
        shapes: [
            "<path d='M-60 420 C40 360 120 470 210 420 S360 380 420 430 V760 H-60 Z' fill='url(#deep)'/>",
            "<path d='M-60 480 C30 530 110 430 200 480 S340 540 420 470 V760 H-60 Z' fill='url(#deep)'/>",
            "<path d='M-60 550 C50 500 130 590 220 545 S350 510 420 560 V760 H-60 Z' fill='url(#deep)'/>",
        ],
        drifts: [
            drift(44.0, 12.0, 1.35, 1.0, 7000.0),
            drift(-46.0, 18.0, 1.35, 1.0, 9500.0),
            drift(40.0, -14.0, 1.35, 1.0, 12_000.0),
        ],
    },
    Scene {
        name: "glow",
        title: "ASTRAL_THEME_LIVING_GLOW",
        colors: [0x00F4_72B6, 0x0081_8CF8, 0x00FB_BF24],
        shapes: [
            "<circle cx='90' cy='150' r='190' fill='url(#soft)'/>",
            "<circle cx='280' cy='330' r='210' fill='url(#soft)'/>",
            "<circle cx='120' cy='520' r='200' fill='url(#soft)'/>",
        ],
        drifts: [
            drift(40.0, 36.0, 1.4, 0.7, 11_000.0),
            drift(-44.0, -30.0, 1.4, 0.6, 14_500.0),
            drift(36.0, -40.0, 1.45, 0.7, 18_000.0),
        ],
    },
];

pub fn scene(name: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|scene| scene.name == name)
}

fn drawing(shape: &str, color: u32) -> String {
    let color = color & 0xFF_FFFF;

    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {WIDTH} {HEIGHT}'><defs>\
         <radialGradient id='soft'><stop offset='0' stop-color='#{color:06x}' stop-opacity='.85'/>\
         <stop offset='.5' stop-color='#{color:06x}' stop-opacity='.35'/>\
         <stop offset='1' stop-color='#{color:06x}' stop-opacity='0'/></radialGradient>\
         <linearGradient id='deep' x1='0' y1='0' x2='0' y2='1'>\
         <stop offset='0' stop-color='#{color:06x}' stop-opacity='.55'/>\
         <stop offset='1' stop-color='#{color:06x}' stop-opacity='.1'/></linearGradient>\
         </defs>{shape}</svg>"
    )
}

fn layer(scene: &Scene, index: usize, colors: &[u32], speed: f64) -> Option<LivingLayer> {
    let color = if colors.is_empty() {
        scene.colors[index]
    } else {
        colors[index % colors.len()]
    };

    let drawing = drawing(scene.shapes[index], color);
    let png = crate::render::svg::png(drawing.as_bytes(), WIDTH, HEIGHT)?;
    let drift = &scene.drifts[index];

    Some(LivingLayer {
        picture: format!("res://{}", generated_images::register(png)),
        motion: InsertMotion {
            opacity: drift.opacity,
            x: drift.x,
            y: drift.y,
            scale: drift.scale,
            duration_ms: drift.duration_ms / speed,
            looping: true,
            ..InsertMotion::REST
        },
    })
}

fn within(value: f64, fallback: f64, min: f64, max: f64) -> f64 {
    if value > 0.0 {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// The drifting pictures of a compiled theme, none when it has no scene or this build cannot draw one.
pub fn layers(style: &Value) -> Vec<LivingLayer> {
    let living = &style["living"];

    let Some(scene) = living["scene"].as_str().and_then(scene) else {
        return Vec::new();
    };

    let colors = colors(living, "colors");
    let speed = within(number(living, "speed"), 1.0, MIN_SPEED, MAX_SPEED);

    (0..LAYERS)
        .map(|index| layer(scene, index, &colors, speed))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// The colours a shader without its own gets: the theme's living ones, else its gradient, else the first scene's.
fn borrowed_colors(style: &Value) -> Vec<u32> {
    [
        colors(&style["living"], "colors"),
        colors(style, "gradient"),
    ]
    .into_iter()
    .find(|found| !found.is_empty())
    .unwrap_or_else(|| SCENES[0].colors.to_vec())
}

/// A shader addon as this phone draws it over a compiled theme, or why it cannot be drawn.
pub fn painting(shader: &Value, style: &Value) -> Result<Painting, String> {
    let own: Vec<u32> = shader["colors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(crate::plugins::themes::color)
        .filter(|color| *color != 0)
        .collect();

    let colors = if own.is_empty() {
        borrowed_colors(style)
    } else {
        own
    };

    let speed = within(number(shader, "speed"), 1.0, MIN_SPEED, MAX_SPEED);
    let paint = shader["source"].as_str().unwrap_or_default();
    let source = shader::compiled(paint)?;
    let wakes = shader["wakes_on_messages"] == true;

    Ok(Painting {
        source,
        inputs: shader::inputs(&colors, speed, wakes),
        speed,
        listens: wakes || shader::reads_chat(paint),
        wakes,
    })
}

fn chosen_painting(shader: &Value, style: &Value) -> Option<Painting> {
    painting(shader, style)
        .map_err(|reason| {
            let name = shader["id"].as_str().unwrap_or_default();
            super::host::log(&format!("Failed to compile the shader {name}: {reason}"));
        })
        .ok()
}

fn worn() -> MutexGuard<'static, Value> {
    WORN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Draws a shader that isn't installed, such as the one the studio is building.
pub fn try_on(shader: Option<Value>) {
    *TRIED.lock().unwrap_or_else(PoisonError::into_inner) = shader;
}

fn picked() -> Option<Value> {
    let tried = TRIED.lock().unwrap_or_else(PoisonError::into_inner).clone();

    tried.or_else(|| super::state::app().and_then(super::state::App::shader))
}

fn show(style: &Value) {
    let shader = picked();
    let painting = shader
        .as_ref()
        .and_then(|shader| chosen_painting(shader, style));

    let opacity = match (&shader, &painting) {
        (Some(shader), Some(_)) => number(shader, "opacity"),
        _ => number(&style["living"], "opacity"),
    };

    set_living(
        layers(style),
        painting,
        within(opacity, DEFAULT_OPACITY, 0.0, 1.0),
    );
}

pub(super) fn apply(style: &Value) {
    worn().clone_from(style);
    show(style);
}

/// Draws the picked shader over the theme that is on.
pub(super) fn redraw() {
    let style = worn().clone();
    super::theme::redraw_background(|| show(&style));
}

pub fn chosen(theme: &Value) -> &str {
    super::theme_editor::value(theme, FIELD)
        .and_then(Value::as_str)
        .unwrap_or(NONE)
}

pub fn choice(name: &str) -> Option<Value> {
    scene(name).map(|scene| json!(scene.name))
}

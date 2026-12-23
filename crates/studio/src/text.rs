use std::cell::RefCell;

use astral_text::{Label, Shaper};
#[cfg(feature = "preview")]
use astral_text::{Measure, Run};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ask::ask_page;

const GUESSED_WIDTH: f64 = 0.55;

type PageShaper = Shaper<fn(&str, &str) -> f64>;

thread_local! {
    static SHAPER: RefCell<PageShaper> = RefCell::new(Shaper::new(canvas_width));
}

#[derive(Deserialize)]
struct WrapRequest {
    label: Label,
    width: f64,
    #[serde(default)]
    right_to_left: bool,
}

fn canvas_width(text: &str, font: &str) -> f64 {
    let size = font
        .split_whitespace()
        .find_map(|word| word.strip_suffix("px")?.parse::<f64>().ok())
        .unwrap_or(16.0);

    ask_page(&json!({ "kind": "measure_text", "text": text, "font": font }))
        .as_f64()
        .unwrap_or(text.chars().count() as f64 * size * GUESSED_WIDTH)
}

fn shaped<T>(work: impl FnOnce(&mut PageShaper) -> T) -> T {
    SHAPER.with(|shaper| work(&mut shaper.borrow_mut()))
}

pub fn measure(input: &str) -> Result<Value, String> {
    let label: Label = serde_json::from_str(input).map_err(|error| error.to_string())?;

    serde_json::to_value(shaped(|shaper| astral_text::measured(&label, shaper)))
        .map_err(|error| error.to_string())
}

#[derive(Deserialize)]
struct PackFont {
    family: Option<String>,
}

pub fn pack_font(input: &str) -> Result<Value, String> {
    let request: PackFont = serde_json::from_str(input).map_err(|error| error.to_string())?;
    shaped(|shaper| shaper.set_pack(request.family.filter(|family| !family.is_empty())));

    Ok(Value::Null)
}

pub fn wrap(input: &str) -> Result<Value, String> {
    let request: WrapRequest = serde_json::from_str(input).map_err(|error| error.to_string())?;

    serde_json::to_value(shaped(|shaper| {
        astral_text::wrap_aligned(&request.label, request.width, request.right_to_left, shaper)
    }))
    .map_err(|error| error.to_string())
}

pub fn glyphs(input: &str) -> Result<Value, String> {
    let request: astral_text::GlyphRequest =
        serde_json::from_str(input).map_err(|error| error.to_string())?;

    serde_json::to_value(astral_text::shape_piece(&request)).map_err(|error| error.to_string())
}

pub fn field(input: &str) -> Result<Value, String> {
    let request: astral_text::FieldRequest =
        serde_json::from_str(input).map_err(|error| error.to_string())?;

    serde_json::to_value(astral_text::glyph_field(&request)).map_err(|error| error.to_string())
}

#[cfg(feature = "preview")]
pub fn phone_width(question: &Value) -> Value {
    let text = question["text"].as_str().unwrap_or_default();
    let weight = question["weight"].as_f64().filter(|weight| *weight > 0.0);
    let label = Label {
        runs: Vec::new(),
        size: question["size"].as_f64().unwrap_or(16.0),
        weight: weight.unwrap_or(400.0),
        line_height: None,
        max_lines: None,
        indent: 0.0,
        align: String::new(),
    };

    json!(shaped(|shaper| shaper.width(
        text,
        &label,
        &Run::plain(text)
    )))
}

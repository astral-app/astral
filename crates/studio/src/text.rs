use std::cell::RefCell;

use astral_text::{Label, Line, Measure, MeasuredText, Run, Shaper};

use serde::Deserialize;

#[cfg(feature = "preview")]
use serde_json::Value;

use serde_json::json;

use crate::ask::ask_page;

const GUESSED_WIDTH: f64 = 0.55;

struct PageShaper(Shaper<fn(&str, &str) -> f64>);

impl Measure for PageShaper {
    fn width(&mut self, text: &str, label: &Label, run: &Run) -> f64 {
        self.0.width(text, label, run)
    }

    #[cfg(target_family = "wasm")]
    fn word_ends(&mut self, text: &str) -> Vec<usize> {
        ask_page(&json!({ "kind": "words", "text": text }))
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .scan(0, |end, word| {
                *end += word.len();
                Some(*end)
            })
            .collect()
    }
}

thread_local! {
    static SHAPER: RefCell<PageShaper> = RefCell::new(PageShaper(Shaper::new(canvas_width)));
}

#[derive(Deserialize)]
pub struct WrapRequest {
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

pub fn measure(label: &Label) -> MeasuredText {
    shaped(|shaper| astral_text::measured(label, shaper))
}

#[derive(Deserialize)]
pub struct PackFont {
    family: Option<String>,
}

pub fn pack_font(font: PackFont) {
    shaped(|shaper| {
        shaper
            .0
            .set_pack(font.family.filter(|family| !family.is_empty()))
    });
}

pub fn wrap(request: &WrapRequest) -> Vec<Line> {
    shaped(|shaper| {
        astral_text::wrap_aligned(&request.label, request.width, request.right_to_left, shaper)
    })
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

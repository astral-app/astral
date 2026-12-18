use std::collections::HashMap;

use serde_json::Value;

use crate::app::{phoenix_preview, phoenix_sheets};

const SHEET_BACKGROUND: u32 = 0xFF2B_2D31;
const BODY_CONTRAST: f64 = 4.5;
const LARGE_CONTRAST: f64 = 3.0;
const ICON_CONTRAST: f64 = 3.0;
const LARGE_TEXT: f64 = 18.0;
const BOLD_LARGE_TEXT: f64 = 14.0;
const BOLD_WEIGHT: i64 = 700;
const DEFAULT_TEXT_SIZE: f64 = 15.0;
const QUOTED_TEXT: usize = 24;
const PRESS_PREFIX: &str = "astral.sheet.";

#[derive(Debug, PartialEq)]
pub struct Finding {
    pub message: String,
    pub needle: Option<String>,
}

struct Audit<'a> {
    actions: &'a [String],
    custom: HashMap<u32, String>,
    findings: Vec<Finding>,
}

#[derive(Clone, Copy)]
struct Backdrop {
    color: u32,
    custom: bool,
}

pub fn audit(kind: &str, spec: &Value) -> Result<Vec<Finding>, String> {
    let (tree, actions) = if kind == "sheet" {
        let targets = phoenix_sheets::preview_targets(spec);
        (phoenix_preview::to_json(&targets.node), targets.actions)
    } else {
        (
            phoenix_preview::to_json(&phoenix_preview::node(kind, spec)?),
            Vec::new(),
        )
    };
    let mut audit = Audit {
        actions: &actions,
        custom: HashMap::new(),
        findings: Vec::new(),
    };
    collect_custom_colors(spec, &mut audit.custom);
    let backdrop = Backdrop {
        color: SHEET_BACKGROUND,
        custom: false,
    };
    audit.visit(&tree, backdrop);

    Ok(audit.findings)
}

fn collect_custom_colors(value: &Value, colors: &mut HashMap<u32, String>) {
    match value {
        Value::String(text) => {
            if let Some(color) = phoenix_sheets::parse_hex(text) {
                colors.entry(color).or_insert_with(|| text.clone());
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|item| collect_custom_colors(item, colors)),
        Value::Object(fields) => fields
            .values()
            .for_each(|field| collect_custom_colors(field, colors)),
        _ => {}
    }
}

fn css_color(value: &Value) -> Option<u32> {
    let rgba = u32::from_str_radix(value.as_str()?.strip_prefix('#')?, 16).ok()?;
    Some(rgba.rotate_right(8))
}

fn linear(channel: u32) -> f64 {
    let value = f64::from(channel & 0xFF) / 255.0;

    if value <= 0.039_28 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(argb: u32) -> f64 {
    0.2126 * linear(argb >> 16) + 0.7152 * linear(argb >> 8) + 0.0722 * linear(argb)
}

fn over(top: u32, bottom: u32) -> u32 {
    let alpha = f64::from(top >> 24) / 255.0;
    let mix = |shift: u32| {
        let upper = f64::from((top >> shift) & 0xFF);
        let lower = f64::from((bottom >> shift) & 0xFF);
        (upper * alpha + lower * (1.0 - alpha)).round() as u32
    };

    0xFF00_0000 | (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

pub fn contrast(foreground: u32, background: u32) -> f64 {
    let first = luminance(over(foreground, background));
    let second = luminance(background);
    let (light, dark) = if first > second {
        (first, second)
    } else {
        (second, first)
    };

    (light + 0.05) / (dark + 0.05)
}

fn hex(argb: u32) -> String {
    format!("#{:06x}", argb & 0x00FF_FFFF)
}

fn quoted(text: &str) -> String {
    let clipped: String = text.chars().take(QUOTED_TEXT).collect();

    if clipped.len() < text.len() {
        format!("{clipped}…")
    } else {
        clipped
    }
}

fn node_text(node: &Value) -> String {
    if let Some(text) = node["props"]["text"].as_str() {
        return text.to_owned();
    }

    node["props"]["spans"]
        .as_array()
        .map(|spans| {
            spans
                .iter()
                .filter_map(|span| span["text"].as_str())
                .collect()
        })
        .unwrap_or_default()
}

fn has_text(node: &Value) -> bool {
    !node_text(node).trim().is_empty()
        || node["children"]
            .as_array()
            .is_some_and(|children| children.iter().any(has_text))
}

fn needed_contrast(props: &Value) -> f64 {
    let size = props["fontSize"].as_f64().unwrap_or(DEFAULT_TEXT_SIZE);
    let bold = props["fontWeight"].as_i64().unwrap_or(0) >= BOLD_WEIGHT;

    if size >= LARGE_TEXT || bold && size >= BOLD_LARGE_TEXT {
        LARGE_CONTRAST
    } else {
        BODY_CONTRAST
    }
}

impl Audit<'_> {
    fn literal(&self, color: u32) -> Option<String> {
        self.custom.get(&color).cloned()
    }

    fn visit(&mut self, node: &Value, backdrop: Backdrop) {
        let props = &node["props"];
        let backdrop = match css_color(&props["background"]) {
            Some(color) => Backdrop {
                color: over(color, backdrop.color),
                custom: self.custom.contains_key(&color) || backdrop.custom,
            },
            None => backdrop,
        };

        if node["kind"] == "text" {
            self.check_text(node, backdrop);
        }

        if props["role"] == "button" {
            self.check_label(node);
            self.check_icon(node, backdrop);
        }

        for child in node["children"].as_array().into_iter().flatten() {
            self.visit(child, backdrop);
        }
    }

    fn check_text(&mut self, node: &Value, backdrop: Backdrop) {
        let props = &node["props"];
        let needed = needed_contrast(props);
        let mut runs: Vec<(String, u32)> = props["spans"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|span| {
                Some((
                    span["text"].as_str()?.to_owned(),
                    css_color(&span["color"])?,
                ))
            })
            .collect();

        if let (Some(text), Some(color)) = (props["text"].as_str(), css_color(&props["color"])) {
            runs.push((text.to_owned(), color));
        }

        for (text, color) in runs {
            let custom = self.custom.contains_key(&color);

            if text.trim().is_empty() || !custom && !backdrop.custom {
                continue;
            }

            let ratio = contrast(color, backdrop.color);

            if ratio < needed {
                self.findings.push(Finding {
                    message: format!(
                        "text \"{}\" is {} on {}, a contrast of {ratio:.1}:1; readable text needs {needed}:1",
                        quoted(&text),
                        hex(color),
                        hex(backdrop.color)
                    ),
                    needle: self.literal(color).or_else(|| self.literal(backdrop.color)),
                });
            }
        }
    }

    fn action_of(&self, node: &Value) -> Option<String> {
        let identifier = node["props"]["accessibilityId"].as_str()?;
        let index: usize = identifier
            .strip_prefix(PRESS_PREFIX)?
            .rsplit('.')
            .next()?
            .parse()
            .ok()?;
        let action = self.actions.get(index.checked_sub(1)?)?;

        phoenix_sheets::sent_input(action)
            .is_none()
            .then(|| action.clone())
    }

    fn check_label(&mut self, node: &Value) {
        let labelled = node["props"]["accessibilityLabel"]
            .as_str()
            .is_some_and(|label| !label.trim().is_empty());

        if labelled || has_text(node) {
            return;
        }

        let action = self.action_of(node);
        let described = action
            .as_deref()
            .map_or_else(String::new, |action| format!(" for \"{action}\""));
        self.findings.push(Finding {
            message: format!(
                "the tappable {}{described} has no text, so screen readers can't name it; give the item a label",
                node["kind"].as_str().unwrap_or("item")
            ),
            needle: action,
        });
    }

    fn check_icon(&mut self, node: &Value, backdrop: Backdrop) {
        let Some(tint) = css_color(&node["props"]["tint"]) else {
            return;
        };

        if !self.custom.contains_key(&tint) && !backdrop.custom {
            return;
        }

        let ratio = contrast(tint, backdrop.color);

        if ratio < ICON_CONTRAST {
            self.findings.push(Finding {
                message: format!(
                    "a tappable icon is {} on {}, a contrast of {ratio:.1}:1; controls need {ICON_CONTRAST}:1",
                    hex(tint),
                    hex(backdrop.color)
                ),
                needle: self.literal(tint).or_else(|| self.literal(backdrop.color)),
            });
        }
    }
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct ContrastFailure {
    pub node: i64,
    pub text: String,
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub needed: f64,
}

fn text_colors(props: &Value) -> Vec<u32> {
    props["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|span| {
            span["text"]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty())
        })
        .filter_map(|span| css_color(&span["color"]))
        .chain(css_color(&props["color"]))
        .collect()
}

fn visit_screen(node: &Value, backdrop: u32, failures: &mut Vec<ContrastFailure>) {
    let props = &node["props"];
    let backdrop = css_color(&props["background"]).map_or(backdrop, |color| over(color, backdrop));
    let text = node_text(node);

    if node["kind"] == "text" && !text.trim().is_empty() {
        let needed = needed_contrast(props);
        let worst = text_colors(props)
            .into_iter()
            .map(|color| (color, contrast(color, backdrop)))
            .min_by(|left, right| left.1.total_cmp(&right.1));

        if let Some((color, ratio)) = worst.filter(|(_, ratio)| *ratio < needed) {
            failures.push(ContrastFailure {
                node: node["id"].as_i64().unwrap_or_default(),
                text: quoted(&text),
                foreground: hex(color),
                background: hex(backdrop),
                ratio: (ratio * 10.0).round() / 10.0,
                needed,
            });
        }
    }

    for child in node["children"].as_array().into_iter().flatten() {
        visit_screen(child, backdrop, failures);
    }
}

pub fn screen_contrast(tree: &Value) -> Vec<ContrastFailure> {
    let mut failures = Vec::new();
    visit_screen(tree, SHEET_BACKGROUND, &mut failures);
    failures
}

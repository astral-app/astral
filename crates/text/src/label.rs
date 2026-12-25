use serde::Deserialize;

const LABEL_FONT: &str = "'gg sans', 'Noto Sans', sans-serif";
const MONOSPACE_FONT: &str = "'Source Code Pro', ui-monospace, monospace";
const LINE_SPACING: f64 = 1.25;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct Emoji {
    pub size: f64,
    pub width: f64,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
pub struct Picture {
    #[serde(default)]
    pub size: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Run {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub weight: Option<f64>,
    #[serde(default = "unscaled")]
    pub scale: f64,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub monospace: bool,
    #[serde(default)]
    pub advance: Option<f64>,
    #[serde(default)]
    pub emoji: Option<Emoji>,
    #[serde(default)]
    pub image: Option<Picture>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Label {
    #[serde(default)]
    pub runs: Vec<Run>,
    pub size: f64,
    pub weight: f64,
    #[serde(default)]
    pub line_height: Option<f64>,
    #[serde(default)]
    pub max_lines: Option<f64>,
    #[serde(default)]
    pub indent: f64,
    #[serde(default)]
    pub align: String,
}

fn unscaled() -> f64 {
    1.0
}

impl Run {
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            weight: None,
            scale: 1.0,
            italic: false,
            monospace: false,
            advance: None,
            emoji: None,
            image: None,
        }
    }

    pub(crate) fn is_atomic(&self) -> bool {
        self.emoji.is_some() || self.image.is_some() || self.advance.is_some()
    }
}

pub fn css_font(label: &Label, run: &Run) -> String {
    css_font_in(label, run, None)
}

pub fn css_font_in(label: &Label, run: &Run, pack: Option<&str>) -> String {
    let style = if run.italic { "italic " } else { "" };

    let family = match pack {
        Some(pack) if run.monospace => format!("\"{pack}-code\", {MONOSPACE_FONT}"),
        None if run.monospace => MONOSPACE_FONT.to_owned(),
        Some(pack) => format!("\"{pack}\", {LABEL_FONT}"),
        None => LABEL_FONT.to_owned(),
    };

    let weight = run.weight.unwrap_or(label.weight);

    format!("{style}{weight} {}px {family}", label.size * run.scale)
}

pub fn line_height(label: &Label) -> f64 {
    label.line_height.unwrap_or(label.size * LINE_SPACING)
}

pub(crate) fn line_left(label: &Label, free: f64, right_to_left: bool) -> f64 {
    let ends_right = match label.align.as_str() {
        "right" => true,
        "left" => false,
        "end" => !right_to_left,
        _ => right_to_left,
    };

    match label.align.as_str() {
        "center" => free.max(0.0) / 2.0,
        _ if ends_right => free.max(0.0),
        _ => 0.0,
    }
}

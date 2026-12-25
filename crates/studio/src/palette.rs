//! Discord's colours, resolved for one of its app themes and tinted for its gradient themes.

use std::collections::BTreeMap;

use astral_lint::toml_json;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const OPAQUE: f64 = 255.0;
const TINTED_PREFIX: &str = "BACKGROUND_";

/// Discord's dark tokens, for what the palettes leave out and until they load.
const FALLBACK_TOKENS: [(&str, &str); 15] = [
    ("BACKGROUND_BASE_LOWEST", "FF121214"),
    ("BACKGROUND_BASE_LOWER", "FF1A1A1E"),
    ("BACKGROUND_BASE_LOW", "FF202024"),
    ("BACKGROUND_SURFACE_HIGH", "FF242429"),
    ("TEXT_STRONG", "FFFBFBFB"),
    ("TEXT_DEFAULT", "FFEFEFF1"),
    ("TEXT_MUTED", "FF96979E"),
    ("TEXT_LINK", "FF4D96EE"),
    ("INTERACTIVE_TEXT_DEFAULT", "FFABACB2"),
    ("CONTROL_BRAND_FOREGROUND", "FF5865F2"),
    ("STATUS_POSITIVE", "FF23A55A"),
    ("STATUS_DANGER", "FFF23F43"),
    ("BRAND_500", "FF5865F2"),
    ("BORDER_SUBTLE", "1F97979F"),
    ("MENTION_BACKGROUND", "3D5865F2"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Argb {
    alpha: f64,
    red: f64,
    green: f64,
    blue: f64,
}

fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, OPAQUE) as u8
}

impl Argb {
    /// Reads RRGGBB or AARRGGBB, with or without a leading #.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#').unwrap_or(text).trim();

        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }

        let value = u32::from_str_radix(hex, 16).ok()?;
        let [alpha, red, green, blue] = value.to_be_bytes().map(f64::from);

        Some(Self {
            alpha: if hex.len() == 8 { alpha } else { OPAQUE },
            red,
            green,
            blue,
        })
    }

    /// Reads a colour of Discord's raw palette, which writes alpha last.
    fn parse_raw(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#').unwrap_or(text);

        match hex.split_at_checked(6) {
            Some((color, alpha)) if alpha.len() == 2 => Self::parse(&format!("{alpha}{color}")),
            _ => Self::parse(hex),
        }
    }

    fn hex(self) -> String {
        format!(
            "{:02X}{:02X}{:02X}{:02X}",
            byte(self.alpha),
            byte(self.red),
            byte(self.green),
            byte(self.blue)
        )
    }

    pub fn css(self) -> String {
        format!(
            "rgba({}, {}, {}, {:.3})",
            byte(self.red),
            byte(self.green),
            byte(self.blue),
            f64::from(byte(self.alpha)) / OPAQUE
        )
    }

    fn mix(self, other: Self, amount: f64) -> Self {
        let weight = amount.clamp(0.0, 1.0);
        let blend = |from: f64, to: f64| from + (to - from) * weight;

        Self {
            alpha: blend(self.alpha, other.alpha),
            red: blend(self.red, other.red),
            green: blend(self.green, other.green),
            blue: blend(self.blue, other.blue),
        }
    }
}

/// A colour moved toward another, keeping its own alpha.
pub fn tint_of(color: Argb, tint: Argb, amount: f64) -> Argb {
    Argb {
        alpha: color.alpha,
        ..color.mix(tint, amount)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseTheme {
    Light,
    Dark,
}

/// One of Discord's Nitro gradient themes: a base theme tinted by a gradient.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GradientPreset {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub theme: BaseTheme,
    pub angle: f64,
    pub midpoint: f64,
    pub colors: Vec<String>,
    pub positions: Vec<f64>,
}

#[derive(Debug, Deserialize)]
pub struct PaletteRequest {
    /// Discord's raw palette, as TOML; empty when it is missing.
    pub raw: String,
    /// Discord's tokens, each naming a raw colour for every app theme, as TOML.
    pub semantic: String,
    /// The tokens read from Phoenix's own binary, as TOML. They win over the others.
    pub phoenix: String,
    /// The app theme to resolve the tokens for.
    pub theme: String,
    pub gradient: Option<GradientPreset>,
}

/// Discord's colours as AARRGGBB, by token and by raw name.
#[derive(Debug, Serialize)]
pub struct Palette {
    pub tokens: BTreeMap<String, String>,
    pub raw: BTreeMap<String, String>,
}

fn colors(text: &str) -> Result<Value, String> {
    Ok(toml_json::parse(text)?["colors"].take())
}

fn entries(table: &Value) -> impl Iterator<Item = (&String, &Value)> {
    table.as_object().into_iter().flatten()
}

fn semantic_color(entry: &Value, raw: &Value) -> Option<Argb> {
    let hex = raw[entry[0].as_str()?].as_str()?;
    let color = Argb::parse_raw(hex)?;
    let has_alpha = hex.trim_start_matches('#').len() == 8;

    Some(if has_alpha {
        color
    } else {
        Argb {
            alpha: OPAQUE * entry[1].as_f64().unwrap_or(1.0),
            ..color
        }
    })
}

impl GradientPreset {
    /// How far a gradient theme moves its base theme's backgrounds toward the gradient.
    fn share(&self) -> f64 {
        match self.theme {
            BaseTheme::Dark => 0.2,
            BaseTheme::Light => 0.4,
        }
    }

    /// The gradient's colour at a position from 0 to 100.
    fn color_at(&self, raw: &BTreeMap<String, String>, percent: f64) -> Option<Argb> {
        let stops = self
            .positions
            .iter()
            .zip(&self.colors)
            .map(|(position, name)| Some((*position, Argb::parse(raw.get(name)?)?)))
            .collect::<Option<Vec<_>>>()?;

        let after = stops.iter().position(|(position, _)| *position >= percent);

        match after {
            None => stops.last().map(|(_, color)| *color),
            Some(0) => stops.first().map(|(_, color)| *color),
            Some(index) => {
                let (from, start) = stops[index - 1];
                let (to, end) = stops[index];
                Some(start.mix(end, (percent - from) / (to - from)))
            }
        }
    }

    fn tint(&self, palette: &mut Palette) {
        let Some(tint) = self.color_at(&palette.raw, self.midpoint) else {
            return;
        };

        for (name, value) in &mut palette.tokens {
            if name.starts_with(TINTED_PREFIX)
                && let Some(base) = Argb::parse(value)
            {
                *value = tint_of(base, tint, self.share()).hex();
            }
        }
    }
}

pub fn palette(request: &PaletteRequest) -> Result<Palette, String> {
    let raw = colors(&request.raw)?;
    let semantic = colors(&request.semantic)?;
    let phoenix = colors(&request.phoenix)?;

    let mut tokens: BTreeMap<String, String> = FALLBACK_TOKENS
        .map(|(name, color)| (name.to_owned(), color.to_owned()))
        .into();

    for (name, entry) in entries(&semantic) {
        if let Some(color) = semantic_color(&entry[&request.theme], &raw) {
            tokens.insert(name.clone(), color.hex());
        }
    }

    for (name, entry) in entries(&phoenix) {
        if let Some(color) = entry[&request.theme].as_str().and_then(Argb::parse_raw) {
            tokens.insert(name.clone(), color.hex());
        }
    }

    let mut palette = Palette {
        tokens,
        raw: entries(&raw)
            .filter_map(|(name, hex)| Some((name.clone(), Argb::parse_raw(hex.as_str()?)?.hex())))
            .collect(),
    };

    if let Some(gradient) = &request.gradient {
        gradient.tint(&mut palette);
    }

    Ok(palette)
}

/// Discord's gradient themes, in its order.
pub fn gradient_presets(text: &str) -> Result<Vec<GradientPreset>, String> {
    entries(&toml_json::parse(text)?["presets"])
        .map(|(id, preset)| {
            serde_json::from_value::<GradientPreset>(preset.clone())
                .map(|preset| GradientPreset {
                    id: id.clone(),
                    ..preset
                })
                .map_err(|error| format!("{id}: {error}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{BaseTheme, GradientPreset, PaletteRequest, gradient_presets, palette};

    const RAW: &str = "[colors]\nSTART = \"#000000\"\nEND = \"#ff0000\"\nGLASS = \"#11223344\"";

    fn request(gradient: Option<GradientPreset>) -> PaletteRequest {
        PaletteRequest {
            raw: RAW.to_owned(),
            semantic: "[colors]\nTEXT_LINK = { dark = [\"END\", 0.5] }\nOVERLAY = { dark = [\"GLASS\", 0.5] }\nTEXT_MUTED = { light = [\"END\"] }".to_owned(),
            phoenix: "[colors]\nBACKGROUND_BASE_LOW = { dark = \"#ffffff\" }".to_owned(),
            theme: "dark".to_owned(),
            gradient,
        }
    }

    fn preset(midpoint: f64) -> GradientPreset {
        GradientPreset {
            id: "mint_apple".to_owned(),
            name: "Mint Apple".to_owned(),
            theme: BaseTheme::Light,
            angle: 180.0,
            midpoint,
            colors: vec!["START".to_owned(), "END".to_owned()],
            positions: vec![0.0, 100.0],
        }
    }

    #[test]
    fn tokens_come_from_phoenix_then_the_palettes_then_the_fallbacks() {
        let palette = palette(&request(None)).unwrap();

        assert_eq!(palette.tokens["BACKGROUND_BASE_LOW"], "FFFFFFFF");
        assert_eq!(palette.tokens["TEXT_LINK"], "80FF0000");
        assert_eq!(palette.tokens["OVERLAY"], "44112233");
        assert_eq!(palette.tokens["TEXT_MUTED"], "FF96979E");
        assert_eq!(palette.raw["GLASS"], "44112233");
    }

    #[test]
    fn a_gradient_tints_only_the_backgrounds() {
        let low = |midpoint| {
            let palette = palette(&request(Some(preset(midpoint)))).unwrap();
            assert_eq!(palette.tokens["TEXT_DEFAULT"], "FFEFEFF1");
            palette.tokens["BACKGROUND_BASE_LOW"].clone()
        };

        assert_eq!(low(50.0), "FFCC9999");
        assert_eq!(low(-5.0), "FF999999");
        assert_eq!(low(120.0), "FFFF9999");
    }

    #[test]
    fn presets_keep_their_order_and_take_their_id_from_the_table() {
        let one = "name = \"B\"\ntheme = \"dark\"\nangle = 90\nmidpoint = 50\ncolors = [\"START\"]\npositions = [0]";
        let presets = gradient_presets(&format!("[presets.b]\n{one}\n[presets.a]\n{one}")).unwrap();

        assert_eq!(
            presets.iter().map(|preset| &*preset.id).collect::<Vec<_>>(),
            ["b", "a"]
        );
    }
}

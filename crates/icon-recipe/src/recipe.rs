use serde::{Deserialize, Serialize};

use crate::color::Color;

/// An icon is this many points wide, whatever its number of pixels. Lengths in a recipe are points.
pub(crate) const POINTS: f32 = 24.0;

const LONGEST: f32 = 6.0;
const FEWEST_PIXELS: u32 = 8;
const MOST_PIXELS: u32 = 48;

/// The colours that go over the shape, from one side to the other. Colours are `#RRGGBB`, or
/// `#AARRGGBB` when they let something through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fill {
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Where the colours go, in degrees: 0 is to the right and 90 is down.
    #[serde(default)]
    pub angle: f32,
}

/// What fills the areas that the shape closes in, which makes an icon two-tone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inside {
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub color: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub blur: f32,
}

/// How a pack redraws the icons it has no picture for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub fill: Fill,
    /// How much thicker lines get.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thicker: Option<f32>,
    /// How many squares the icon is wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<Inside>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
}

fn readable(name: &str, color: &str) -> Result<(), String> {
    Color::parse(color)
        .map(|_| ())
        .ok_or_else(|| format!("{name} is \"{color}\", not a color like #8B5CF6"))
}

fn within(name: &str, value: f32, low: f32) -> Result<(), String> {
    if (low..=LONGEST).contains(&value) {
        Ok(())
    } else {
        Err(format!("{name} must be from {low} to {LONGEST} points"))
    }
}

impl Recipe {
    /// Says what is wrong with a recipe that can be read but not used.
    pub fn check(&self) -> Result<(), String> {
        readable("fill.from", &self.fill.from)?;

        if let Some(to) = &self.fill.to {
            readable("fill.to", to)?;
        }

        if let Some(inside) = &self.inside {
            readable("inside.color", &inside.color)?;
        }

        if !self.fill.angle.is_finite() {
            return Err("fill.angle must be a number of degrees".to_owned());
        }

        if let Some(thicker) = self.thicker {
            within("thicker", thicker, 0.0)?;
        }

        if let Some(pixels) = self.pixels
            && !(FEWEST_PIXELS..=MOST_PIXELS).contains(&pixels)
        {
            return Err(format!(
                "pixels must be from {FEWEST_PIXELS} to {MOST_PIXELS}"
            ));
        }

        if let Some(shadow) = &self.shadow {
            readable("shadow.color", &shadow.color)?;
            within("shadow.x", shadow.x, -LONGEST)?;
            within("shadow.y", shadow.y, -LONGEST)?;
            within("shadow.blur", shadow.blur, 0.0)?;
        }

        Ok(())
    }
}

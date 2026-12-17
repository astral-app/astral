use serde::Deserialize;
use serde_json::{Value, json};

const MODEL: &str = "iPhone16,1";
const SYSTEM: &str = "iOS 27.0";

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Device {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub appearance: String,
    pub font_scale: f64,
    pub locale: String,
    pub discord_version: String,
    pub silent: bool,
}

impl Default for Device {
    fn default() -> Self {
        Device {
            width: 393.0,
            height: 852.0,
            top: 59.0,
            bottom: 34.0,
            appearance: "dark".to_owned(),
            font_scale: 1.0,
            locale: "en-US".to_owned(),
            discord_version: String::new(),
            silent: false,
        }
    }
}

impl Device {
    pub fn screen(&self) -> Value {
        json!({
            "width": self.width,
            "height": self.height,
            "insets": { "top": self.top, "left": 0, "bottom": self.bottom, "right": 0 },
            "regions": [],
            "orientation": "portrait",
            "orientation_locked": true,
            "fold": null,
            "appearance": self.appearance,
            "font_scale": self.font_scale,
        })
    }

    pub fn environment(&self) -> Value {
        json!({
            "install_mode": "studio",
            "device": MODEL,
            "architecture": "arm64",
            "system": SYSTEM,
            "locale": self.locale,
        })
    }

    pub fn facts(&self) -> Value {
        json!({
            "push": { "registered": true },
            "compatibility": "supported",
            "phoenix": self.discord_version,
        })
    }
}

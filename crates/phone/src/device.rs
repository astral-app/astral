use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::theme::AS_RECORDED;

const IPHONE: (&str, &str) = ("iPhone16,1", "iOS 27.0");

const ALWAYS_OPENS: [&str; 7] = [
    "https:", "http:", "discord:", "astral:", "mailto:", "tel:", "sms:",
];

const ANDROID: (&str, &str) = ("Google Pixel 8", "Android 15");

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Fold {
    pub state: String,
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct App {
    pub name: String,
    pub opens: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Device {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
    pub fold: Option<Fold>,
    pub model: Option<String>,
    pub system: Option<String>,
    pub appearance: String,
    pub theme: Option<String>,
    pub android: bool,
    pub font_scale: f64,
    pub reduced_motion: bool,
    pub locale: String,
    pub discord_version: String,
    pub silent: bool,
    pub push: bool,
    pub apps: Vec<App>,
}

impl Default for Device {
    fn default() -> Self {
        Device {
            width: 393.0,
            height: 852.0,
            top: 59.0,
            bottom: 34.0,
            left: 0.0,
            right: 0.0,
            fold: None,
            model: None,
            system: None,
            appearance: "dark".to_owned(),
            theme: None,
            android: false,
            font_scale: 1.0,
            reduced_motion: false,
            locale: "en-US".to_owned(),
            discord_version: String::new(),
            silent: false,
            push: true,
            apps: Vec::new(),
        }
    }
}

impl Device {
    pub fn app_for(&self, url: &str) -> Option<&App> {
        self.apps
            .iter()
            .find(|app| app.opens.iter().any(|prefix| url.starts_with(prefix)))
    }

    pub fn can_open(&self, url: &str) -> bool {
        ALWAYS_OPENS.iter().any(|prefix| url.starts_with(prefix)) || self.app_for(url).is_some()
    }

    pub fn discord_theme(&self) -> &str {
        self.theme.as_deref().unwrap_or(AS_RECORDED)
    }

    pub fn screen(&self) -> Value {
        json!({
            "width": self.width,
            "height": self.height,
            "insets": { "top": self.top, "left": self.left, "bottom": self.bottom, "right": self.right },
            "regions": [],
            "orientation": if self.width > self.height { "landscape" } else { "portrait" },
            "orientation_locked": false,
            "fold": self.fold,
            "appearance": self.appearance,
            "font_scale": self.font_scale,
        })
    }

    pub fn environment(&self) -> Value {
        let (model, system) = if self.android { ANDROID } else { IPHONE };

        json!({
            "install_mode": "studio",
            "device": self.model.as_deref().unwrap_or(model),
            "architecture": "arm64",
            "system": self.system.as_deref().unwrap_or(system),
            "locale": self.locale,
        })
    }

    pub fn facts(&self) -> Value {
        json!({
            "push": { "registered": self.push },
            "compatibility": "supported",
            "phoenix": self.discord_version,
        })
    }
}

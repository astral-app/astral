use serde_json::{Value, json};

pub const ICON_URL: &str = "/studio-icon.svg";

pub fn manifest() -> Value {
    json!({
        "name": "astral addon studio",
        "short_name": "astral studio",
        "description": "Build astral addons against a simulated Discord, offline.",
        "start_url": "/studio",
        "scope": "/studio",
        "display": "standalone",
        "background_color": "#101014",
        "theme_color": "#101014",
        "icons": [{ "src": ICON_URL, "sizes": "any", "type": "image/svg+xml", "purpose": "any" }],
    })
}

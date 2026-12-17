use serde_json::{Value, json};

use crate::rest::visit;
use crate::routes::id_of;

const CHOICE: &str = "settings.appearance.theme:";
const FIRST_GRADIENT: u32 = 100;
const UNKNOWN_GRADIENT: &str = "vice_city_theme";
const ASH: &str = "Ash";

const APP_THEMES: [(u32, &str); 4] = [(1, "ash"), (2, "light"), (3, "dark"), (4, "onyx")];

pub const AUTOMATIC: &str = "automatic";
pub const DARK: &str = "dark";

fn gradient(label: &str) -> String {
    label.to_lowercase().replace(' ', "_")
}

pub fn choice_of(node: &Value) -> Option<String> {
    let number: u32 = id_of(node).strip_prefix(CHOICE)?.parse().ok()?;

    if number >= FIRST_GRADIENT {
        return node["props"]["accessibilityLabel"]
            .as_str()
            .map(gradient)
            .filter(|name| name != UNKNOWN_GRADIENT);
    }

    if number == 0 {
        return Some(AUTOMATIC.to_owned());
    }

    APP_THEMES
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, name)| (*name).to_owned())
}

pub fn mark(tree: &mut Value, chosen: &str) {
    visit(tree, &|node| {
        if !id_of(node).starts_with(CHOICE) {
            return;
        }

        let choice = choice_of(node);
        let is_chosen = choice.as_deref() == Some(chosen);
        node["props"]["accessibilityChecked"] = json!(is_chosen);
        node["props"]["accessibilitySelected"] = json!(is_chosen);

        if choice.as_deref() == Some("ash") {
            node["props"]["accessibilityLabel"] = json!(ASH);
        }
    });
}

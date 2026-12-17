use astral_mirror::{FOLLOW, NAME_FIELD, STATUS_FIELD};
use serde_json::Value;

use crate::routes::{Pressed, id_of};
use crate::server_settings::ROLE_COLOR;

pub const BROWSE: &str = "server.browse";
pub const STATUS: &str = "status";
pub const PROFILE: &str = "profile.edit";
pub const FILTERS: &str = "search.filters";
pub const HAS: &str = "search.has";
const CATEGORY: &str = "category-";
const FROM_ROW: &str = "menu-row-0";
const HAS_ROW: &str = "menu-row-2";
const KINDS: [&str; 9] = [
    "image", "video", "link", "file", "embed", "sound", "poll", "sticker", "forward",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errand {
    Follow(String),
    FollowCategory(String),
    SaveStatus,
    ClearStatusText,
    DeleteStatus,
    SaveProfile,
    FilterBy(&'static str),
    OpenHas,
    Color(u32),
    SaveColor,
    ResetColor,
    Visit(&'static str),
    Person(String),
    VoiceMode(String),
    MuteServer,
    ResetSorting,
    Back,
}

const LINKS: [(&str, &str, &str); 6] = [
    ("dms", "Favorites", "favorites"),
    ("home", "Favorites", "favorites"),
    ("you", "Edit Profile", PROFILE),
    ("you", "Edit custom status", STATUS),
    ("profile", "Edit Main Profile", PROFILE),
    ("account", "Edit custom status", STATUS),
];

fn label<'a>(pressed: &Pressed<'a>) -> &'a str {
    pressed.node["props"]["accessibilityLabel"]
        .as_str()
        .unwrap_or_default()
}

fn swatch(node: &Value) -> Option<u32> {
    let fill = node["props"]["background"].as_str()?.strip_prefix('#')?;

    u32::from_str_radix(fill.get(..6)?, 16).ok()
}

fn followed(id: &str) -> Option<Errand> {
    let target = id.strip_prefix(FOLLOW)?;

    Some(match target.strip_prefix(CATEGORY) {
        Some("none") => return None,
        Some(category) => Errand::FollowCategory(category.to_owned()),
        None => Errand::Follow(target.to_owned()),
    })
}

fn color(pressed: &Pressed<'_>) -> Option<Errand> {
    if !id_of(pressed.node).starts_with("role-color-sheet-") {
        return pressed.node["props"]["accessibilitySelected"]
            .is_boolean()
            .then(|| swatch(pressed.node).map(Errand::Color))
            .flatten();
    }

    match label(pressed) {
        "Save" => Some(Errand::SaveColor),
        "Reset" => Some(Errand::ResetColor),
        _ => None,
    }
}

pub fn errand(route: &str, pressed: &Pressed<'_>) -> Option<Errand> {
    let id = id_of(pressed.node);

    match (route, label(pressed)) {
        (BROWSE, _) => followed(id),
        (STATUS, "Save") => Some(Errand::SaveStatus),
        (STATUS, "Clear") => Some(Errand::ClearStatusText),
        (STATUS, _) if id == "custom-status-delete-row" => Some(Errand::DeleteStatus),
        (PROFILE, "Preview profile") => Some(Errand::Person(astral_mirror::ME.to_owned())),
        (PROFILE, "Save") => Some(Errand::SaveProfile),
        (FILTERS, _) if id == FROM_ROW => Some(Errand::FilterBy("from:")),
        (FILTERS, _) if id == HAS_ROW => Some(Errand::OpenHas),
        (HAS, kind) => KINDS
            .iter()
            .find(|known| **known == kind)
            .map(|kind| Errand::FilterBy(kind)),
        (ROLE_COLOR, _) => color(pressed),
        ("account", "Clear custom status") => Some(Errand::DeleteStatus),
        ("server.members" | "server.role.members", _) => id
            .strip_prefix("member-")
            .map(|person| Errand::Person(person.to_owned())),
        ("settings.voice.mode", mode @ ("Voice Activity" | "Push to Talk")) => {
            Some(Errand::VoiceMode(mode.to_owned()))
        }
        ("server.notifications", _) if id == "notify-mute" => Some(Errand::MuteServer),
        ("forum.sort", "Reset") => Some(Errand::ResetSorting),
        ("forum.guidelines", "Got It") | ("voice", "Minimize") => Some(Errand::Back),
        (place, name) => LINKS
            .iter()
            .find(|(route, label, _)| *route == place && *label == name)
            .map(|(_, _, page)| Errand::Visit(page)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Browse,
    Status,
    Name,
}

pub fn field(route: &str, label: &str) -> Option<Field> {
    match (route, label) {
        (BROWSE, _) => Some(Field::Browse),
        (STATUS, STATUS_FIELD) => Some(Field::Status),
        (PROFILE, NAME_FIELD) => Some(Field::Name),
        _ => None,
    }
}

use serde_json::{Value, json};

use super::state::{App, app, wire};
use crate::lua::host::theme_elements;
use crate::support::translations::{tr, tr_with};

pub const SETTING: &str = "tweaks";
pub const SHARED_PREFIX: &str = "astral-tweak:";
const STORE: &str = "astral";
const HIDE: &str = "hide";
const COLOR: &str = "color";
const BACKGROUND: &str = "background";
const FADED: f64 = 0.45;

pub const COLORS: [(&str, &str, &str); 9] = [
    ("red", "#f25c5c", "ASTRAL_TWEAK_COLOR_RED"),
    ("orange", "#f79a4b", "ASTRAL_TWEAK_COLOR_ORANGE"),
    ("yellow", "#f2d04b", "ASTRAL_TWEAK_COLOR_YELLOW"),
    ("green", "#4fc77b", "ASTRAL_TWEAK_COLOR_GREEN"),
    ("blue", "#5b9bf5", "ASTRAL_TWEAK_COLOR_BLUE"),
    ("purple", "#a57bf2", "ASTRAL_TWEAK_COLOR_PURPLE"),
    ("pink", "#f27bbd", "ASTRAL_TWEAK_COLOR_PINK"),
    ("white", "#ffffff", "ASTRAL_TWEAK_COLOR_WHITE"),
    ("gray", "#8a8b93", "ASTRAL_TWEAK_COLOR_GRAY"),
];

const SIZES: [(&str, f64); 3] = [("bigger", 1.25), ("much_bigger", 1.6), ("smaller", 0.85)];

/// A part of Discord a tweak may change. `can_hide` stays off for what nobody could do without.
#[derive(Debug, PartialEq)]
pub struct Element {
    pub name: &'static str,
    pub meaning: &'static str,
    title: &'static str,
    ids: &'static [&'static str],
    has_text: bool,
    can_hide: bool,
}

const fn button(
    name: &'static str,
    meaning: &'static str,
    title: &'static str,
    ids: &'static [&'static str],
) -> Element {
    Element {
        name,
        meaning,
        title,
        ids,
        has_text: false,
        can_hide: true,
    }
}

const fn words(
    name: &'static str,
    meaning: &'static str,
    title: &'static str,
    ids: &'static [&'static str],
    can_hide: bool,
) -> Element {
    Element {
        name,
        meaning,
        title,
        ids,
        has_text: true,
        can_hide,
    }
}

pub const ELEMENTS: [Element; 16] = [
    words(
        "usernames",
        "names above messages in a chat",
        "ASTRAL_TWEAK_ELEMENT_USERNAMES",
        &["message.author:"],
        false,
    ),
    words(
        "messages",
        "text of messages in a chat",
        "ASTRAL_TWEAK_ELEMENT_MESSAGES",
        &["message.content:"],
        false,
    ),
    words(
        "timestamps",
        "time next to a name in a chat",
        "ASTRAL_TWEAK_ELEMENT_TIMESTAMPS",
        &["message.timestamp:"],
        true,
    ),
    words(
        "reactions",
        "emoji reactions under a message",
        "ASTRAL_TWEAK_ELEMENT_REACTIONS",
        &["message.reaction:"],
        true,
    ),
    button(
        "add_reaction_button",
        "button that adds a reaction under a message",
        "ASTRAL_TWEAK_ELEMENT_ADD_REACTION_BUTTON",
        &["message.add_reaction:"],
    ),
    button(
        "avatars",
        "profile pictures next to messages",
        "ASTRAL_TWEAK_ELEMENT_AVATARS",
        &["message.avatar:"],
    ),
    button(
        "gift_button",
        "gift button next to the message box",
        "ASTRAL_TWEAK_ELEMENT_GIFT_BUTTON",
        &["composer.gift"],
    ),
    button(
        "voice_message_button",
        "microphone button next to the message box",
        "ASTRAL_TWEAK_ELEMENT_VOICE_MESSAGE_BUTTON",
        &["Record Voice Message"],
    ),
    button(
        "call_button",
        "voice call button in a direct message",
        "ASTRAL_TWEAK_ELEMENT_CALL_BUTTON",
        &["dm.call", "dm-call-button"],
    ),
    button(
        "video_button",
        "video call button in a direct message",
        "ASTRAL_TWEAK_ELEMENT_VIDEO_BUTTON",
        &["dm.video"],
    ),
    words(
        "channels",
        "channel names in the channel list",
        "ASTRAL_TWEAK_ELEMENT_CHANNELS",
        &["navigation.channel:"],
        false,
    ),
    words(
        "categories",
        "category names in the channel list",
        "ASTRAL_TWEAK_ELEMENT_CATEGORIES",
        &["navigation.category:"],
        false,
    ),
    button(
        "add_server_button",
        "button that adds a server",
        "ASTRAL_TWEAK_ELEMENT_ADD_SERVER_BUTTON",
        &["navigation.add_server"],
    ),
    words(
        "server_boosts",
        "Server Boosts row in the channel list",
        "ASTRAL_TWEAK_ELEMENT_SERVER_BOOSTS",
        &["guild.action:server_boosts"],
        true,
    ),
    words(
        "direct_messages",
        "people in the list of direct messages",
        "ASTRAL_TWEAK_ELEMENT_DIRECT_MESSAGES",
        &["dm.row:"],
        false,
    ),
    button(
        "quests",
        "Quest banner above the tabs",
        "ASTRAL_TWEAK_ELEMENT_QUESTS",
        &["quest-dock", "quest_dock"],
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Tweak {
    pub element: &'static str,
    pub change: String,
    pub on: bool,
}

pub fn element(name: &str) -> Option<&'static Element> {
    ELEMENTS.iter().find(|element| element.name == name)
}

pub fn element_title(name: &str) -> &'static str {
    element(name).map_or("", |element| tr(element.title))
}

fn hex(change: &str, kind: &str) -> Option<&'static str> {
    let color = change.strip_prefix(kind)?.strip_prefix('.')?;
    COLORS
        .iter()
        .find(|(name, ..)| *name == color)
        .map(|(_, hex, _)| *hex)
}

fn argb(hex: &str) -> Option<u32> {
    u32::from_str_radix(hex.strip_prefix('#')?, 16)
        .ok()
        .map(|rgb| 0xFF00_0000 | rgb)
}

impl Element {
    /// Every change this element takes, such as `hide` or `color.red`.
    pub fn changes(&self) -> Vec<String> {
        let sizes = SIZES.iter().filter(|_| self.has_text);
        let text_colors = COLORS.iter().filter(|_| self.has_text);

        self.can_hide
            .then(|| HIDE.to_owned())
            .into_iter()
            .chain(["fade".to_owned()])
            .chain(sizes.map(|(name, _)| (*name).to_owned()))
            .chain(text_colors.map(|(name, ..)| format!("{COLOR}.{name}")))
            .chain(
                COLORS
                    .iter()
                    .map(|(name, ..)| format!("{BACKGROUND}.{name}")),
            )
            .collect()
    }
}

/// What two changes of one element cannot both decide: how it looks, how big it is, or a colour.
fn part(change: &str) -> &str {
    match change.split('.').next().unwrap_or_default() {
        HIDE | "fade" => "look",
        COLOR => COLOR,
        BACKGROUND => BACKGROUND,
        _ => "size",
    }
}

fn sentence(kind: &str) -> &'static str {
    match kind {
        HIDE => "ASTRAL_TWEAK_HIDE",
        "bigger" => "ASTRAL_TWEAK_BIGGER",
        "much_bigger" => "ASTRAL_TWEAK_MUCH_BIGGER",
        "smaller" => "ASTRAL_TWEAK_SMALLER",
        COLOR => "ASTRAL_TWEAK_COLOR",
        BACKGROUND => "ASTRAL_TWEAK_BACKGROUND",
        _ => "ASTRAL_TWEAK_FADE",
    }
}

impl Tweak {
    pub fn new(name: &str, change: &str) -> Option<Self> {
        let found = element(name)?;

        found
            .changes()
            .iter()
            .any(|allowed| allowed == change)
            .then(|| Self {
                element: found.name,
                change: change.to_owned(),
                on: true,
            })
    }

    pub fn code(&self) -> String {
        format!("{}:{}", self.element, self.change)
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let (element, change) = code.trim().split_once(':')?;
        Self::new(element, change)
    }

    pub fn title(&self) -> String {
        let what = element_title(self.element).to_owned();
        let (kind, color) = self.change.split_once('.').unwrap_or((&self.change, ""));
        let color = COLORS
            .iter()
            .find(|(name, ..)| *name == color)
            .map(|(_, _, title)| tr(title).to_owned())
            .unwrap_or_default();

        tr_with(sentence(kind), &[("what", what), ("color", color)])
    }

    fn rules(&self) -> Vec<Value> {
        let mut style = json!({});
        let size = SIZES.iter().find(|(name, _)| *name == self.change);

        if self.change == HIDE {
            style["hidden"] = json!(true);
        } else if let Some((_, scale)) = size {
            style["text_scale"] = json!(scale);
        } else if let Some(color) = hex(&self.change, COLOR).and_then(argb) {
            style["text_color"] = json!(color);
        } else if let Some(color) = hex(&self.change, BACKGROUND).and_then(argb) {
            style["background"] = json!(color);
        } else {
            style["opacity"] = json!(FADED);
        }

        element(self.element)
            .into_iter()
            .flat_map(|element| element.ids)
            .map(|id| {
                let mut rule = style.clone();
                rule["id"] = json!(id);
                rule
            })
            .collect()
    }
}

pub fn read(saved: &Value) -> Vec<Tweak> {
    saved
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let tweak = Tweak::from_code(entry["change"].as_str()?)?;
            let on = entry["on"].as_bool().unwrap_or(true);
            Some(Tweak { on, ..tweak })
        })
        .fold(Vec::new(), with)
}

pub fn written(tweaks: &[Tweak]) -> Value {
    tweaks
        .iter()
        .map(|tweak| json!({ "change": tweak.code(), "on": tweak.on }))
        .collect()
}

/// The list with `added` in it, in place of what it contradicts.
pub fn with(mut tweaks: Vec<Tweak>, added: Tweak) -> Vec<Tweak> {
    tweaks.retain(|tweak| {
        tweak.element != added.element || part(&tweak.change) != part(&added.change)
    });

    tweaks.push(added);
    tweaks
}

pub fn rules(tweaks: &[Tweak]) -> Value {
    tweaks
        .iter()
        .filter(|tweak| tweak.on)
        .flat_map(Tweak::rules)
        .collect()
}

pub fn all(current: &App) -> Vec<Tweak> {
    serde_json::from_str(&current.text(STORE, SETTING, "[]"))
        .map(|saved| read(&saved))
        .unwrap_or_default()
}

/// Draws the saved tweaks, and none in safe mode, so a bad one can always be taken back.
pub fn apply(current: &App) {
    let held_back = current.flag(STORE, "safe-mode", false)
        || current.recovering()
        || super::recovery::safe_starting();
    let tweaks = if held_back { Vec::new() } else { all(current) };

    let changed = {
        let _held = wire();
        theme_elements::set_own(theme_elements::parse(&rules(&tweaks)))
    };

    if changed {
        super::platform::request_decoration_refresh();
    }
}

fn save(current: &App, tweaks: &[Tweak]) {
    current.set(STORE, SETTING, Value::String(written(tweaks).to_string()));
    apply(current);
}

pub fn add(tweak: Tweak) {
    if let Some(current) = app() {
        save(current, &with(all(current), tweak));
    }
}

pub fn set_on(code: &str, on: bool) {
    let Some(current) = app() else { return };
    let mut tweaks = all(current);

    for tweak in tweaks.iter_mut().filter(|tweak| tweak.code() == code) {
        tweak.on = on;
    }

    save(current, &tweaks);
}

pub fn remove(code: &str) {
    let Some(current) = app() else { return };
    let mut tweaks = all(current);
    tweaks.retain(|tweak| tweak.code() != code);
    save(current, &tweaks);
}

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::state::{App, app};
use crate::support::question::Detail;
use crate::support::translations::{tr, tr_with};

pub const KEY_PREFIX: &str = "local-addon.";
pub const RUNNER: &str = "astral.local-addons";
pub const MAX_ADDONS: usize = 50;
pub const MAX_WISH: usize = 200;
const STORE: &str = "astral";
const MAX_TEXT: usize = 200;
const MAX_LABEL: usize = 40;
const MAX_WORDS: usize = 6;
const MAX_ACTIONS: usize = 3;
const PLACEHOLDERS: [&str; 3] = ["{message}", "{name}", "{channel}"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Incoming,
    Outgoing,
    Button,
    AppOpens,
    EveryDay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Anywhere,
    DirectMessages,
    Servers,
    MentionsMe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Notify,
    Banner,
    Vibrate,
    Chime,
    ReadAloud,
    Hide,
    Copy,
    Replace,
    AddBefore,
    AddAfter,
    Uppercase,
    Lowercase,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalAddon {
    #[serde(skip)]
    pub id: String,
    pub wish: String,
    pub on: bool,
    pub kind: Kind,
    pub actions: Vec<Action>,
    #[serde(skip_serializing_if = "is_anywhere")]
    pub place: Place,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub person: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub channel: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub time: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub find: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
}

fn is_anywhere(place: &Place) -> bool {
    *place == Place::Anywhere
}

impl Kind {
    const fn does(self, action: Action) -> bool {
        match action {
            Action::Notify | Action::Banner | Action::Vibrate | Action::Chime => {
                matches!(self, Self::Incoming | Self::AppOpens | Self::EveryDay)
            }
            Action::ReadAloud => !matches!(self, Self::Outgoing),
            Action::Hide => matches!(self, Self::Incoming),
            Action::Copy => matches!(self, Self::Button),
            Action::Replace
            | Action::AddBefore
            | Action::AddAfter
            | Action::Uppercase
            | Action::Lowercase => matches!(self, Self::Outgoing),
        }
    }
}

impl Action {
    const fn has_words(self) -> bool {
        matches!(self, Self::Notify | Self::Banner | Self::ReadAloud)
    }

    const fn adds_text(self) -> bool {
        matches!(self, Self::AddBefore | Self::AddAfter)
    }

    const fn line(self) -> (&'static str, &'static str) {
        match self {
            Self::Notify => ("res://ic_mana_bell", "ASTRAL_LOCAL_ADDON_NOTIFY"),
            Self::Banner => ("res://ic_mana_chat", "ASTRAL_LOCAL_ADDON_BANNER"),
            Self::Vibrate => ("res://ic_mana_mobile_phone", "ASTRAL_LOCAL_ADDON_VIBRATE"),
            Self::Chime => ("res://ic_mana_music", "ASTRAL_LOCAL_ADDON_CHIME"),
            Self::ReadAloud => ("res://ic_mana_voice_normal", "ASTRAL_LOCAL_ADDON_READ"),
            Self::Hide => ("res://ic_mana_eye_slash", "ASTRAL_LOCAL_ADDON_HIDE"),
            Self::Copy => ("res://ic_mana_copy", "ASTRAL_LOCAL_ADDON_COPY"),
            Self::Replace => ("res://ic_mana_pencil", "ASTRAL_LOCAL_ADDON_REPLACE"),
            Self::AddBefore => ("res://ic_mana_pencil", "ASTRAL_LOCAL_ADDON_ADD_BEFORE"),
            Self::AddAfter => ("res://ic_mana_pencil", "ASTRAL_LOCAL_ADDON_ADD_AFTER"),
            Self::Uppercase => ("res://ic_mana_pencil", "ASTRAL_LOCAL_ADDON_UPPERCASE"),
            Self::Lowercase => ("res://ic_mana_pencil", "ASTRAL_LOCAL_ADDON_LOWERCASE"),
        }
    }
}

fn is_time(text: &str) -> bool {
    text.split_once(':').is_some_and(|(hours, minutes)| {
        hours.len() == 2
            && minutes.len() == 2
            && hours.parse::<u8>().is_ok_and(|hours| hours < 24)
            && minutes.parse::<u8>().is_ok_and(|minutes| minutes < 60)
    })
}

fn is_line(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}

impl LocalAddon {
    pub fn is_sound(&self) -> bool {
        let fits = is_line(&self.wish, MAX_WISH)
            && is_line(&self.label, MAX_LABEL)
            && [&self.person, &self.channel, &self.find, &self.text]
                .iter()
                .all(|text| is_line(text, MAX_TEXT))
            && self.words.len() <= MAX_WORDS
            && self
                .words
                .iter()
                .all(|word| !word.is_empty() && is_line(word, MAX_TEXT));
        let acts = (1..=MAX_ACTIONS).contains(&self.actions.len())
            && self.actions.iter().all(|action| self.kind.does(*action));

        fits && acts && self.is_complete()
    }

    fn is_complete(&self) -> bool {
        let speaks = !self.text.is_empty() || !self.actions.iter().any(|action| action.has_words());

        match self.kind {
            Kind::Incoming => {
                let picks = self.place != Place::Anywhere
                    || !self.person.is_empty()
                    || !self.channel.is_empty()
                    || !self.words.is_empty();
                picks || !self.actions.contains(&Action::Hide)
            }
            Kind::Outgoing => {
                let finds = !self.find.is_empty() && self.find != self.text;
                let adds = !self.text.is_empty();

                self.actions.iter().all(|action| {
                    (*action != Action::Replace || finds) && (!action.adds_text() || adds)
                })
            }
            Kind::Button => {
                !self.label.is_empty() && PLACEHOLDERS.iter().any(|name| self.text.contains(name))
            }
            Kind::AppOpens => speaks,
            Kind::EveryDay => speaks && is_time(&self.time),
        }
    }

    fn starts(&self) -> Detail {
        let (icon, text) = match self.kind {
            Kind::Incoming if self.person.is_empty() => (
                "res://ic_mana_chat",
                tr("ASTRAL_LOCAL_ADDON_INCOMING").into(),
            ),
            Kind::Incoming => (
                "res://ic_mana_chat",
                tr_with(
                    "ASTRAL_LOCAL_ADDON_INCOMING_FROM",
                    &[("name", self.person.clone())],
                ),
            ),
            Kind::Outgoing => (
                "res://ic_mana_send_message",
                tr("ASTRAL_LOCAL_ADDON_OUTGOING").into(),
            ),
            Kind::Button => (
                "res://ic_mana_hand_request_speak",
                tr_with(
                    "ASTRAL_LOCAL_ADDON_BUTTON",
                    &[("label", self.label.clone())],
                ),
            ),
            Kind::AppOpens => (
                "res://ic_mana_home",
                tr("ASTRAL_LOCAL_ADDON_APP_OPENS").into(),
            ),
            Kind::EveryDay => (
                "res://ic_mana_clock",
                tr_with(
                    "ASTRAL_LOCAL_ADDON_EVERY_DAY",
                    &[("time", self.time.clone())],
                ),
            ),
        };

        Detail::new(icon, text)
    }

    fn limits(&self) -> Vec<Detail> {
        let place = match self.place {
            Place::Anywhere => None,
            Place::DirectMessages => Some("ASTRAL_LOCAL_ADDON_ONLY_DMS"),
            Place::Servers => Some("ASTRAL_LOCAL_ADDON_ONLY_SERVERS"),
            Place::MentionsMe => Some("ASTRAL_LOCAL_ADDON_ONLY_MENTIONS"),
        };
        let channel = (!self.channel.is_empty()).then(|| {
            tr_with(
                "ASTRAL_LOCAL_ADDON_ONLY_CHANNEL",
                &[("name", self.channel.clone())],
            )
        });
        let words = (!self.words.is_empty()).then(|| {
            tr_with(
                "ASTRAL_LOCAL_ADDON_ONLY_WORDS",
                &[("words", self.words.join(", "))],
            )
        });

        place
            .map(|place| tr(place).to_owned())
            .into_iter()
            .chain(channel)
            .chain(words)
            .map(|text| Detail::new("res://ic_mana_filter", text))
            .collect()
    }

    pub fn explained(&self) -> Vec<Detail> {
        let values = [("text", self.text.clone()), ("find", self.find.clone())];
        let does = self.actions.iter().map(|action| {
            let (icon, text) = action.line();
            let says = action.has_words() && !self.text.is_empty();
            let words = if says {
                format!("{}: {}", tr(text), self.text)
            } else {
                tr_with(text, &values)
            };
            Detail::new(icon, words)
        });

        std::iter::once(self.starts())
            .chain(self.limits())
            .chain(does)
            .collect()
    }

    pub fn summary(&self) -> String {
        self.explained()
            .into_iter()
            .map(|detail| detail.text)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

pub fn read(id: &str, saved: &Value) -> Option<LocalAddon> {
    let mut addon: LocalAddon = serde_json::from_str(saved.as_str()?).ok()?;
    addon.id = id.to_owned();

    addon.is_sound().then_some(addon)
}

pub fn all(current: &App) -> Vec<LocalAddon> {
    let snapshot = current
        .settings()
        .map_or(Value::Null, |mut settings| settings.snapshot());

    snapshot[STORE]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| read(key.strip_prefix(KEY_PREFIX)?, value))
        .take(MAX_ADDONS)
        .collect()
}

pub fn find(current: &App, id: &str) -> Option<LocalAddon> {
    read(
        id,
        &Value::String(current.text(STORE, &format!("{KEY_PREFIX}{id}"), "")),
    )
}

pub fn running() -> Value {
    let Some(current) = app() else {
        return json!([]);
    };
    let held_back = current.flag(STORE, "safe-mode", false)
        || current.recovering()
        || super::recovery::safe_starting();

    if held_back {
        return json!([]);
    }

    all(current)
        .iter()
        .filter(|addon| addon.on)
        .filter_map(|addon| {
            let mut given = serde_json::to_value(addon).ok()?;
            given["id"] = json!(addon.id);
            Some(given)
        })
        .collect()
}

pub fn is_key(key: &str) -> bool {
    key.starts_with(KEY_PREFIX)
}

pub fn restart() {
    crate::lua::host::reload(RUNNER);
}

fn new_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_micros());

    format!("{now:x}")
}

pub fn save(current: &App, mut addon: LocalAddon) -> bool {
    if !addon.is_sound() {
        return false;
    }

    if addon.id.is_empty() {
        if all(current).len() >= MAX_ADDONS {
            return false;
        }

        addon.id = new_id();
    }

    let Ok(saved) = serde_json::to_string(&addon) else {
        return false;
    };
    current.set(
        STORE,
        &format!("{KEY_PREFIX}{}", addon.id),
        Value::String(saved),
    );
    restart();

    true
}

pub fn remove(current: &App, id: &str) {
    current.remove(STORE, &format!("{KEY_PREFIX}{id}"));
    restart();
}

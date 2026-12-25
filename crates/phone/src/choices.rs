use std::collections::BTreeMap;

use astral_mirror::{Choice, ChoiceOption, Snapshot, channel_option};
use serde_json::Value;

use crate::server_settings::OVERVIEW;

pub const CHOICE: &str = "choice";
pub const SHORT_CHOICE: &str = "choice.short";
pub const COMMUNITY: &str = "server.community";
const FILTERS: &str = "settings.social.filters";
const SEXUAL: &str = "Mature Sexual Media";
const GRAPHIC: &str = "Graphic Media";
const FRIENDS: &str = "Direct messages from friends";
const OTHERS: &str = "Direct messages from others";
const SERVERS: &str = "Messages in server channels";
const PRIVATE: &[&str] = &["Show", "Blur", "Block"];
const PUBLIC: &[&str] = &["Show", "Blur"];

const LANGUAGES: [(&str, &str); 30] = [
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("en-US", "English"),
    ("es-ES", "Español"),
    ("es-419", "Español, LATAM"),
    ("fr", "Français"),
    ("hr", "Hrvatski"),
    ("it", "Italiano"),
    ("lt", "Lietuviškai"),
    ("hu", "Magyar"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("pl", "Polski"),
    ("pt-BR", "Português do Brasil"),
    ("ro", "Română"),
    ("fi", "Suomi"),
    ("sv-SE", "Svenska"),
    ("vi", "Tiếng Việt"),
    ("tr", "Türkçe"),
    ("cs", "Čeština"),
    ("el", "Ελληνικά"),
    ("bg", "български"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("hi", "हिंदी"),
    ("th", "ไทย"),
    ("zh-CN", "中文"),
    ("ja", "日本語"),
    ("zh-TW", "繁體中文"),
    ("ko", "한국어"),
];

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Channel {
        field: &'static str,
        none: Option<&'static str>,
        kind: &'static str,
        prefix: &'static str,
    },
    Language(&'static str),
    Listed {
        options: &'static [&'static str],
        usual: &'static str,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Question {
    route: &'static str,
    control: &'static str,
    title: &'static str,
    detail: &'static str,
    kind: Kind,
}

const fn channel(
    route: &'static str,
    control: &'static str,
    field: &'static str,
    none: Option<&'static str>,
    kind: &'static str,
    prefix: &'static str,
) -> Question {
    Question {
        route,
        control,
        title: "Select a Channel",
        detail: "",
        kind: Kind::Channel {
            field,
            none,
            kind,
            prefix,
        },
    }
}

const fn filter(
    control: &'static str,
    title: &'static str,
    detail: &'static str,
    options: &'static [&'static str],
    usual: &'static str,
) -> Question {
    Question {
        route: FILTERS,
        control,
        title,
        detail,
        kind: Kind::Listed { options, usual },
    }
}

const fn listed(
    route: &'static str,
    control: &'static str,
    title: &'static str,
    options: &'static [&'static str],
    usual: &'static str,
) -> Question {
    Question {
        route,
        control,
        title,
        detail: "",
        kind: Kind::Listed { options, usual },
    }
}

const INVITE_SETTINGS: &str = "invite.link";

const EXPIRE_AFTER: &[&str] = &[
    "30 minutes",
    "1 hour",
    "6 hours",
    "12 hours",
    "1 day",
    "7 days",
    "30 days",
    "Never",
];

const MAX_USES: &[&str] = &[
    "No limit", "1 use", "5 uses", "10 uses", "25 uses", "50 uses", "100 uses",
];

static QUESTIONS: [Question; 14] = [
    listed(
        INVITE_SETTINGS,
        "invite-settings-max-age",
        "Expire After",
        EXPIRE_AFTER,
        "30 days",
    ),
    listed(
        INVITE_SETTINGS,
        "invite-settings-max-uses",
        "Max Uses",
        MAX_USES,
        "No limit",
    ),
    channel(
        OVERVIEW,
        "Inactive Channel",
        "afk_channel_id",
        Some("No Inactive Channel"),
        "voice",
        "",
    ),
    channel(
        OVERVIEW,
        "Channel",
        "system_channel_id",
        Some("No System Messages"),
        "text",
        "",
    ),
    channel(
        COMMUNITY,
        "Rules Channel",
        "rules_channel_id",
        None,
        "text",
        "#",
    ),
    channel(
        COMMUNITY,
        "Community Updates Channel",
        "public_updates_channel_id",
        None,
        "text",
        "#",
    ),
    channel(
        COMMUNITY,
        "Safety Notifications Channel",
        "safety_alerts_channel_id",
        None,
        "text",
        "#",
    ),
    Question {
        route: COMMUNITY,
        control: "Primary Language",
        title: "Select a Primary Language",
        detail: "",
        kind: Kind::Language("preferred_locale"),
    },
    filter(
        "sensitive-explicit-friend-dms",
        SEXUAL,
        FRIENDS,
        PRIVATE,
        "Block",
    ),
    filter(
        "sensitive-explicit-non-friend-dms",
        SEXUAL,
        OTHERS,
        PRIVATE,
        "Block",
    ),
    filter("sensitive-explicit-guilds", SEXUAL, SERVERS, PUBLIC, "Blur"),
    filter(
        "sensitive-gore-friend-dms",
        GRAPHIC,
        FRIENDS,
        PRIVATE,
        "Block",
    ),
    filter(
        "sensitive-gore-non-friend-dms",
        GRAPHIC,
        OTHERS,
        PRIVATE,
        "Block",
    ),
    filter("sensitive-gore-guilds", GRAPHIC, SERVERS, PUBLIC, "Blur"),
];

pub enum Outcome {
    Setting(&'static str, Value),
    Kept(&'static str, String),
}

pub fn question(route: &str, control: &str) -> Option<&'static Question> {
    QUESTIONS
        .iter()
        .find(|question| question.route == route && question.control == control)
}

fn plain(name: &str) -> ChoiceOption {
    ChoiceOption {
        id: name.to_owned(),
        name: name.to_owned(),
        icon: String::new(),
        detail: String::new(),
    }
}

impl Question {
    pub const fn page(&self) -> &'static str {
        if self.detail.is_empty() {
            CHOICE
        } else {
            SHORT_CHOICE
        }
    }

    pub fn kept<'a>(&self, answers: &'a BTreeMap<&'static str, String>) -> Option<&'a String> {
        answers.get(self.control)
    }

    pub fn choice(&self, snapshot: &Snapshot, values: &Value, kept: Option<&String>) -> Choice {
        let (options, chosen) = match &self.kind {
            Kind::Channel {
                field, none, kind, ..
            } => {
                let nothing = none.map(|name| ChoiceOption {
                    id: String::from("none"),
                    icon: String::from("res://rn_ic_input_clear_24px"),
                    ..plain(name)
                });
                let channels = snapshot
                    .channels
                    .iter()
                    .filter(|channel| channel.kind == *kind)
                    .map(channel_option);

                (
                    nothing.into_iter().chain(channels).collect(),
                    values[field].as_str().unwrap_or("none").to_owned(),
                )
            }
            Kind::Language(field) => (
                LANGUAGES
                    .iter()
                    .map(|(code, name)| ChoiceOption {
                        id: (*code).to_owned(),
                        ..plain(name)
                    })
                    .collect(),
                values[field].as_str().unwrap_or("en-US").to_owned(),
            ),
            Kind::Listed { options, usual } => (
                options.iter().map(|name| plain(name)).collect(),
                kept.map_or_else(|| (*usual).to_owned(), Clone::clone),
            ),
        };

        Choice {
            title: self.title.to_owned(),
            detail: self.detail.to_owned(),
            options,
            chosen,
            ..Choice::default()
        }
    }

    pub fn outcome(&self, picked: &str) -> Outcome {
        match &self.kind {
            Kind::Channel { field, .. } if picked == "none" => Outcome::Setting(field, Value::Null),
            Kind::Channel { field, .. } | Kind::Language(field) => {
                Outcome::Setting(field, picked.into())
            }
            Kind::Listed { .. } => Outcome::Kept(self.control, picked.to_owned()),
        }
    }

    fn shown(&self, snapshot: &Snapshot, values: &Value) -> Option<String> {
        match &self.kind {
            Kind::Channel {
                field,
                none,
                prefix,
                ..
            } => match values.get(*field)? {
                Value::Null => none.map(str::to_owned),
                id => snapshot
                    .channel(id.as_str()?)
                    .map(|channel| format!("{prefix}{}", channel.name)),
            },
            Kind::Language(field) => {
                let code = values[*field].as_str()?;

                LANGUAGES
                    .iter()
                    .find(|(known, _)| *known == code)
                    .map(|(_, name)| (*name).to_owned())
            }
            Kind::Listed { .. } => None,
        }
    }
}

pub fn answers(route: &str, snapshot: &Snapshot, values: &Value) -> Vec<(String, String)> {
    QUESTIONS
        .iter()
        .filter(|question| question.route == route)
        .filter_map(|question| {
            Some((
                question.control.to_owned(),
                question.shown(snapshot, values)?,
            ))
        })
        .collect()
}

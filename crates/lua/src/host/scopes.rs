use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

use serde_json::{Value, json};

pub const MAX_IDS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Everywhere,
    Only,
    Except,
}

impl Mode {
    pub fn parse(text: &str) -> Self {
        match text {
            "only" => Mode::Only,
            "except" => Mode::Except,
            _ => Mode::Everywhere,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Everywhere => "everywhere",
            Mode::Only => "only",
            Mode::Except => "except",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub mode: Mode,
    pub guilds: Vec<String>,
    pub channels: Vec<String>,
}

impl Scope {
    pub fn parse(value: &Value) -> Self {
        let ids = |field: &str| -> Vec<String> {
            value[field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|id| is_id(id))
                .take(MAX_IDS)
                .map(str::to_owned)
                .collect()
        };

        Scope {
            mode: Mode::parse(value["mode"].as_str().unwrap_or_default()),
            guilds: ids("guilds"),
            channels: ids("channels"),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "mode": self.mode.name(), "guilds": self.guilds, "channels": self.channels })
    }

    /// Whether a channel, or the channel its thread belongs to, was chosen.
    fn names(&self, channel: &str) -> bool {
        let is_chosen = |channel: &str| self.channels.iter().any(|id| id == channel);

        !self.channels.is_empty()
            && (is_chosen(channel)
                || super::threads::parent_of(channel).is_some_and(|parent| is_chosen(&parent)))
    }

    fn matches(&self, guild: Option<&str>, channel: Option<&str>) -> bool {
        channel.is_some_and(|channel| self.names(channel))
            || guild.is_some_and(|guild| self.guilds.iter().any(|id| id == guild))
    }

    pub fn allows(&self, guild: Option<&str>, channel: Option<&str>) -> bool {
        if guild.is_none() && channel.is_none() {
            return true;
        }

        match self.mode {
            Mode::Everywhere => true,
            Mode::Only => self.matches(guild, channel),
            Mode::Except => !self.matches(guild, channel),
        }
    }

    pub fn limits(&self) -> bool {
        self.mode != Mode::Everywhere && !(self.guilds.is_empty() && self.channels.is_empty())
    }
}

static SCOPES: RwLock<Option<HashMap<String, Scope>>> = RwLock::new(None);

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn key(identifier: &str) -> String {
    format!("{identifier}.scope")
}

fn with_scope<T>(identifier: &str, work: impl FnOnce(&Scope) -> T) -> T {
    if let Some(scope) = SCOPES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|scopes| scopes.get(identifier))
    {
        return work(scope);
    }

    let scope = super::stored(&key(identifier))
        .map(|value| Scope::parse(&value))
        .unwrap_or_default();
    let result = work(&scope);
    SCOPES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(identifier.to_owned(), scope);
    result
}

pub fn get(identifier: &str) -> Scope {
    with_scope(identifier, Scope::clone)
}

pub fn set(identifier: &str, scope: Scope) {
    let stored = if scope.limits() || scope != Scope::default() {
        scope.to_json()
    } else {
        Value::Null
    };

    super::store(&key(identifier), stored);
    SCOPES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(identifier.to_owned(), scope);
    super::refresh_decorations();
    crate::wire::patch::refresh_all_node_patches();
}

pub fn forget_cache() {
    *SCOPES.write().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn allows(identifier: &str, guild: Option<&str>, channel: Option<&str>) -> bool {
    with_scope(identifier, |scope| scope.allows(guild, channel))
}

pub fn allows_payload(identifier: &str, payload: &Value) -> bool {
    with_scope(identifier, |scope| {
        if !scope.limits() {
            return true;
        }

        let text = |field: &str| payload[field].as_str().filter(|id| !id.is_empty());
        let channel = text("channel_id");
        let guild = text("guild_id")
            .map(str::to_owned)
            .or_else(|| channel.and_then(super::hooks::guild_of));
        scope.allows(guild.as_deref(), channel)
    })
}

pub fn allows_channel(identifier: &str, channel: u64) -> bool {
    with_scope(identifier, |scope| {
        if !scope.limits() || channel == 0 {
            return true;
        }

        let channel = channel.to_string();
        let guild = super::hooks::guild_of(&channel);
        scope.allows(guild.as_deref(), Some(&channel))
    })
}

pub fn allows_id(identifier: &str, channel: &str) -> bool {
    allows_channel(identifier, channel.parse().unwrap_or(0))
}

/// Whether a request belongs to a place where the plugin runs. One without a server or channel
/// in its path belongs everywhere.
pub fn allows_request(identifier: &str, path: &str) -> bool {
    with_scope(identifier, |scope| {
        if !scope.limits() {
            return true;
        }

        let mut route = super::http::api_path(path).split('/').skip(1);

        let id = |id: Option<&str>| id.filter(|id| is_id(id)).map(str::to_owned);

        match route.next() {
            Some("channels") => {
                let channel = id(route.next());
                let guild = channel.as_deref().and_then(super::hooks::guild_of);
                scope.allows(guild.as_deref(), channel.as_deref())
            }
            Some("guilds") => scope.allows(id(route.next()).as_deref(), None),
            _ => true,
        }
    })
}

pub fn any_limited() -> bool {
    SCOPES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_some_and(|scopes| scopes.values().any(Scope::limits))
}

fn channel_changed(_: u64) {
    if any_limited() {
        crate::wire::patch::refresh_all_node_patches();
        crate::support::executor::spawn(super::redraw);
    }

    super::exceptions::situation_changed();
}

pub fn install() {
    crate::wire::ids::on_channel_change(channel_changed);
}

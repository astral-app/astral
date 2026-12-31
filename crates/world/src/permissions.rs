use serde_json::Value;

pub const CREATE_INVITES: u64 = 1;
pub const KICK_MEMBERS: u64 = 1 << 1;
pub const BAN_MEMBERS: u64 = 1 << 2;
pub const ADMINISTRATOR: u64 = 1 << 3;
pub const MANAGE_CHANNELS: u64 = 1 << 4;
pub const MANAGE_GUILD: u64 = 1 << 5;
pub const ADD_REACTIONS: u64 = 1 << 6;
pub const VIEW_AUDIT_LOG: u64 = 1 << 7;
pub const VIEW_CHANNEL: u64 = 1 << 10;
pub const SEND_MESSAGES: u64 = 1 << 11;
pub const MANAGE_MESSAGES: u64 = 1 << 13;
pub const EMBED_LINKS: u64 = 1 << 14;
pub const ATTACH_FILES: u64 = 1 << 15;
pub const READ_HISTORY: u64 = 1 << 16;
pub const MENTION_EVERYONE: u64 = 1 << 17;
pub const CONNECT: u64 = 1 << 20;
pub const MUTE_MEMBERS: u64 = 1 << 22;
pub const MOVE_MEMBERS: u64 = 1 << 24;
pub const CHANGE_NICKNAME: u64 = 1 << 26;
pub const MANAGE_NICKNAMES: u64 = 1 << 27;
pub const MANAGE_ROLES: u64 = 1 << 28;
pub const MANAGE_WEBHOOKS: u64 = 1 << 29;
pub const MANAGE_EXPRESSIONS: u64 = 1 << 30;
pub const REQUEST_TO_SPEAK: u64 = 1 << 32;
pub const MANAGE_EVENTS: u64 = 1 << 33;
pub const MANAGE_THREADS: u64 = 1 << 34;
pub const CREATE_PUBLIC_THREADS: u64 = 1 << 35;
pub const SEND_IN_THREADS: u64 = 1 << 38;
pub const MODERATE_MEMBERS: u64 = 1 << 40;
pub const USE_SOUNDBOARD: u64 = 1 << 42;
pub const CREATE_EXPRESSIONS: u64 = 1 << 43;
pub const CREATE_EVENTS: u64 = 1 << 44;
pub const SEND_VOICE_MESSAGES: u64 = 1 << 46;
pub const SEND_POLLS: u64 = 1 << 49;
pub const PIN_MESSAGES: u64 = 1 << 51;
pub const BYPASS_SLOWMODE: u64 = 1 << 52;
pub const EVERYTHING: u64 = (1 << 53) - 1;

pub const MEMBER: u64 = CREATE_INVITES
    | VIEW_CHANNEL
    | SEND_MESSAGES
    | EMBED_LINKS
    | ATTACH_FILES
    | READ_HISTORY
    | ADD_REACTIONS
    | CONNECT
    | CHANGE_NICKNAME
    | CREATE_PUBLIC_THREADS
    | SEND_IN_THREADS
    | SEND_VOICE_MESSAGES
    | SEND_POLLS
    | REQUEST_TO_SPEAK
    | USE_SOUNDBOARD;

pub fn bits(value: &Value) -> u64 {
    value
        .as_str()
        .and_then(|text| text.parse().ok())
        .or_else(|| value.as_u64())
        .unwrap_or_default()
}

fn apply(granted: u64, overwrite: &Value) -> u64 {
    (granted & !bits(&overwrite["deny"])) | bits(&overwrite["allow"])
}

pub fn in_channel(base: u64, guild: &str, user: &str, roles: &[String], overwrites: &Value) -> u64 {
    if base & ADMINISTRATOR != 0 {
        return EVERYTHING;
    }

    let entries: Vec<&Value> = overwrites.as_array().into_iter().flatten().collect();
    let mut granted = base;

    if let Some(everyone) = entries.iter().find(|entry| entry["id"] == guild) {
        granted = apply(granted, everyone);
    }

    let (mut allow, mut deny) = (0, 0);

    for entry in entries
        .iter()
        .filter(|entry| roles.iter().any(|role| entry["id"] == role.as_str()))
    {
        allow |= bits(&entry["allow"]);
        deny |= bits(&entry["deny"]);
    }

    granted = (granted & !deny) | allow;

    if let Some(own) = entries.iter().find(|entry| entry["id"] == user) {
        granted = apply(granted, own);
    }

    if granted & VIEW_CHANNEL == 0 {
        return 0;
    }

    granted
}

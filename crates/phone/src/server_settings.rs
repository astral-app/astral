use serde_json::{Map, Value, json};

use crate::controls::{self, Controls};
use crate::pages;
use crate::routes::{Pressed, id_of, listens};

pub const SERVER: &str = "server";
pub const OVERVIEW: &str = "server.overview";
pub const CHANNELS: &str = "server.channels";
pub const CHANNEL: &str = "server.channel";
pub const ROLES: &str = "server.roles";
pub const ROLE: &str = "server.role";
pub const PERMISSIONS: &str = "server.permissions";
pub const MEMBERS: &str = "server.members";
pub const ROLE_MEMBERS: &str = "server.role.members";
pub const ROLE_COLOR: &str = "server.role.color";
pub const CHANNEL_CATEGORY: &str = "server.channel.category";
pub const CHANNEL_PERMISSIONS: &str = "server.channel.permissions";
pub const MODERATION: &str = "server.moderation";

const EVERYONE: &str = "role-everyone";
const NOTICES: &str = "system_channel_flags";
const BOOST_BAR: &str = "premium_progress_bar_enabled";
const MENTIONS_ONLY: &str = "default_message_notifications";
const ALL_MESSAGES: &str = "All Messages";
const ONLY_MENTIONS: &str = "Only @mentions";
const ANNOUNCEMENTS: &str = "channel-announcement-row";
const ANNOUNCEMENT_KIND: u64 = 5;
const ARCHIVE: &str = "channel-default-auto-archive";
const ARCHIVE_AFTER: &str = "default_auto_archive_duration";
const USUAL_ARCHIVE: u64 = 4320;
const ARCHIVE_MINUTES: [u64; 4] = [60, 1440, 4320, 10080];

const SYSTEM_NOTICES: [(&str, u64); 4] = [
    (
        "Send a random welcome message when someone joins this server.",
        0,
    ),
    ("Send a message when someone boosts this server.", 1),
    ("Send helpful tips for server setup.", 2),
    (
        "Prompt members to reply to welcome messages with a sticker.",
        3,
    ),
];

const FLAGS: [(&str, &str); 4] = [
    ("Show Boost progress bar", BOOST_BAR),
    ("nsfw-server", "nsfw"),
    ("Display separately", "hoist"),
    ("role-mentionable", "mentionable"),
];

const LEVELS: [(&str, &str); 2] = [
    ("level", "verification_level"),
    ("filter", "explicit_content_filter"),
];

const PERMITS: [(&str, u64); 49] = [
    ("View Channels", 10),
    ("Manage Channels", 4),
    ("Manage Roles", 28),
    ("Create Expressions", 43),
    ("Manage Expressions", 30),
    ("View Audit Log", 7),
    ("View Server Insights", 19),
    ("Manage Webhooks", 29),
    ("Manage Server", 5),
    ("Create Invite", 0),
    ("Change Nickname", 26),
    ("Manage Nicknames", 27),
    ("Kick, Approve, and Reject Members", 1),
    ("Ban Members", 2),
    ("Timeout Members", 40),
    ("Send Messages and Create Posts", 11),
    ("Send Messages in Threads and Posts", 38),
    ("Create Public Threads", 35),
    ("Create Private Threads", 36),
    ("Embed Links", 14),
    ("Attach Files", 15),
    ("Add Reactions", 6),
    ("Use External Emoji", 18),
    ("Use External Stickers", 37),
    ("Mention @everyone, @here, and All Roles", 17),
    ("Manage Messages", 13),
    ("Pin Messages", 51),
    ("Bypass Slowmode", 52),
    ("Manage Threads and Posts", 34),
    ("Read Message History", 16),
    ("Send Text-to-Speech Messages", 12),
    ("Send Voice Messages", 46),
    ("Create Polls", 49),
    ("Connect", 20),
    ("Speak", 21),
    ("Video", 9),
    ("Use Soundboard", 42),
    ("Use External Sounds", 45),
    ("Use Voice Activity", 25),
    ("Priority Speaker", 8),
    ("Mute Members", 22),
    ("Deafen Members", 23),
    ("Move Members", 24),
    ("Set Voice Channel Status", 48),
    ("Use Application Commands", 31),
    ("Use Activities", 39),
    ("Use External Apps", 50),
    ("Request to Speak", 32),
    ("Administrator", 3),
];
const EVENT_PERMITS: [(&str, u64); 2] = [("Create Events", 44), ("Manage Events", 33)];

const PAGES: [(&str, &str); 16] = [
    ("Overview", OVERVIEW),
    ("Channels", CHANNELS),
    ("Roles", ROLES),
    ("Members", MEMBERS),
    ("Moderation", MODERATION),
    ("Integrations", "server.integrations"),
    ("Server Tag", "server.tag"),
    ("Server Template", "server.template"),
    ("Emoji", "server.emoji"),
    ("Stickers", "server.stickers"),
    ("Invites", "server.invites"),
    ("AutoMod", "server.automod"),
    ("Audit Log", "server.audit"),
    ("Bans", "server.bans"),
    ("Security", "server.security"),
    ("Community Settings", "server.community"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Open(&'static str),
    Channel(String),
    Role(String),
    NewRole,
    DeleteRole,
    Set(&'static str, Value),
    Save,
    MarkRead,
    CopyId,
    CopyIcon,
    Back,
}

fn permits() -> impl Iterator<Item = (&'static str, u64)> {
    PERMITS.into_iter().chain(EVENT_PERMITS)
}

fn bits(values: &Value) -> u64 {
    values["permissions"]
        .as_str()
        .and_then(|bits| bits.parse().ok())
        .unwrap_or_default()
}

fn after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.strip_prefix(prefix).filter(|rest| !rest.is_empty())
}

fn flipped(name: &str, on: bool, values: &Value) -> Option<Deed> {
    if let Some((_, field)) = FLAGS.iter().find(|(known, _)| *known == name) {
        return Some(Deed::Set(field, json!(on)));
    }

    if let Some((_, bit)) = SYSTEM_NOTICES.iter().find(|(known, _)| *known == name) {
        let flags = values[NOTICES].as_u64().unwrap_or_default();
        let changed = if on {
            flags & !(1 << bit)
        } else {
            flags | 1 << bit
        };

        return Some(Deed::Set(NOTICES, json!(changed)));
    }

    if name == ANNOUNCEMENTS {
        let kind = if on { ANNOUNCEMENT_KIND } else { 0 };

        return Some(Deed::Set("type", json!(kind)));
    }

    let (_, bit) = permits().find(|(known, _)| *known == name)?;
    let held = bits(values);
    let changed = if on {
        held | 1 << bit
    } else {
        held & !(1 << bit)
    };

    Some(Deed::Set("permissions", json!(changed.to_string())))
}

fn picked(pressed: &Pressed<'_>) -> Option<Deed> {
    if pressed.node["props"]["accessibilityDisabled"] == true {
        return None;
    }

    if let Some((group, name)) = controls::option(pressed.node) {
        let place: usize = name.rsplit_once('-')?.1.parse().ok()?;

        if group == ARCHIVE {
            return Some(Deed::Set(ARCHIVE_AFTER, json!(ARCHIVE_MINUTES.get(place)?)));
        }

        let (_, field) = LEVELS.iter().find(|(known, _)| *known == group)?;

        return Some(Deed::Set(field, json!(place)));
    }

    let mentions = match id_of(pressed.node) {
        ALL_MESSAGES => 0,
        ONLY_MENTIONS => 1,
        _ => return None,
    };

    Some(Deed::Set(MENTIONS_ONLY, json!(mentions)))
}

pub fn deed(route: &str, pressed: &Pressed<'_>, values: &Value) -> Option<Deed> {
    let id = id_of(pressed.node);

    if id == "guild.menu" {
        return Some(Deed::Open(SERVER));
    }

    if !route.starts_with(SERVER) || route == "servers" {
        return None;
    }

    if let Some(switch) = std::iter::once(pressed.node)
        .chain(pressed.above.iter().copied())
        .find(|node| controls::switch(node).is_some())
    {
        let on = switch["props"]["accessibilityChecked"] != true;

        return flipped(controls::switch(switch)?, on, values);
    }

    if let Some(deed) = picked(pressed) {
        return Some(deed);
    }

    let key = pressed.node["props"]["key"].as_str().unwrap_or_default();

    match route {
        CHANNELS => after(key, "server-channel:").map(|id| Deed::Channel(id.to_owned())),
        ROLES if id == EVERYONE => Some(Deed::Role(String::new())),
        ROLES => after(id, "role-").map(|id| Deed::Role(id.to_owned())),
        _ => None,
    }
    .or_else(|| match id {
        "Back" | "Close" => Some(Deed::Back),
        "Save" if listens(pressed.node, "press") => Some(Deed::Save),
        "Create Role" => Some(Deed::NewRole),
        "role-delete" => Some(Deed::DeleteRole),
        "role-tab-permissions" => Some(Deed::Open(PERMISSIONS)),
        "role-tab-links" => Some(Deed::Open("server.role.links")),
        "role-tab-members" => Some(Deed::Open(ROLE_MEMBERS)),
        "role-style" => Some(Deed::Open("server.role.style")),
        "role-color" => Some(Deed::Open(ROLE_COLOR)),
        "tab-settings" => Some(Deed::Open("server.settings")),
        "Linked Roles" if route == SERVER => Some(Deed::Open("linked.roles")),
        "Create Event" if route == SERVER => Some(Deed::Open(pages::EVENT)),
        "Edit Per-server Profile" if route == SERVER => {
            Some(Deed::Open(pages::SERVER_PROFILE_PAGE))
        }
        "Channel Permissions" if route == CHANNEL => Some(Deed::Open(CHANNEL_PERMISSIONS)),
        "Category" if route == CHANNEL => Some(Deed::Open(CHANNEL_CATEGORY)),
        "Mark As Read" => Some(Deed::MarkRead),
        "Copy Server ID" => Some(Deed::CopyId),
        "Copy Server Icon Image Link" => Some(Deed::CopyIcon),
        _ => PAGES
            .iter()
            .find(|(row, _)| *row == id && route == "server.settings")
            .map(|(_, page)| Deed::Open(page)),
    })
}

pub fn drawn(values: &Value) -> Controls {
    let mut controls = Controls::default();
    let number = |name: &str| values[name].as_u64();

    for (name, field) in FLAGS {
        if let Some(on) = values[field].as_bool() {
            controls.set(name, on);
        }
    }

    if let Some(flags) = number(NOTICES) {
        for (name, bit) in SYSTEM_NOTICES {
            controls.set(name, flags & 1 << bit == 0);
        }
    }

    if let Some(mentions) = number(MENTIONS_ONLY) {
        let name = if mentions == 0 {
            ALL_MESSAGES
        } else {
            ONLY_MENTIONS
        };
        controls.choose(ALL_MESSAGES, name);
    }

    for (group, field) in LEVELS {
        if let Some(level) = number(field) {
            controls.choose(group, &format!("{group}-{level}"));
        }
    }

    if values["permissions"].is_string() {
        let held = bits(values);

        for (name, bit) in permits() {
            controls.set(name, held & 1 << bit != 0);
        }
    }

    if let Some(kind) = number("type") {
        controls.set(ANNOUNCEMENTS, kind == ANNOUNCEMENT_KIND);
        let after = number(ARCHIVE_AFTER).unwrap_or(USUAL_ARCHIVE);
        let place = ARCHIVE_MINUTES
            .iter()
            .position(|minutes| *minutes == after)
            .unwrap_or_default();
        controls.choose(ARCHIVE, &format!("{ARCHIVE}-{place}"));
    }

    controls
}

pub fn field(route: &str, label: &str) -> Option<&'static str> {
    match (route, label) {
        (OVERVIEW, "Server Name") | (CHANNEL, "Channel Name") | (ROLE, _) => Some("name"),
        (OVERVIEW, _) => Some("description"),
        (CHANNEL, _) => Some("topic"),
        _ => None,
    }
}

pub fn merged(base: &Value, changes: &Map<String, Value>) -> Value {
    let mut values = base.clone();

    for (name, value) in changes {
        values[name] = value.clone();
    }

    values
}

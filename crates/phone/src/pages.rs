use astral_mirror::{
    Choice, ChoiceOption, EVENT_ABOUT, EVENT_CREATE, EVENT_NAME, EVENT_NEXT, EVENT_PLACE,
    EVENT_START, FOLLOW, LISTED, MAIN_PROFILE, NAME_FIELD, SERVER_PROFILE, STATUS_FIELD,
    UNCATEGORIZED,
};

use serde_json::Value;

use crate::choices::{CHOICE, Question, SHORT_CHOICE, question};
use crate::routes::{Pressed, id_of};
use crate::server_settings::{CHANNEL_CATEGORY, ROLE_COLOR};
use crate::simulator::label_of;

pub const BROWSE: &str = "server.browse";
pub const STATUS: &str = "status";
pub const PROFILE: &str = "profile.edit";
pub const FILTERS: &str = "search.filters";
pub const EVENT: &str = "server.event";
pub const SERVER_PROFILE_PAGE: &str = "profile.edit.server";
pub const CHOOSE_PROFILE: &str = "profile.choose";
pub const CLEAR: &str = "status.clear";
pub const MENU: &str = "profile.menu";
pub const AUDIT_ACTIONS: &str = "server.audit.actions";
pub const AUDIT_CHIP: &str = "audit-filters";
const RULE_ID: &str = "1580000000000003005";
const MENTION_RULE: &str = "automod-5-";
pub const HAS: &str = "search.has";
const CATEGORY: &str = "category-";
const MOVE_TO: &str = "move-to-";
const CLEAR_DONE: &str = "custom-status-duration-ok";
pub const CLEAR_ROW: &str = "custom-status-clear-at-row";
const FROM_ROW: &str = "menu-row-0";
const HAS_ROW: &str = "menu-row-2";

const DATE_ROWS: [(&str, &str); 4] = [
    ("menu-row-4", "during:"),
    ("menu-row-5", "before:"),
    ("menu-row-6", "after:"),
    ("menu-row-7", "authorType:"),
];

const KINDS: [&str; 9] = [
    "image", "video", "link", "file", "embed", "sound", "poll", "sticker", "forward",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errand {
    Reorder(Box<Choice>),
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
    Ask(&'static Question),
    Answer(String),
    ClearAfter(usize),
    ChooseProfile(bool),
    MoveTo(Option<String>),
    AuditAction(String),
    Event(String),
    Listed(String),
    AddWebhook,
    AddExpression(&'static str),
    ProfileMenu(MenuRow),
    CopyText(&'static str),
    Link(&'static str),
    Confirm(Confirm),
    Tooltip(String),
    ParentChannel,
    DropFilter(String),
    RemoveReaction,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    LeaveServer,
    DeleteChannel,
    DeleteRule,
    DisableCommunity,
    ClearBrowserData,
}

const VERIFICATION_URL: &str = "https://astral-api.dylib.dev/linked-roles";
const EVERYWHERE: [(&str, &str); 2] = [("Favorites", "favorites"), ("Add a Server", "servers.add")];

const CONFIRMS: [(&str, &str, Confirm); 5] = [
    ("server", "Leave Server", Confirm::LeaveServer),
    ("server.channel", "Delete Channel", Confirm::DeleteChannel),
    ("server.automod.rule", "Delete Rule", Confirm::DeleteRule),
    (
        "server.community",
        "Disable Community",
        Confirm::DisableCommunity,
    ),
    (
        "settings.browser",
        "Clear Browser Data",
        Confirm::ClearBrowserData,
    ),
];

const OPENS: [(&str, &str, &str); 1] = [("dm", "Options", "dm.details")];

const PAGES: [(&str, &str, &str); 51] = [
    ("you", "Badge Directory", "badges.directory"),
    ("profile", "Badge Directory", "badges.directory"),
    ("profile.edit", "Badges", "badges.customize"),
    (
        "server.integrations",
        "integrations-webhooks",
        "server.integrations.webhooks",
    ),
    (
        "server.integrations",
        "integrations-followed",
        "server.integrations.followed",
    ),
    ("server.automod", "automod-1-", "server.automod.keywords"),
    ("server.automod", "automod-3-", "server.automod.spam"),
    ("server.automod", "automod-4-", "server.automod.preset"),
    ("server.automod", "automod-6-", "server.automod.profile"),
    (
        "server.automod.rule",
        "automod-action-1",
        "server.automod.action.block",
    ),
    (
        "server.automod.rule",
        "automod-action-2",
        "server.automod.action.alert",
    ),
    (
        "server.automod.rule",
        "automod-action-3",
        "server.automod.action.timeout",
    ),
    (
        "server.automod.rule",
        "automod-exempt-roles",
        "server.automod.exempt.roles",
    ),
    (
        "server.automod.rule",
        "automod-exempt-channels",
        "server.automod.exempt.channels",
    ),
    (
        "server.audit.filters",
        "Filter by User",
        "server.audit.user",
    ),
    (
        "server.channels.reorder",
        "Categories",
        "server.channels.reorder.categories",
    ),
    (
        "server.channels.reorder",
        "Text Channels",
        "server.channels.reorder.text",
    ),
    (
        "server.channels.reorder",
        "Voice Channels",
        "server.channels.reorder.voice",
    ),
    ("thread.settings", "Pinned Messages", "server.channel.pins"),
    (
        "server.channel.permissions",
        "add-members",
        "server.channel.permissions.add",
    ),
    (
        "server.channel.permissions",
        "channel-permissions-tabs:segment:1",
        "server.channel.permissions.advanced",
    ),
    (
        "server.channel.permissions.advanced",
        "add-role",
        "server.channel.permissions.add",
    ),
    (
        "server.channel.permissions.advanced",
        "add-member",
        "server.channel.permissions.add",
    ),
    ("forum.new", "forum-composer-tags", "forum.tags"),
    (
        "server.automod.rule",
        "automod-keywords",
        "server.automod.keywords",
    ),
    ("reactions", "Emoji Options", "emoji.details"),
    ("server.members", "Actions", "server.members.actions"),
    ("server.role.color", "Custom", "server.role.color.custom"),
    (
        "server.notifications",
        "notify-add-override",
        "server.notifications.add",
    ),
    (
        "server.notifications",
        "notify-override",
        "server.notifications.override",
    ),
    ("invite", "Edit invite link.", "invite.link"),
    ("server", "Report Server", "server.report"),
    ("favorites.add", "Create Category", "favorites.category"),
    ("servers.add", "guild-upsell-create", "servers.create"),
    ("friends.add", "invite-qr", "friends.qr"),
    ("status", "Select Custom Status Emoji", "emoji"),
    (
        "badges.directory",
        "badge-directory-customize",
        "badges.customize",
    ),
    (
        "server.notifications.add",
        "notify-override-choice",
        "server.notifications.override",
    ),
    ("server.report", "Next", "server.report.where"),
    ("servers.add", "guild-upsell-invite", "servers.join"),
    ("servers.create", "create-guild-join", "servers.join"),
    (
        "servers.create.purpose",
        "For a club or community",
        "servers.create.name",
    ),
    (
        "servers.create.purpose",
        "For me and my friends",
        "servers.create.name",
    ),
    ("settings.social", "Blocked accounts", "settings.blocked"),
    ("settings.social", "Ignored accounts", "settings.ignored"),
    (
        "server.automod.rule",
        "automod-allow",
        "server.automod.allow",
    ),
    (
        "server.automod.rule",
        "automod-regex",
        "server.automod.regex",
    ),
    ("invite.link", "invite-settings-roles", "invite.roles"),
    ("settings.chat", "Double tap to react emoji", "emoji"),
    ("server.channels", "hangout", "server.channel"),
    ("settings.account", "Display Name", "profile.edit"),
];

const BADGE_DETAILS: [(&str, &str); 8] = [
    ("Early Verified Bot Developer", "badges.detail.early"),
    ("Account Age", "badges.detail.age"),
    ("HypeSquad Bravery", "badges.detail.hypesquad"),
    ("Server Boosting", "badges.detail.boosting"),
    ("Orbs Apprentice", "badges.detail.orbs"),
    ("Gifting", "badges.detail.gifting"),
    ("Streaming", "badges.detail.streaming"),
    ("Game Time", "badges.detail.games"),
];

const BLOCKED: &str = "settings.blocked";
const SHOW_BLOCKED: &str = "settings.blocked.show";

const SERVER_TEMPLATES: [&str; 7] = [
    "Create My Own",
    "Gaming",
    "School Club",
    "Study Group",
    "Friends",
    "Artists & Creators",
    "Local Community",
];

const BACKS: [(&str, &str); 5] = [
    ("invite.roles", "Done"),
    ("server.automod.exempt.roles", "Done"),
    ("server.automod.exempt.channels", "Done"),
    ("server.role.color.custom", "custom-color-select"),
    (
        "server.channel.permissions.advanced",
        "channel-permissions-tabs:segment:0",
    ),
];

const OUTSIDE: [(&str, &str, &str); 1] = [(
    "server.report",
    "report-link",
    "https://discord.com/guidelines",
)];

const AUTOMOD_RULES: [&str; 5] = [
    "server.automod.rule",
    "server.automod.spam",
    "server.automod.preset",
    "server.automod.profile",
    "server.automod.keywords",
];

const TEMPLATE_CARDS: [&str; 3] = ["Just to hangout, ", "For gaming, ", "For hobbies, "];
const COMMUNITY_SERVER: (&str, &str) = ("Community Server", "People with an invite link can join.");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRow {
    Link,
    Info,
    Ignore,
    Block,
}

const LINKS: [(&str, &str, &str); 18] = [
    ("servers", "Add a Server", "servers.add"),
    ("home", "Add a Server", "servers.add"),
    ("dms", "Add a Server", "servers.add"),
    ("favorites", "Add a Server", "servers.add"),
    ("servers", "Favorites", "favorites"),
    ("servers.add", "Favorites", "favorites"),
    ("events", "Create Event", EVENT),
    ("profile", "Edit Per-server Profile", SERVER_PROFILE_PAGE),
    ("profile", "Open User Action menu", MENU),
    ("server.channels", "Reorder", "server.channels.reorder"),
    ("server.audit", "Filter", "server.audit.filters"),
    ("server.audit.filters", "Filter by Action", AUDIT_ACTIONS),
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

fn is_badge(pressed: &Pressed<'_>) -> bool {
    pressed.node["props"]["role"] == "image"
        && pressed.node["children"]
            .as_array()
            .and_then(|children| children.first())
            .and_then(|picture| picture["props"]["uri"].as_str())
            .is_some_and(|uri| uri.contains("badge"))
}

fn is_parent_row(pressed: &Pressed<'_>) -> bool {
    pressed
        .above
        .iter()
        .any(|node| id_of(node) == "channel-details-information")
}

fn names_control(control: &str, pressed: &Pressed<'_>) -> bool {
    let id = id_of(pressed.node);

    if control.ends_with('-') {
        return id.starts_with(control) && id.len() > control.len();
    }

    id == control || label(pressed) == control || label_of(pressed.node) == control
}

fn shared_route(route: &str) -> &str {
    if AUTOMOD_RULES.contains(&route) {
        return AUTOMOD_RULES[0];
    }

    route
}

fn back_or_link(route: &str, pressed: &Pressed<'_>) -> Option<Errand> {
    if BACKS
        .iter()
        .any(|(place, control)| *place == route && names_control(control, pressed))
    {
        return Some(Errand::Back);
    }

    OUTSIDE
        .iter()
        .find(|(place, control, _)| *place == route && names_control(control, pressed))
        .map(|(_, _, url)| Errand::Link(url))
}

fn page_for(route: &str, pressed: &Pressed<'_>) -> Option<&'static str> {
    PAGES
        .iter()
        .find(|(place, control, _)| *place == route && names_control(control, pressed))
        .map(|(_, _, page)| *page)
}

const REORDER_PAGES: &str = "server.channels.reorder.";
const MOVE_UP: &str = "Move up";
const MOVE_DOWN: &str = "Move down";

fn move_option(name: &str) -> ChoiceOption {
    ChoiceOption {
        id: name.to_owned(),
        name: name.to_owned(),
        icon: String::new(),
        detail: String::new(),
    }
}

fn reorder_row(pressed: &Pressed<'_>) -> Option<Errand> {
    let name = label_of(pressed.node);
    let rows: Vec<&Value> = pressed
        .above
        .first()?
        .get("children")?
        .as_array()?
        .iter()
        .filter(|row| !label_of(row).is_empty())
        .collect();
    let place = rows
        .iter()
        .position(|row| std::ptr::eq(*row, pressed.node))?;
    let moves = [
        (place > 0).then_some(MOVE_UP),
        (place + 1 < rows.len()).then_some(MOVE_DOWN),
    ];

    Some(Errand::Reorder(Box::new(Choice {
        title: name.to_owned(),
        detail: String::new(),
        options: moves.into_iter().flatten().map(move_option).collect(),
        chosen: String::new(),
        ..Choice::default()
    })))
}

fn answered_elsewhere(route: &str, pressed: &Pressed<'_>) -> Option<Errand> {
    let name = label(pressed);

    if route.starts_with(REORDER_PAGES)
        && let Some(errand) = reorder_row(pressed)
    {
        return Some(errand);
    }

    if is_badge(pressed) {
        return Some(Errand::Tooltip(
            name.trim_start_matches("Badge, ").to_owned(),
        ));
    }

    if let Some((_, _, confirm)) = CONFIRMS
        .iter()
        .find(|(place, button, _)| *place == route && *button == name)
    {
        return Some(Errand::Confirm(*confirm));
    }

    if let Some((_, _, page)) = OPENS
        .iter()
        .find(|(place, button, _)| *place == route && *button == name)
    {
        return Some(Errand::Visit(page));
    }

    if let Some((_, page)) = EVERYWHERE.iter().find(|(button, _)| *button == name) {
        return Some(Errand::Visit(page));
    }

    if let Some(page) = page_for(route, pressed) {
        return Some(Errand::Visit(page));
    }

    if let Some(errand) = back_or_link(route, pressed) {
        return Some(errand);
    }

    match route {
        "linked.roles" if name != "Close" && !name.is_empty() => {
            Some(Errand::Link(VERIFICATION_URL))
        }
        "forum" if name.ends_with(", Member List") => Some(Errand::Visit("members")),
        "thread.details" if is_parent_row(pressed) => Some(Errand::ParentChannel),
        "search" => name
            .strip_suffix(", remove")
            .map(|filter| Errand::DropFilter(filter.to_owned())),
        "server" if label_of(pressed.node) == COMMUNITY_SERVER.0 => {
            Some(Errand::Tooltip(COMMUNITY_SERVER.1.to_owned()))
        }
        "server.role.style" if name.ends_with(", Solid") => Some(Errand::Back),
        "badges.directory" => BADGE_DETAILS
            .iter()
            .find(|(badge, _)| *badge == label_of(pressed.node))
            .map(|(_, detail)| Errand::Visit(detail)),
        BLOCKED if !label_of(pressed.node).starts_with("Unblock") => {
            Some(Errand::Visit(SHOW_BLOCKED))
        }
        SHOW_BLOCKED if id_of(pressed.node) == "speed-bump-show" => Some(Errand::Visit("profile")),
        "servers.create" if SERVER_TEMPLATES.contains(&label_of(pressed.node)) => {
            Some(Errand::Visit("servers.create.purpose"))
        }
        "servers.add" if TEMPLATE_CARDS.iter().any(|card| name.starts_with(card)) => {
            Some(Errand::Visit("servers.create"))
        }
        _ => None,
    }
}

pub fn errand(route: &str, pressed: &Pressed<'_>) -> Option<Errand> {
    let route = shared_route(route);
    let id = id_of(pressed.node);

    if let Some(answered) = answered_elsewhere(route, pressed) {
        return Some(answered);
    }

    if let Some(question) = question(route, id) {
        return Some(Errand::Ask(question));
    }

    match (route, label(pressed)) {
        (CHOICE | SHORT_CHOICE, _) => (!id.is_empty()).then(|| Errand::Answer(id.to_owned())),
        (STATUS, _) if id == CLEAR_ROW => Some(Errand::Visit(CLEAR)),
        ("linked.roles", "Close") | (EVENT, "Close") => Some(Errand::Back),
        (CLEAR, _) if id == CLEAR_DONE => Some(Errand::Back),
        (CLEAR, _) => id
            .strip_prefix("clear-after-")
            .and_then(|place| place.parse().ok())
            .map(Errand::ClearAfter),
        (PROFILE | SERVER_PROFILE_PAGE, _) if id == "profile-selector" => {
            Some(Errand::Visit(CHOOSE_PROFILE))
        }
        (CHOOSE_PROFILE, _) => matches!(id, MAIN_PROFILE | SERVER_PROFILE)
            .then(|| Errand::ChooseProfile(id == SERVER_PROFILE)),
        (CHANNEL_CATEGORY, _) if id == UNCATEGORIZED => Some(Errand::MoveTo(None)),
        (CHANNEL_CATEGORY, _) => id
            .strip_prefix(MOVE_TO)
            .map(|category| Errand::MoveTo(Some(category.to_owned()))),
        ("server.automod", _) if id.starts_with(MENTION_RULE) => {
            Some(Errand::Visit("server.automod.rule"))
        }
        ("server.audit", _) if id == AUDIT_CHIP => Some(Errand::Visit("server.audit.filters")),
        (AUDIT_ACTIONS, name) if id.starts_with("audit-filter-") => {
            Some(Errand::AuditAction(name.trim_end_matches(", ").to_owned()))
        }
        ("server.automod.rule", "Copy AutoMod Rule ID") => Some(Errand::CopyText(RULE_ID)),
        ("server.audit.user", name) if id.starts_with("audit-filter-") => {
            Some(Errand::AuditAction(name.trim_end_matches(", ").to_owned()))
        }
        ("server.automod.action.block", _) if id == "automod-block-message-disable" => {
            Some(Errand::Back)
        }
        ("reactions", "Remove") => Some(Errand::RemoveReaction),
        (EVENT, _)
            if matches!(id, "Voice Channel" | "Somewhere Else")
                || matches!(id, EVENT_NEXT | EVENT_CREATE)
                || id.starts_with(EVENT_START) =>
        {
            let step = if id == EVENT_CREATE { EVENT_NEXT } else { id };
            Some(Errand::Event(step.to_owned()))
        }
        ("server.integrations.webhooks", _) if id == "webhook-create" => Some(Errand::AddWebhook),
        ("server.emoji", _) if id == "Upload Emoji" => Some(Errand::AddExpression("emojis")),
        ("server.stickers", _) if id == "Create Sticker" => Some(Errand::AddExpression("stickers")),
        (_, _) if id.starts_with(LISTED) => Some(Errand::Listed(id[LISTED.len()..].to_owned())),
        (MENU, name) => Some(Errand::ProfileMenu(match name {
            "Copy Link" => MenuRow::Link,
            "Copy User Info" => MenuRow::Info,
            "Ignore" => MenuRow::Ignore,
            "Block" => MenuRow::Block,
            _ => return None,
        })),
        (BROWSE, _) => followed(id),
        (STATUS, "Save") => Some(Errand::SaveStatus),
        (STATUS, "Clear") => Some(Errand::ClearStatusText),
        (STATUS, _) if id == "custom-status-delete-row" => Some(Errand::DeleteStatus),
        (PROFILE, "Preview profile") => Some(Errand::Person(astral_mirror::ME.to_owned())),
        (PROFILE, "Save") => Some(Errand::SaveProfile),
        (FILTERS, _) if id == FROM_ROW => Some(Errand::FilterBy("from:")),
        (FILTERS, _) if id == HAS_ROW => Some(Errand::OpenHas),
        (FILTERS, _) => DATE_ROWS
            .iter()
            .find(|(row, _)| *row == id)
            .map(|(_, filter)| Errand::FilterBy(filter)),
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
    EventName,
    EventPlace,
    EventAbout,
}

pub fn field(route: &str, label: &str) -> Option<Field> {
    match (route, label) {
        (BROWSE, _) => Some(Field::Browse),
        (STATUS, STATUS_FIELD) => Some(Field::Status),
        (PROFILE, NAME_FIELD) => Some(Field::Name),
        (EVENT, EVENT_NAME) => Some(Field::EventName),
        (EVENT, EVENT_PLACE) => Some(Field::EventPlace),
        (EVENT, EVENT_ABOUT) => Some(Field::EventAbout),
        _ => None,
    }
}

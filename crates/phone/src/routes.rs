use astral_mirror::{CHANNEL_ACTION, Pickings, SHELF_TAB};
use serde::Serialize;
use serde_json::Value;

use crate::controls;
use crate::picking::is_gif;
use crate::theme_choice::choice_of;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    Push,
    Sheet,
    Step,
    Grow,
}

/// What someone pressed in a poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollTap {
    Answer(u64),
    Results,
    Vote,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub route: &'static str,
    pub capture: &'static str,
    pub cut: usize,
    pub motion: Option<Motion>,
}

const fn screen(
    route: &'static str,
    capture: &'static str,
    cut: usize,
    motion: Option<Motion>,
) -> Screen {
    Screen {
        route,
        capture,
        cut,
        motion,
    }
}

const PUSH: Option<Motion> = Some(Motion::Push);
const SHEET: Option<Motion> = Some(Motion::Sheet);
const STEP: Option<Motion> = Some(Motion::Step);
const GROW: Option<Motion> = Some(Motion::Grow);
pub const VIEWER: &str = "viewer";
const ANDROID_PAGES: [&str; 4] = ["messages.", "notifications", "server.", "settings"];

pub const SCREENS: [Screen; 167] = [
    screen("home", "flow", 14, None),
    screen("dms", "social", 193, None),
    screen("dm", "social", 202, PUSH),
    screen("dm.details", "social", 204, SHEET),
    screen("messages.new", "more", 7, SHEET),
    screen("messages.group", "more", 8, PUSH),
    screen("friends", "social", 214, SHEET),
    screen("friends.add", "social", 195, SHEET),
    screen("servers", "tour", 33, None),
    screen("chat", "flow", 10, PUSH),
    screen(VIEWER, "flow", 10, GROW),
    screen("search", "social", 11, SHEET),
    screen("search.results", "social", 39, SHEET),
    screen("search.preview", "social", 44, PUSH),
    screen("forum", "social", 161, PUSH),
    screen("forum.sort", "social", 166, SHEET),
    screen("forum.tags", "more", 64, SHEET),
    screen("forum.guidelines", "social", 163, SHEET),
    screen("forum.new", "social", 164, SHEET),
    screen("post", "social", 172, PUSH),
    screen("thread.details", "social", 176, SHEET),
    screen("thread.settings", "social", 177, PUSH),
    screen("notifications", "flow", 25, PUSH),
    screen("notifications.more", "social", 188, SHEET),
    screen("settings", "pages", 17, SHEET),
    screen("you", "flow", 32, SHEET),
    screen("members", "more", 150, SHEET),
    screen("reactions", "more", 193, SHEET),
    screen("forward", "more", 57, SHEET),
    screen("thread.new", "more", 131, PUSH),
    screen("profile", "session", 36, SHEET),
    screen("menu", "flow", 12, SHEET),
    screen("emoji", "emoji", 24, SHEET),
    screen("emoji.gifs", "picks", 33, SHEET),
    screen("emoji.gifs.found", "picks", 37, SHEET),
    screen("emoji.stickers", "picks", 40, SHEET),
    screen("emoji.details", "picks", 52, SHEET),
    screen("channel.menu", "menus", 37, SHEET),
    screen("channel.menu.category", "menus", 35, SHEET),
    screen("channel.menu.direct", "menus", 11, SHEET),
    screen("channel.menu.server", "menus", 18, SHEET),
    screen("channel.menu.server.away", "menus", 14, SHEET),
    screen("channel.notifications", "menus", 20, SHEET),
    screen("channel.mute", "menus", 21, SHEET),
    screen("account", "picks", 88, SHEET),
    screen("bookmarks", "picks", 72, SHEET),
    screen("events", "picks", 57, SHEET),
    screen("friends.username", "picks", 100, PUSH),
    screen("invite", "picks", 65, SHEET),
    screen("reminders", "picks", 74, SHEET),
    screen("scheduled", "picks", 78, SHEET),
    screen("voice", "voice", 19, PUSH),
    screen("settings.social", "pages", 21, PUSH),
    screen("settings.social.games", "pages", 24, PUSH),
    screen("settings.privacy", "pages", 27, PUSH),
    screen("settings.family", "pages", 34, PUSH),
    screen("settings.voice", "pages", 36, PUSH),
    screen("settings.appearance", "pages", 38, PUSH),
    screen("settings.appearance.theme", "pages", 39, PUSH),
    screen("settings.accessibility", "pages", 44, PUSH),
    screen("settings.language", "pages", 46, PUSH),
    screen("settings.chat", "pages", 48, PUSH),
    screen("settings.notifications", "pages", 50, PUSH),
    screen("settings.advanced", "pages", 52, PUSH),
    screen("server", "more", 17, SHEET),
    screen("server.settings", "more", 18, SHEET),
    screen("server.overview", "more", 19, PUSH),
    screen("server.channels", "more", 23, PUSH),
    screen("server.channel", "more", 24, SHEET),
    screen("server.roles", "more", 29, PUSH),
    screen("server.role", "more", 30, PUSH),
    screen("server.permissions", "more", 31, PUSH),
    screen("server.members", "more", 38, PUSH),
    screen("server.moderation", "more", 41, PUSH),
    screen("server.notifications", "rooms", 13, SHEET),
    screen("server.browse", "rooms", 18, SHEET),
    screen("server.integrations", "rooms", 24, PUSH),
    screen("server.tag", "rooms", 28, PUSH),
    screen("server.template", "rooms", 32, PUSH),
    screen("server.emoji", "rooms", 36, PUSH),
    screen("server.stickers", "rooms", 40, PUSH),
    screen("server.invites", "rooms", 52, PUSH),
    screen("server.automod", "rooms", 60, PUSH),
    screen("server.audit", "rooms", 76, PUSH),
    screen("server.bans", "rooms", 80, PUSH),
    screen("server.security", "rooms", 83, PUSH),
    screen("server.community", "rooms", 86, PUSH),
    screen("server.role.color", "rooms", 92, SHEET),
    screen("server.role.style", "rooms", 94, SHEET),
    screen("server.role.links", "rooms", 98, PUSH),
    screen("server.role.members", "rooms", 100, PUSH),
    screen("favorites", "rooms", 113, None),
    screen("search.filters", "rooms", 122, SHEET),
    screen("search.has", "rooms", 125, STEP),
    screen("status", "rooms", 134, SHEET),
    screen("profile.edit", "rooms", 143, SHEET),
    screen("settings.social.filters", "rooms", 150, PUSH),
    screen("settings.social.servers", "rooms", 153, SHEET),
    screen("settings.browser", "rooms", 156, PUSH),
    screen("settings.chat.swipe", "rooms", 159, PUSH),
    screen("settings.voice.mode", "rooms", 164, SHEET),
    screen("choice", "sheets", 29, SHEET),
    screen("choice.short", "sheets", 103, SHEET),
    screen("linked.roles", "sheets", 14, SHEET),
    screen("profile.edit.server", "sheets", 20, SHEET),
    screen("profile.choose", "sheets", 21, SHEET),
    screen("server.channels.reorder", "sheets", 37, SHEET),
    screen("server.channel.category", "sheets", 40, PUSH),
    screen("server.channel.permissions", "sheets", 43, PUSH),
    screen("server.automod.rule", "sheets", 50, PUSH),
    screen("server.audit.filters", "sheets", 71, SHEET),
    screen("server.audit.actions", "sheets", 72, PUSH),
    screen("status.clear", "sheets", 93, SHEET),
    screen("server.event", "sheets", 113, SHEET),
    screen("favorites.add", "sheets", 124, SHEET),
    screen("servers.add", "sheets", 208, None),
    screen("profile.menu", "sheets", 212, STEP),
    screen("badges.directory", "extras", 17, SHEET),
    screen("badges.customize", "extras", 26, SHEET),
    screen("server.integrations.webhooks", "extras", 42, PUSH),
    screen("server.integrations.followed", "extras", 44, PUSH),
    screen("server.automod.spam", "extras", 55, PUSH),
    screen("server.automod.action.block", "extras", 56, SHEET),
    screen("server.automod.action.alert", "extras", 58, SHEET),
    screen("server.automod.exempt.roles", "extras", 60, SHEET),
    screen("server.automod.exempt.channels", "extras", 62, SHEET),
    screen("server.automod.preset", "extras", 65, PUSH),
    screen("server.automod.profile", "extras", 67, PUSH),
    screen("server.automod.action.timeout", "extras", 70, SHEET),
    screen("server.automod.keywords", "extras", 73, PUSH),
    screen("server.audit.user", "extras", 101, PUSH),
    screen("server.channels.reorder.categories", "extras", 108, PUSH),
    screen("server.channels.reorder.text", "extras", 111, PUSH),
    screen("server.channels.reorder.voice", "extras", 114, PUSH),
    screen("server.channel.pins", "extras", 118, PUSH),
    screen("server.channel.permissions.add", "extras", 122, SHEET),
    screen("server.channel.permissions.advanced", "extras", 125, None),
    screen("server.members.actions", "extras", 134, STEP),
    screen("server.role.color.custom", "extras", 143, STEP),
    screen("server.notifications.add", "extras", 159, PUSH),
    screen("server.notifications.override", "extras", 162, PUSH),
    screen("invite.link", "extras", 169, SHEET),
    screen("server.report", "extras", 174, SHEET),
    screen("favorites.category", "extras", 179, STEP),
    screen("servers.create", "extras", 262, SHEET),
    screen("friends.qr", "extras", 285, SHEET),
    screen("server.report.where", "extras2", 13, PUSH),
    screen("servers.join", "extras2", 98, SHEET),
    screen("servers.create.purpose", "extras2", 102, PUSH),
    screen("servers.create.name", "extras2", 103, PUSH),
    screen("settings.blocked", "extras2", 120, PUSH),
    screen("settings.ignored", "extras2", 123, PUSH),
    screen("server.event.required", "extras2", 155, None),
    screen("server.automod.allow", "extras3", 15, SHEET),
    screen("server.automod.regex", "extras3", 17, SHEET),
    screen("invite.roles", "extras3", 32, SHEET),
    screen("settings.account", "extras4", 22, PUSH),
    screen("settings.clips", "extras4", 58, PUSH),
    screen("badges.detail.early", "extras6", 21, SHEET),
    screen("badges.detail.age", "extras6", 24, SHEET),
    screen("badges.detail.hypesquad", "extras6", 30, SHEET),
    screen("badges.detail.boosting", "extras6", 36, SHEET),
    screen("badges.detail.orbs", "extras6", 42, SHEET),
    screen("badges.detail.gifting", "extras6", 48, SHEET),
    screen("badges.detail.streaming", "extras6", 51, SHEET),
    screen("badges.detail.games", "extras6", 54, SHEET),
    screen("settings.blocked.show", "extras6", 66, SHEET),
];

const SEARCH: &str = "search-screen";
pub const DETAILS: &str = "channel.details";
const CONTROLS: [&str; 5] = ["button", "link", "radio", "switch", "tab"];

const KEYED: [&str; 8] = [
    CHANNEL_ACTION,
    "server-channel:",
    "forum-tag:",
    "group-pick:",
    "forum-post:",
    "thread-card:",
    "pin-notice:",
    "reply-to:",
];

const THREAD_ACTIONS: [&str; 5] = [
    "Open Post",
    "Lock Post",
    "Copy Link",
    "Unfollow Post",
    "Delete Post",
];

const PAGES: [(&str, &str); 34] = [
    ("favorites-add", "favorites.add"),
    ("Favorites", "favorites"),
    ("Edit custom status", "status"),
    ("custom-status-edit", "status"),
    ("Edit Profile", "profile.edit"),
    ("Sensitive content filters", "settings.social.filters"),
    ("All servers", "settings.social.servers"),
    ("Web Browser", "settings.browser"),
    ("Swipe right to left", "settings.chat.swipe"),
    ("Input Mode", "settings.voice.mode"),
    ("search.filters", "search.filters"),
    ("Browse Channels", "server.browse"),
    ("tab-notifications", "server.notifications"),
    ("Bookmarks", "bookmarks"),
    ("Reminders", "reminders"),
    ("Scheduled Messages", "scheduled"),
    ("inbox.saved", "bookmarks"),
    ("inbox.reminders", "reminders"),
    ("guild-events", "events"),
    ("add-friends-username", "friends.username"),
    ("Notification Settings", "settings.notifications"),
    ("settings.row.social", "settings.social"),
    ("settings.row.account", "settings.account"),
    ("Clips", "settings.clips"),
    ("settings.row.privacy", "settings.privacy"),
    ("settings.row.appearance", "settings.appearance"),
    ("settings.row.accessibility", "settings.accessibility"),
    ("settings.row.notifications", "settings.notifications"),
    ("settings.appearance.theme", "settings.appearance.theme"),
    ("Family Center", "settings.family"),
    ("Voice & Video", "settings.voice"),
    ("Language", "settings.language"),
    ("Chat", "settings.chat"),
    ("Advanced", "settings.advanced"),
];

const SOCIAL_PAGER: &str = "social-pager";

const TABS: [(&str, &str); 2] = [
    ("social-tabs:segment:0", "settings.social"),
    ("social-tabs:segment:1", "settings.social.games"),
];

/// The route of a page that turns by swiping as well as by its tab.
pub fn tab_beside(pager: &str, page: usize) -> Option<&'static str> {
    (pager == SOCIAL_PAGER)
        .then(|| TABS.get(page))
        .flatten()
        .map(|(_, route)| *route)
}

fn listed(list: &[(&str, &'static str)], id: &str) -> Option<&'static str> {
    list.iter()
        .find(|(control, _)| *control == id)
        .map(|(_, route)| *route)
}

pub const ANDROID_CAPTURE: &str = "android";

const ANDROID_CUTS: [(&str, usize); 12] = [
    ("settings", 13),
    ("settings.social", 16),
    ("settings.privacy", 19),
    ("settings.family", 25),
    ("settings.voice", 29),
    ("settings.accessibility", 31),
    ("settings.appearance", 33),
    ("settings.appearance.theme", 35),
    ("settings.language", 40),
    ("settings.chat", 42),
    ("settings.notifications", 45),
    ("settings.advanced", 47),
];

fn on_android(screen: Screen) -> Screen {
    let recorded = ANDROID_CUTS
        .iter()
        .find(|(route, _)| *route == screen.route)
        .map(|(_, cut)| *cut);
    let in_navigator = screen.motion == PUSH || recorded.is_some();

    let motion = if in_navigator
        && ANDROID_PAGES
            .iter()
            .any(|prefix| screen.route.starts_with(prefix))
    {
        STEP
    } else {
        screen.motion
    };

    match recorded {
        Some(cut) => Screen {
            capture: ANDROID_CAPTURE,
            cut,
            motion,
            ..screen
        },
        None => Screen { motion, ..screen },
    }
}

pub fn find(route: &str, android: bool) -> Option<Screen> {
    let screen = SCREENS
        .iter()
        .copied()
        .find(|screen| screen.route == route)?;

    Some(if android { on_android(screen) } else { screen })
}

pub const INVITE: &str = "https://discord.gg/astral";

const LINKS: [(&str, &str); 4] = [
    ("Terms of service", "https://discord.com/terms"),
    ("Privacy policy", "https://discord.com/privacy"),
    ("Acknowledgements", "https://discord.com/acknowledgements"),
    ("Support", "https://support.discord.com"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Tap,
    Hold,
}

/// What a button of a call does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallPress {
    Friend,
    Join,
    Leave,
    Mute,
    Deafen,
    Minimize,
    Chat,
    Expand,
    Accept,
    Decline,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Back,
    Open(&'static str),
    Swap(&'static str),
    Flip(Value),
    Tick(Value),
    Pick(Value),
    Channel(String),
    Category(String),
    Profile(String),
    Person(String),
    Peer,
    Greet,
    Notice(String),
    Call(CallPress),
    AcceptFriend(String),
    IgnoreFriend(String),
    Direct(String),
    Menu(String),
    Message(String),
    Tab(usize),
    Found(String),
    Jump,
    ClearSearch,
    Suggestion(String, String),
    Choose(String, String),
    Publish,
    Thread(String),
    React(String, usize),
    Reactions(String, usize),
    Reactors(usize),
    AddReaction(String),
    Emoji(String),
    EmojiDetails(String),
    EmojiFavorite,
    Expressions(Pickings),
    Shelf(String),
    UnicodeShelves,
    GifSearch(String),
    Gif(String, f64),
    Sticker(String),
    Erase,
    ChannelMenu(String),
    ChannelAction(String),
    Theme(String),
    Reveal(String),
    Control(String, String),
    Dismiss(String),
    OpenThread(String),
    Destination(String),
    Forward,
    Gather(String),
    CreateGroup,
    Tag(String),
    ClearTags,
    ReplyMention,
    Send,
    Photos,
    StopReplying,
    Link(&'static str),
    Copy(&'static str),
    Myself,
    Latest,
    Uncover(String),
    Poll(String, PollTap),
    Listen(String),
    ViewMedia(String),
    ViewAvatar,
    TurnViewer(usize),
    TouchViewer,
    MuteViewer,
    MoreInViewer,
    FollowMedia(String),
    Speed,
    FirstNew,
    Type,
    Invite(String),
    Saved(String, String),
    Mute,
    RequestFriend,
    Nothing,
}

pub struct Pressed<'a> {
    pub node: &'a Value,
    pub above: &'a [&'a Value],
}

fn prop<'a>(node: &'a Value, name: &str) -> &'a str {
    node["props"][name].as_str().unwrap_or_default()
}

pub fn id_of(node: &Value) -> &str {
    prop(node, "accessibilityId")
}

pub fn listens(node: &Value, event: &str) -> bool {
    node["props"]["on"]
        .as_array()
        .is_some_and(|events| events.iter().any(|own| own == event))
}

pub fn looks_pressable(node: &Value, event: &str) -> bool {
    listens(node, event) || (event == "press" && CONTROLS.contains(&prop(node, "role")))
}

pub fn may_act(node: &Value) -> bool {
    if prop(node, "pointerEvents") == "none" {
        return false;
    }

    node["kind"] == "input"
        || node["props"]["on"].is_array()
        || CONTROLS.contains(&prop(node, "role"))
        || node["props"]["rowActions"] == true
        || is_named(node)
        || KEYED
            .iter()
            .any(|prefix| prop(node, "key").starts_with(prefix))
}

fn is_named(node: &Value) -> bool {
    !id_of(node).is_empty() || !prop(node, "accessibilityLabel").is_empty()
}

fn after<'a>(id: &'a str, prefix: &str) -> Option<&'a str> {
    id.strip_prefix(prefix).filter(|rest| !rest.is_empty())
}

pub fn within(pressed: &Pressed<'_>, id: &str) -> bool {
    pressed.above.iter().any(|node| id_of(node) == id)
}

fn place_among(pressed: &Pressed<'_>, counts: impl Fn(&Value) -> bool) -> Option<usize> {
    pressed.above.first()?["children"]
        .as_array()?
        .iter()
        .filter(|sibling| counts(sibling))
        .position(|sibling| sibling["id"] == pressed.node["id"])
}

pub fn message_row<'a>(pressed: &Pressed<'a>) -> Option<&'a Value> {
    std::iter::once(pressed.node)
        .chain(pressed.above.iter().copied())
        .find(|node| id_of(node) == "message-row")
}

fn reaction(pressed: &Pressed<'_>) -> Option<Act> {
    let row = message_row(pressed)?;
    let flow = pressed
        .above
        .first()
        .filter(|parent| parent["kind"] == "flow")?;
    let place = flow["children"]
        .as_array()?
        .iter()
        .position(|sibling| sibling["id"] == pressed.node["id"])?;

    Some(Act::React(prop(row, "key").to_owned(), place))
}

pub fn emoji_text(codes: &str) -> Option<String> {
    codes
        .split('-')
        .map(|code| u32::from_str_radix(code, 16).ok().and_then(char::from_u32))
        .collect()
}

fn shown_emoji(node: &Value) -> Option<String> {
    let uri = prop(node, "uri");

    after(uri, "emoji://").and_then(emoji_text).or_else(|| {
        node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(shown_emoji)
    })
}

fn gif(pressed: &Pressed<'_>) -> Option<Act> {
    let frame = pressed.node["children"].as_array()?.first()?;
    let picture = frame["children"].as_array()?.first()?;
    let uri = prop(picture, "uri");

    is_gif(uri).then(|| {
        Act::Gif(
            uri.to_owned(),
            frame["props"]["height"].as_f64().unwrap_or_default(),
        )
    })
}

fn expressions(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);
    let label = prop(pressed.node, "accessibilityLabel");

    if id == "emoji-favorite" {
        return Some(Act::EmojiFavorite);
    }

    if !within(pressed, "xp-sheet-content") {
        return None;
    }

    if let Some(sticker) = after(id, "expression.sticker:") {
        return Some(Act::Sticker(sticker.to_owned()));
    }

    if let Some(shelf) =
        after(id, "expression.category:").or_else(|| after(prop(pressed.node, "key"), SHELF_TAB))
    {
        return Some(Act::Shelf(shelf.to_owned()));
    }

    if let Some(category) = after(label, "Category, ").filter(|name| *name != "Favorites") {
        return Some(Act::GifSearch(category.to_owned()));
    }

    match (id, label) {
        ("xp-tabs-control:segment:0", _) => Some(Act::Expressions(Pickings::Emoji)),
        ("xp-tabs-control:segment:1", _) => Some(Act::Expressions(Pickings::Gifs)),
        ("xp-tabs-control:segment:2", _) => Some(Act::Expressions(Pickings::Stickers)),
        ("unicode-emoji-shortcut", _) => Some(Act::UnicodeShelves),
        (_, "Backspace") => Some(Act::Erase),
        (_, "Clear") => Some(Act::GifSearch(String::new())),
        _ if listens(pressed.node, "press") => gif(pressed),
        _ => None,
    }
}

fn poll_tap(id: &str) -> Option<(&str, PollTap)> {
    if let Some(picked) = after(id, astral_mirror::POLL_ANSWER) {
        let (message, answer) = picked.split_once(':')?;

        return Some((message, PollTap::Answer(answer.parse().ok()?)));
    }

    [
        (astral_mirror::POLL_RESULTS, PollTap::Results),
        (astral_mirror::POLL_PRIMARY, PollTap::Vote),
        (astral_mirror::POLL_REMOVE, PollTap::Remove),
    ]
    .into_iter()
    .find_map(|(prefix, tap)| Some((after(id, prefix)?, tap)))
}

fn message(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);
    let key = prop(pressed.node, "key");
    let label = prop(pressed.node, "accessibilityLabel");

    if let Some(thread) = after(key, "thread-card:").or_else(|| after(id, "threads.row:")) {
        return Some(Act::OpenThread(thread.to_owned()));
    }

    if let Some(message) = after(key, "pin-notice:").or_else(|| after(key, "reply-to:")) {
        return Some(Act::Reveal(message.to_owned()));
    }

    if let Some((message, control)) =
        after(id, astral_mirror::CONTROL).and_then(|control| control.split_once(':'))
    {
        return Some(Act::Control(message.to_owned(), control.to_owned()));
    }

    if id == astral_mirror::PLAY {
        return after(prop(pressed.node, "key"), astral_mirror::VOICE_KEY)
            .map(|message| Act::Listen(message.to_owned()));
    }

    if id == astral_mirror::TO_NEW {
        return Some(Act::FirstNew);
    }

    if id == astral_mirror::SPEED {
        return Some(Act::Speed);
    }

    if let Some(picture) = after(id, astral_mirror::SPOILER) {
        return Some(Act::Uncover(picture.to_owned()));
    }

    if let Some((message, tap)) = poll_tap(id) {
        return Some(Act::Poll(message.to_owned(), tap));
    }

    if let Some(message) = after(id, astral_mirror::DISMISS) {
        return Some(Act::Dismiss(message.to_owned()));
    }

    if let Some(message) = after(id, "message.add_reaction:") {
        return Some(Act::AddReaction(message.to_owned()));
    }

    if let Some(destination) = after(id, "share.destination.") {
        return Some(Act::Destination(destination.to_owned()));
    }

    if id.starts_with("expression.emoji:") {
        return shown_emoji(pressed.node).map(Act::Emoji);
    }

    if let Some(act) = expressions(pressed) {
        return Some(act);
    }

    if within(pressed, "destination-picker") && label == "Copy Message Link" {
        return Some(Act::Message("copy_link".to_owned()));
    }

    if within(pressed, DETAILS) {
        if label == "Create Thread" {
            return Some(Act::Message("create_thread".to_owned()));
        }

        if prop(pressed.node, "role") == "tab" {
            return place_among(pressed, |sibling| prop(sibling, "role") == "tab").map(Act::Tab);
        }
    }

    let in_tab_bar = pressed.above.first().is_some_and(|bar| {
        prop(bar, "role") == "tablist" && prop(bar, "accessibilityLabel") == "Tab bar"
    });

    if in_tab_bar {
        return place_among(pressed, |sibling| prop(sibling, "role") == "tab").map(Act::Reactors);
    }

    match id {
        "share-send" => Some(Act::Forward),
        "Close" if within(pressed, "destination-picker") => Some(Act::Back),
        "composer.reply_mention" => Some(Act::ReplyMention),
        _ => None,
    }
}

fn call(pressed: &Pressed<'_>) -> Option<Act> {
    let press = match id_of(pressed.node) {
        "dm.call" | "dm.video" => CallPress::Friend,
        "prejoin-join" => CallPress::Join,
        "prejoin-mic" | "panel-mute" => CallPress::Mute,
        "call.deafen" => CallPress::Deafen,
        "panel-leave" => CallPress::Leave,
        "panel-close" => CallPress::Minimize,
        "prejoin-chat" | "panel-chat" | "call.chat" => CallPress::Chat,
        "voice.pip.expand" => CallPress::Expand,
        "call.accept" => CallPress::Accept,
        "call.decline" => CallPress::Decline,
        "panel-invite" | "voice-invite-cta-row" => return Some(Act::Open("invite")),
        id => return after(id, "tile-pill-").map(|person| Act::Person(person.to_owned())),
    };

    Some(Act::Call(press))
}

fn friends(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);

    if let Some(channel) = after(id, "dm.row:") {
        return Some(Act::Channel(channel.to_owned()));
    }

    if let Some(person) = after(id, "user-") {
        return Some(Act::Direct(person.to_owned()));
    }

    if let Some(person) =
        after(id, "ng-user-").or_else(|| after(prop(pressed.node, "key"), "group-pick:"))
    {
        return Some(Act::Gather(person.to_owned()));
    }

    if let Some(person) = after(id, "channel.details.member:") {
        return Some(Act::Person(person.to_owned()));
    }

    if within(pressed, "friends.root") {
        if let Some(person) = after(id, "row-") {
            return Some(Act::Person(person.to_owned()));
        }

        if let Some(person) = after(id, "message-") {
            return Some(Act::Direct(person.to_owned()));
        }

        return match prop(pressed.node, "accessibilityLabel") {
            "Close" => Some(Act::Back),
            "Add Friends" => Some(Act::Open("friends.add")),
            _ => None,
        };
    }

    if prop(pressed.node, "accessibilityLabel") == "Message" && within(pressed, "profile-scroll") {
        return Some(Act::Greet);
    }

    if let Some(person) = after(id, "inbox.accept:") {
        return Some(Act::AcceptFriend(person.to_owned()));
    }

    if let Some(person) = after(id, "inbox.ignore:") {
        return Some(Act::IgnoreFriend(person.to_owned()));
    }

    if let Some(notice) = after(id, "inbox.item:") {
        return Some(Act::Notice(notice.to_owned()));
    }

    match id {
        "inbox.more" => Some(Act::Open("notifications.more")),
        "Back" => Some(Act::Back),
        "dm.details.peer" => Some(Act::Peer),
        "dm-new-message" => Some(Act::Open("messages.new")),
        "new-group" => Some(Act::Open("messages.group")),
        "add-a-friend" => Some(Act::Open("friends.add")),
        "dm-add-friends" => Some(Act::Open("friends.add")),
        "Friends" if within(pressed, "you-tab-pages") => Some(Act::Open("friends")),
        _ => None,
    }
}

fn forum(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);
    let label = prop(pressed.node, "accessibilityLabel");

    if let Some(post) = after(prop(pressed.node, "key"), "forum-post:") {
        return Some(Act::Channel(post.to_owned()));
    }

    if let Some(tag) = after(prop(pressed.node, "key"), "forum-tag:") {
        return Some(Act::Tag(tag.to_owned()));
    }

    if id == "Tags" {
        return Some(Act::Open("forum.tags"));
    }

    if id == "Sort & View" {
        return Some(Act::Open("forum.sort"));
    }

    if matches!(id, "forum-follow" | "forum-share") {
        return Some(Act::Thread(label.to_owned()));
    }

    if within(pressed, DETAILS) {
        return match label {
            "Settings" => Some(Act::Open("thread.settings")),
            "Search" => Some(Act::Open("search")),
            "Mute" | "Unmute" => Some(Act::Mute),
            "Invite Members" => Some(Act::Open("invite")),
            _ => None,
        };
    }

    if THREAD_ACTIONS.contains(&id) {
        return Some(Act::Thread(id.to_owned()));
    }

    match label {
        "New Post" if within(pressed, "panels-chat") => Some(Act::Open("forum.new")),
        "Post Guidelines" => Some(Act::Open("forum.guidelines")),
        "Create" => Some(Act::CreateGroup),
        "Got It" | "Close" | "Back" if id.is_empty() => Some(Act::Back),
        "Clear" if id.is_empty() => Some(Act::ClearTags),
        "Post" => Some(Act::Publish),
        "Save" => Some(Act::Thread(label.to_owned())),
        _ => None,
    }
}

fn held(pressed: &Pressed<'_>) -> Option<Act> {
    if id_of(pressed.node).starts_with("expression.emoji:") {
        return shown_emoji(pressed.node).map(Act::EmojiDetails);
    }

    if let Some(channel) = [
        "navigation.channel:",
        "navigation.category:",
        "navigation.server:",
        "dm.row:",
    ]
    .iter()
    .find_map(|prefix| after(id_of(pressed.node), prefix))
    {
        return Some(Act::ChannelMenu(channel.to_owned()));
    }

    if let Some(Act::React(message, place)) = reaction(pressed) {
        return Some(Act::Reactions(message, place));
    }

    (id_of(pressed.node) == "message-row" || pressed.node["props"]["rowActions"] == true)
        .then(|| message_row(pressed))
        .flatten()
        .map(|row| Act::Menu(prop(row, "key").to_owned()))
}

fn elsewhere(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);

    let named = if id.is_empty() {
        prop(pressed.node, "accessibilityLabel")
    } else {
        id
    };

    if let Some(url) = listed(&LINKS, named) {
        return Some(Act::Link(url));
    }

    if id.starts_with("gif-suggestion-") {
        return Some(Act::GifSearch(
            controls::first_text(pressed.node)
                .unwrap_or_default()
                .to_owned(),
        ));
    }

    if let Some(person) = after(id, "invite-send-") {
        return Some(Act::Invite(person.to_owned()));
    }

    if let Some((channel, message)) =
        after(id, "for-later-item:").and_then(|saved| saved.split_once(':'))
    {
        return Some(Act::Saved(channel.to_owned(), message.to_owned()));
    }

    if prop(pressed.node, "accessibilityHint").ends_with(", Account Settings") {
        return Some(Act::Open("account"));
    }

    match named {
        "guild-invite" | "tab-invite" | "panel-invite" => Some(Act::Open("invite")),
        "add-friend-send" => Some(Act::RequestFriend),
        "invite-copy" | "invite-share" => Some(Act::Copy(INVITE)),
        "Jump To Present" => Some(Act::Latest),
        "" if prop(pressed.node, "role") == "imagebutton" && within(pressed, "you-scroll") => {
            Some(Act::Myself)
        }
        "" if listens(pressed.node, "press") && within(pressed, "chat-input-container") => {
            Some(Act::Type)
        }
        _ => None,
    }
}

fn within_notifications(pressed: &Pressed<'_>) -> bool {
    pressed
        .above
        .first()
        .is_some_and(|group| prop(group, "role") == "radiogroup")
}

fn viewer(id: &str) -> Option<Act> {
    if let Some(place) = after(id, astral_mirror::THUMB) {
        return place.parse().ok().map(Act::TurnViewer);
    }

    if let Some(url) = after(id, astral_mirror::LINKED) {
        return Some(Act::FollowMedia(url.to_owned()));
    }

    match id {
        astral_mirror::AVATAR => Some(Act::ViewAvatar),
        "viewer-close" => Some(Act::Back),
        "viewer-more" => Some(Act::MoreInViewer),
        "viewer-mute" => Some(Act::MuteViewer),
        "viewer-content-tap" | "viewer-play" => Some(Act::TouchViewer),
        _ => after(id, astral_mirror::OPEN_MEDIA).map(|_| Act::ViewMedia(id.to_owned())),
    }
}

fn tapped(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);

    if let Some(act) = viewer(id) {
        return Some(act);
    }

    if pressed.node["kind"] == "input" {
        return Some(Act::Type);
    }

    if let Some(action) = after(prop(pressed.node, "key"), CHANNEL_ACTION) {
        return Some(Act::ChannelAction(action.to_owned()));
    }

    if within_notifications(pressed) && id.starts_with("level-") {
        return Some(Act::ChannelAction(id.to_owned()));
    }

    if let Some(route) = listed(&PAGES, id) {
        return Some(Act::Open(route));
    }

    if let Some(route) = listed(&TABS, id) {
        return Some(Act::Swap(route));
    }

    if let Some(theme) = choice_of(pressed.node) {
        return Some(Act::Theme(theme));
    }

    if controls::option(pressed.node).is_some() {
        return Some(Act::Pick(pressed.node.clone()));
    }

    if let Some((group, name)) = pressed
        .above
        .first()
        .and_then(|group| controls::radio(group, pressed.node))
    {
        return Some(Act::Choose(group.to_owned(), name.to_owned()));
    }

    if let Some(act) = message(pressed)
        .or_else(|| call(pressed))
        .or_else(|| elsewhere(pressed))
        .or_else(|| friends(pressed))
        .or_else(|| forum(pressed))
    {
        return Some(act);
    }

    if let Some(switch) = std::iter::once(pressed.node)
        .chain(pressed.above.iter().copied())
        .find(|node| controls::switch(node).is_some())
    {
        return Some(Act::Flip(switch.clone()));
    }

    if controls::checkbox(pressed.node).is_some() {
        return Some(Act::Tick(pressed.node.clone()));
    }

    if prop(pressed.node, "role") == "tab" && within(pressed, SEARCH) {
        return place_among(pressed, |sibling| prop(sibling, "role") == "tab").map(Act::Tab);
    }

    if let Some(result) = after(id, "search.result:") {
        return Some(Act::Found(result.to_owned()));
    }

    if let Some(picked) = after(id, "composer.suggestion.") {
        return Some(Act::Suggestion(
            picked.to_owned(),
            prop(pressed.node, "accessibilityLabel").to_owned(),
        ));
    }

    if prop(pressed.node, "accessibilityLabel") == "Clear" && within(pressed, SEARCH) {
        return Some(Act::ClearSearch);
    }

    if matches!(id, "nav.back" | "search-preview-back" | "Close")
        || (id.is_empty() && prop(pressed.node, "accessibilityLabel") == "Back")
    {
        return Some(Act::Back);
    }

    let open = match id {
        "navigation.messages" => "dms",
        "you_bar_profile_button" => "you",
        "you_bar_notifications_button" => "notifications",
        "you_tab_settings_button" => "settings",
        "guild-search" | "dm-search" | "search.entry" => "search",
        "dm.header" => "members",
        "search.preview.jump" => return Some(Act::Jump),
        "send" => return Some(Act::Send),
        "composer.attachments" => return Some(Act::Photos),
        "composer.context.cancel" => return Some(Act::StopReplying),
        "composer.expressions" => {
            return Some(if pressed.node["props"]["accessibilityExpanded"] == true {
                Act::Back
            } else {
                Act::Open("emoji")
            });
        }
        _ => "",
    };

    if !open.is_empty() {
        return Some(Act::Open(open));
    }

    if let Some(channel) = after(id, "navigation.channel:") {
        return Some(Act::Channel(channel.to_owned()));
    }

    if let Some(category) = after(id, "navigation.category:") {
        return Some(Act::Category(category.to_owned()));
    }

    if let Some(message) = after(id, "message.avatar:").or_else(|| after(id, "message.author:")) {
        return Some(Act::Profile(message.to_owned()));
    }

    if let Some(action) = after(id, "message.actions.") {
        return Some(Act::Message(action.to_owned()));
    }

    if after(id, "navigation.server:").is_some() {
        return Some(Act::Open("home"));
    }

    reaction(pressed)
}

pub fn act(pressed: &Pressed<'_>, touch: Touch) -> Option<Act> {
    let found = match touch {
        Touch::Tap => tapped(pressed),
        Touch::Hold => held(pressed),
    };

    let event = match touch {
        Touch::Tap => "press",
        Touch::Hold => "longPress",
    };

    found.or_else(|| {
        (listens(pressed.node, event) && is_named(pressed.node)).then_some(Act::Nothing)
    })
}

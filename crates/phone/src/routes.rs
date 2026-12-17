use serde::Serialize;
use serde_json::Value;

use crate::controls;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    Push,
    Sheet,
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

pub const SCREENS: [Screen; 39] = [
    screen("home", "flow", 14, None),
    screen("dms", "social", 193, None),
    screen("dm", "social", 202, PUSH),
    screen("dm.details", "social", 204, SHEET),
    screen("friends", "social", 214, SHEET),
    screen("friends.add", "social", 195, SHEET),
    screen("servers", "tour", 33, None),
    screen("chat", "flow", 10, PUSH),
    screen("search", "social", 11, SHEET),
    screen("search.results", "social", 39, SHEET),
    screen("search.preview", "social", 44, PUSH),
    screen("forum", "social", 161, PUSH),
    screen("forum.sort", "social", 166, SHEET),
    screen("forum.guidelines", "social", 163, SHEET),
    screen("forum.new", "social", 164, SHEET),
    screen("post", "social", 172, PUSH),
    screen("thread.details", "social", 176, SHEET),
    screen("thread.settings", "social", 177, PUSH),
    screen("notifications", "social", 187, PUSH),
    screen("notifications.more", "social", 188, SHEET),
    screen("settings", "pages", 17, SHEET),
    screen("you", "flow", 32, SHEET),
    screen("members", "session", 43, SHEET),
    screen("profile", "session", 36, SHEET),
    screen("menu", "flow", 12, SHEET),
    screen("emoji", "emoji", 24, SHEET),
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
];

const SEARCH: &str = "search-screen";

const THREAD_ACTIONS: [&str; 5] = [
    "Open Post",
    "Lock Post",
    "Copy Link",
    "Unfollow Post",
    "Delete Post",
];

const PAGES: [(&str, &str); 12] = [
    ("Notification Settings", "settings.notifications"),
    ("settings.row.social", "settings.social"),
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

const TABS: [(&str, &str); 2] = [
    ("social-tabs:segment:0", "settings.social"),
    ("social-tabs:segment:1", "settings.social.games"),
];

fn listed(list: &[(&str, &'static str)], id: &str) -> Option<&'static str> {
    list.iter()
        .find(|(control, _)| *control == id)
        .map(|(_, route)| *route)
}

pub fn find(route: &str) -> Option<Screen> {
    SCREENS.iter().copied().find(|screen| screen.route == route)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Tap,
    Hold,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Back,
    Open(&'static str),
    Swap(&'static str),
    Flip(Value),
    Pick(Value),
    Channel(String),
    Category(String),
    Profile(String),
    Person(String),
    Peer,
    Greet,
    Notice(String),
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
    Send,
    StopReplying,
    Type,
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

pub fn may_act(node: &Value) -> bool {
    node["kind"] == "input"
        || node["props"]["on"].is_array()
        || node["props"]["rowActions"] == true
        || is_named(node)
        || prop(node, "key").starts_with("forum-post:")
}

fn is_named(node: &Value) -> bool {
    !id_of(node).is_empty() || !prop(node, "accessibilityLabel").is_empty()
}

fn after<'a>(id: &'a str, prefix: &str) -> Option<&'a str> {
    id.strip_prefix(prefix).filter(|rest| !rest.is_empty())
}

fn within(pressed: &Pressed<'_>, id: &str) -> bool {
    pressed.above.iter().any(|node| id_of(node) == id)
}

fn place_among(pressed: &Pressed<'_>, counts: impl Fn(&Value) -> bool) -> Option<usize> {
    pressed.above.first()?["children"]
        .as_array()?
        .iter()
        .filter(|sibling| counts(sibling))
        .position(|sibling| sibling["id"] == pressed.node["id"])
}

fn message_row<'a>(pressed: &Pressed<'a>) -> Option<&'a Value> {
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

fn friends(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);

    if let Some(channel) = after(id, "dm.row:") {
        return Some(Act::Channel(channel.to_owned()));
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

    if let Some(notice) = after(id, "inbox.item:") {
        return Some(Act::Notice(notice.to_owned()));
    }

    match id {
        "inbox.more" => Some(Act::Open("notifications.more")),
        "Back" => Some(Act::Back),
        "dm.details.peer" => Some(Act::Peer),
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

    if id == "Sort & View" {
        return Some(Act::Open("forum.sort"));
    }

    if matches!(id, "forum-follow" | "forum-share") {
        return Some(Act::Thread(label.to_owned()));
    }

    if within(pressed, "channel.details") {
        return match label {
            "Settings" => Some(Act::Open("thread.settings")),
            "Search" => Some(Act::Open("search")),
            _ => None,
        };
    }

    if THREAD_ACTIONS.contains(&id) {
        return Some(Act::Thread(id.to_owned()));
    }

    match label {
        "New Post" if within(pressed, "panels-chat") => Some(Act::Open("forum.new")),
        "Post Guidelines" => Some(Act::Open("forum.guidelines")),
        "Got It" | "Close" if id.is_empty() => Some(Act::Back),
        "Post" => Some(Act::Publish),
        "Save" => Some(Act::Thread(label.to_owned())),
        _ => None,
    }
}

fn held(pressed: &Pressed<'_>) -> Option<Act> {
    (id_of(pressed.node) == "message-row" || pressed.node["props"]["rowActions"] == true)
        .then(|| message_row(pressed))
        .flatten()
        .map(|row| Act::Menu(prop(row, "key").to_owned()))
}

fn tapped(pressed: &Pressed<'_>) -> Option<Act> {
    let id = id_of(pressed.node);

    if pressed.node["kind"] == "input" {
        return Some(Act::Type);
    }

    if let Some(route) = listed(&PAGES, id) {
        return Some(Act::Open(route));
    }

    if let Some(route) = listed(&TABS, id) {
        return Some(Act::Swap(route));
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

    if let Some(act) = friends(pressed).or_else(|| forum(pressed)) {
        return Some(act);
    }

    if let Some(switch) = std::iter::once(pressed.node)
        .chain(pressed.above.iter().copied())
        .find(|node| controls::switch(node).is_some())
    {
        return Some(Act::Flip(switch.clone()));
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

    if matches!(id, "nav.back" | "search-preview-back")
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

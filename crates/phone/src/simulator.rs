mod bots;
mod calls;
mod connection;
mod life;
mod links;
mod listening;
mod loading;
mod moment;
mod objects;
mod paging;
mod polling;
mod pushes;
mod reading;
mod requests;
mod viewing;

use std::collections::{BTreeMap, BTreeSet};

use astral_core::app::{self, exchange};
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use astral_core::lua::plugins::storage::Storage;
use astral_core::settings::{navigator, pages::settings_route_of};
use astral_core::support::local_clock::{self, LocalZone};
use astral_core::wire::ids::wire_set_current_channel;
use astral_core::wire::refresh_scope;
use astral_guest::Payload;

use astral_mirror::{
    BotForm, CLEAR_AFTER, COOLDOWNS, ChannelMenu, Clock, EventDraft, Form, Forwarding, Gathering,
    InView, Link, ME, Managing, Message, NamedEmoji, Order, Person, Pickings, Polling, Profile,
    SEND_PICKED, SERVER_ID, Search, Snapshot, View, Viewing, clear_name, opening_channel,
    shelf_key, suggested_thread_name,
};

use astral_world::{
    Account, Act as Doing, Crowd, ObjectEdit, Pace, Response, Scene, World, ids, permissions,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::bridge::Ask;
use crate::busy::Busy;
use crate::choices::{self, CHOICE, COMMUNITY, Outcome, Question, SHORT_CHOICE};
use crate::controls::{self, Controls, first_text};
use crate::device::App;
use crate::dress;
use crate::journal::{Cause, Journal};
use crate::judge::catch_up::{self, CatchUp};
use crate::judge::day::{Writer, writer_of};
use crate::judge::look_alike::{self, LookAlike};
use crate::judge::movement::{Movements, Watch};
use crate::judge::stage::{Outbox, Sent};
use crate::laid_over::{is_laid_over, lay_over, on_sheet, recorded_id};
use crate::library::{Drawn, Library, Reword};
use crate::pages::{self, CLEAR, Confirm, Errand, Field, MenuRow, STATUS, errand};
use crate::photos::{self, Photos};
use crate::picking::{Picking, ROWS_AT_ONCE, gif_embed, standard_stickers};
use crate::pictures::Pictures;
use crate::property_names;
use crate::rest;
use crate::routes::{self, ANDROID_CAPTURE, Act, Motion, Pressed, Screen, Touch, VIEWER};

use crate::server_settings::{
    CHANNEL, CHANNEL_CATEGORY, CHANNEL_PERMISSIONS, CHANNELS, Deed, MEMBERS, MODERATION, OVERVIEW,
    PERMISSIONS, ROLE, ROLE_MEMBERS, ROLES, SERVER, deed, drawn, field, merged,
};

use crate::came_from::{self, Trail};
use crate::session::{Phone, Start};
use crate::silence::Again;
use crate::spoken::{Spoken, spoken};
use crate::store::Store;
use crate::suggest::{self, Asked};
use crate::theme_choice::{self, AUTOMATIC, DARK};
use crate::together::Together;
use crate::web::Web;
use crate::why::Why;
use bots::AskedMenu;
use calls::Calls;
pub use connection::Network;
use connection::{Connection, OFFLINE_ERROR};
use listening::Listening;
use loading::Loading;
pub use moment::Moment;
pub use objects::ObjectChange;
use reading::Reading;
use requests::HeldRequest;

const VOICE_CHANNEL: u64 = 2;
const SIMULATED_VOICE_CHANNEL: &str = "1580000000000001004";
const ASTRAL_NODES: std::ops::Range<i64> = 1_000_000_000..1_500_000_000;

const CHANNEL_LINKS: [&str; 4] = [
    "https://discord.com/channels/",
    "https://ptb.discord.com/channels/",
    "https://canary.discord.com/channels/",
    "discord://-/channels/",
];

const API: &str = "https://discord.com/api/v9";
const SERVER_LINK: &str = "https://discord.com/channels";
const DEFAULT_NAME: &str = "Nova";
const DEFAULT_USERNAME: &str = "nova";
const DEFAULT_ID: &str = "1300000000020000100";
const SECOND_ID: &str = "1300000000020000900";
const SECOND_NAME: &str = "Nova at work";
const OPENED: &str = "opened";
const ROOT: &str = "home";
const CHAT: &str = "chat";
const UNREADS_FOR_MENTIONS: u64 = 1 << 9;
const UNREADS_FOR_ALL: u64 = 1 << 10;
const OWN_STATUS: &str = "Online";
const FRIEND_NOTE_LIMIT: i64 = 120;
const MUTE: &str = "channel.mute";
const NOTIFICATIONS: &str = "channel.notifications";
const PICKER: &str = "emoji";
const GIFS: &str = "emoji.gifs";
const FOUND_GIFS: &str = "emoji.gifs.found";
const FORUM_KIND: u64 = 15;
const FORUM: &str = "forum";
const POST: &str = "post";
const DIRECT: &str = "dm";
const SORTING: &str = "Recently Active";
const COMPOSER: &str = "composer";
const CUSTOM_STATUS: u8 = 4;
const BLOCKED: u8 = 2;
const SEARCH: &str = "search";
const SEARCH_RESULTS: &str = "search.results";
const PROFILE: &str = "profile";
const NOTIFICATIONS_PAGE: &str = "notifications";
const SEARCH_PREVIEW: &str = "search.preview";
const FORWARD: &str = "forward";
const REACTIONS: &str = "reactions";
const NEW_THREAD: &str = "thread.new";
const NEW_MESSAGE: &str = "messages.new";
const NEW_GROUP: &str = "messages.group";
const MAX_GROUP_PICKS: usize = 24;
const FORWARDED: u64 = 1;
const PUBLIC_THREAD: u64 = 11;
const TEST_CHANNEL: &str = "test-channel";
const SETTINGS: &str = "settings";
const SETTINGS_PAGE: &str = "settings.row.astral.";
const GATE: &str = "astral.support-gate";
const GATE_ACCEPTED: &str = "accepted";
const STORAGE_BYTES: usize = 1 << 20;
const PLUGIN_ROUTE: &str = "/plugin";
const LINK_ROUTE: &str = "/open";
const PAGES_PER_STOP: u64 = 64;
const SHEETS_PER_PAGE: u64 = 8;
const AUDIT_REASON: &str = "X-Audit-Log-Reason";
const MAXIMUM_ROUNDS: usize = 8;
const PRESENCE_UPDATE: u64 = 3;
const VOICE_STATE: u64 = 4;
const REQUEST_MEMBERS: u64 = 8;
const CALL_CONNECT: u64 = 13;
const RECENT_MESSAGES: usize = 12;
const MINUTE_MS: f64 = 60_000.0;
pub(crate) const DAY_MS: f64 = 24.0 * 60.0 * MINUTE_MS;

#[derive(Deserialize)]
pub struct Setup {
    #[serde(flatten)]
    pub start: Start,
    #[serde(default)]
    pub server: Option<Snapshot>,
    #[serde(default)]
    pub me: Option<Person>,
    #[serde(default)]
    pub me_id: Option<String>,
    #[serde(default)]
    pub scene: Option<String>,
    #[serde(default)]
    pub zone: Option<LocalZone>,
    #[serde(default)]
    pub now_ms: f64,
    /// The plugin whose values are kept from its first line on.
    #[serde(default)]
    pub watch: Option<String>,
    /// Whether text is followed from where it enters an addon to the screen.
    #[serde(default)]
    pub follow_text: bool,
    /// The connection from the first moment on.
    #[serde(default)]
    pub network: Network,
    /// Whether the page runs `astral.worker` jobs in an engine of their own.
    #[serde(default)]
    pub jobs_elsewhere: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Frame {
    pub tree: Value,
    pub page: u64,
    pub depth: usize,
    pub route: &'static str,
    pub motion: Option<Motion>,
    pub taps: Vec<i32>,
    pub holds: Vec<i32>,
    pub spoken: Spoken,
    pub activity: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Tick {
    pub frames: Vec<Frame>,
    pub effects: Vec<Value>,
    pub next: Option<f64>,
}

#[derive(Clone, Copy)]
struct Stop {
    id: u64,
    screen: Screen,
}

#[derive(Clone)]
struct Waiting {
    due_ms: f64,
    answer: Value,
}

#[derive(Clone)]
struct Slid {
    from: Value,
    to: f64,
}

fn show_slid(node: &mut Value, slid: &BTreeMap<i64, Slid>) {
    if let Some(moved) = node["id"].as_i64().and_then(|id| slid.get(&id))
        && node["props"]["value"] == moved.from
    {
        node["props"]["value"] = json!(moved.to);
    }

    for child in node["children"].as_array_mut().into_iter().flatten() {
        show_slid(child, slid);
    }
}

pub struct Simulator {
    phone: Phone,
    pub(crate) server: World,
    client: World,
    store: Store,
    library: Library,
    stack: Vec<Stop>,
    stops: u64,
    wanted: Option<Wanted>,
    channel: String,
    draft: String,
    typed: i32,
    commands: Value,
    form: Form,
    renaming: Option<String>,
    friend_query: Option<String>,
    person: Option<String>,
    search: Search,
    slid: BTreeMap<i64, Slid>,
    controls: Controls,
    gripped: Option<(i32, String)>,
    pictures: Pictures,
    replying: Option<String>,
    quiet_reply: bool,
    editing: Option<String>,
    theme: String,
    held_channel: Option<String>,
    favorites: Vec<String>,
    unfollowed: BTreeSet<String>,
    browse_query: String,
    status_text: String,
    status_draft: Option<String>,
    own_name: Option<String>,
    name_draft: Option<String>,
    role_color: Option<u32>,
    server_muted: bool,
    voice_mode: Option<String>,
    asking: Option<&'static Question>,
    photos: Option<Photos>,
    reordering: Option<astral_mirror::Choice>,
    bot_menu: Option<AskedMenu>,
    bot_form: Option<BotForm>,
    under_sheet: Option<Value>,
    answers: BTreeMap<&'static str, String>,
    clear_after: usize,
    event: Option<EventDraft>,
    listed_asked: Option<String>,
    picking: Picking,
    keyboard_height: f64,
    reacting: bool,
    reaction: usize,
    reactors: Vec<String>,
    reaction_names: Vec<String>,
    details_tab: usize,
    forwarding: Forwarding,
    gathering: Gathering,
    tags: Vec<String>,
    invited: Vec<String>,
    invite_query: String,
    saved: Vec<(String, String)>,
    request: Form,
    managing: Subject,
    pressed: Option<String>,
    collapsed: BTreeSet<String>,
    revealed: BTreeSet<String>,
    in_background: bool,
    polling: Polling,
    listening: Option<Listening>,
    viewing: Option<Viewing>,
    reading: Reading,
    loading: Loading,
    signed_in: bool,
    android: bool,
    push: bool,
    zone: LocalZone,
    connection: Connection,
    pub(crate) web: Web,
    pub(crate) busy: Busy,
    accounts: Accounts,
    now_ms: f64,
    stale: bool,
    pages: usize,
    frames: Vec<Frame>,
    unseen: bool,
    resting: Option<Watch>,
    outbox: Option<Outbox>,
    dark: bool,
    writers: Vec<Writer>,
    pub(crate) effects: Vec<Value>,
    waiting: Vec<Waiting>,
    held: Vec<HeldRequest>,
    journal: Journal,
    pub(crate) together: Together,
    crowd: Option<Crowd>,
    calls: Calls,
    heard: Option<BTreeSet<String>>,
    edits: Vec<ObjectEdit>,
}

/// The logins on this phone: where their files are and the one that isn't in use.
struct Accounts {
    root: String,
    discord_directory: String,
    other: Option<Account>,
    is_second: bool,
}

fn accept_support_gate(root: &str, me: &str) {
    let storage = Storage::open(&format!("{root}/plugin-storage.sqlite"), STORAGE_BYTES);

    storage.set(GATE, GATE_ACCEPTED, &json!(me));
}

fn named_emoji(emoji: &str) -> NamedEmoji {
    NamedEmoji {
        name: suggest::name_of(emoji).unwrap_or_default().to_owned(),
        surrogates: emoji.to_owned(),
    }
}

fn person_named(name: &str) -> Person {
    Person {
        name: name.to_owned(),
        username: DEFAULT_USERNAME.to_owned(),
        ..Person::default()
    }
}

fn world_of(setup: &Setup) -> World {
    let me = setup.me_id.as_deref().unwrap_or(DEFAULT_ID);
    let face = setup
        .me
        .clone()
        .unwrap_or_else(|| person_named(DEFAULT_NAME));
    let now = setup.now_ms as i64;

    let mut world = match &setup.server {
        Some(snapshot) => World::mirroring(snapshot, me, Some(&face), now),
        None => World::lounge(me, Some(&face), now),
    };

    if let Some(scene) = setup.scene.as_deref().and_then(Scene::parse) {
        scene.set(&mut world);
    }

    world.standard_stickers = standard_stickers();

    world
}

pub(crate) fn locate<'a>(
    tree: &'a Value,
    id: i64,
    above: &mut Vec<&'a Value>,
) -> Option<&'a Value> {
    if tree["id"] == id {
        return Some(tree);
    }

    above.push(tree);

    for child in tree["children"].as_array().into_iter().flatten() {
        if let Some(found) = locate(child, id, above) {
            return Some(found);
        }
    }

    above.pop();

    None
}

pub(crate) fn find<'a>(tree: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    if wanted(tree) {
        return Some(tree);
    }

    tree["children"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|child| find(child, wanted))
}

fn is_popover(node: &Value) -> bool {
    node["kind"] == "popover"
}

fn own_sheets(tree: &Value) -> usize {
    let own = tree["kind"] == "sheet"
        && routes::id_of(tree).starts_with(astral_core::app::overlays::IDENTIFIER_PREFIX);

    usize::from(own)
        + tree["children"]
            .as_array()
            .into_iter()
            .flatten()
            .map(own_sheets)
            .sum::<usize>()
}

fn note_presses<'a>(
    route: &str,
    node: &'a Value,
    above: &mut Vec<&'a Value>,
    taps: &mut Vec<i32>,
    holds: &mut Vec<i32>,
) {
    if let Some(id) = node_id(node).filter(|_| routes::may_act(node)) {
        let around: Vec<&Value> = above.iter().rev().copied().collect();

        let pressed = Pressed {
            node,
            above: &around,
        };

        if routes::listens(node, "press")
            || routes::act(&pressed, Touch::Tap).is_some()
            || deed(route, &pressed, &Value::Null).is_some()
            || errand(route, &pressed).is_some()
            || routes::looks_pressable(node, "press")
        {
            taps.push(id);
        }

        if routes::listens(node, "longPress") || routes::act(&pressed, Touch::Hold).is_some() {
            holds.push(id);
        }
    }

    above.push(node);

    for child in node["children"].as_array().into_iter().flatten() {
        note_presses(route, child, above, taps, holds);
    }

    above.pop();
}

pub(crate) fn label_of(node: &Value) -> &str {
    [
        routes::id_of(node),
        node["props"]["accessibilityLabel"]
            .as_str()
            .unwrap_or_default(),
        first_text(node).unwrap_or_default(),
    ]
    .into_iter()
    .find(|name| !name.is_empty())
    .unwrap_or_default()
}

pub(crate) fn name_of(pressed: &Pressed<'_>) -> String {
    let own = label_of(pressed.node);

    if !own.is_empty() {
        return own.to_owned();
    }

    let holder = pressed
        .above
        .iter()
        .map(|node| routes::id_of(node))
        .find(|id| !id.is_empty())
        .unwrap_or_default();

    format!("unnamed in {holder}")
}

pub(crate) fn is_from_discord(node: &Value) -> bool {
    node["id"].as_i64().is_some_and(is_discords)
}

/// Whether Discord drew the node with this number, not astral or an addon.
pub(crate) fn is_discords(id: i64) -> bool {
    !ASTRAL_NODES.contains(&id) && id < i64::from(dress::FIRST_ASTRAL_NODE)
}

fn covers_field(pressed: &Pressed<'_>) -> bool {
    let hidden = pressed.node["props"]["accessibilityHidden"] == true;
    let empty = pressed.node["children"]
        .as_array()
        .is_none_or(Vec::is_empty);

    hidden
        && empty
        && pressed
            .above
            .first()
            .is_some_and(|around| find(around, &|node| node["kind"] == "input").is_some())
}

fn note_answers<'a>(
    route: &str,
    node: &'a Value,
    above: &mut Vec<(&'a Value, bool)>,
    values: &Value,
    found: &mut Vec<(String, bool)>,
) -> bool {
    if node["props"]["pointerEvents"] == "none" {
        return false;
    }

    let around: Vec<&Value> = above.iter().rev().map(|(node, _)| *node).collect();

    let pressed = Pressed {
        node,
        above: &around,
    };

    let acts = routes::may_act(node)
        && (routes::act(&pressed, Touch::Tap).is_some_and(|act| act != Act::Nothing)
            || deed(route, &pressed, values).is_some()
            || errand(route, &pressed).is_some());
    let answers = acts
        || covers_field(&pressed)
        || above.last().is_some_and(|(_, answers)| *answers)
        || matches!(node["kind"].as_str(), Some("input" | "slider"));
    above.push((node, answers));
    let mut inside = false;

    for child in node["children"].as_array().into_iter().flatten() {
        inside |= note_answers(route, child, above, values, found);
    }

    above.pop();
    let holds_one = inside && !routes::listens(node, "press");

    if is_from_discord(node)
        && routes::may_act(node)
        && routes::looks_pressable(node, "press")
        && !holds_one
    {
        found.push((name_of(&pressed), answers));
    }

    answers || inside
}

fn node_id(node: &Value) -> Option<i32> {
    i32::try_from(node["id"].as_i64()?).ok()
}

fn header_pairs(response: &Response) -> Vec<(String, String)> {
    response
        .headers
        .iter()
        .map(|(name, value)| {
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            (name.clone(), text)
        })
        .collect()
}

fn is_done(answer: Option<&HttpResponse>) -> bool {
    answer.is_some_and(|answer| (200..300).contains(&answer.status))
}

fn body_when_done(answer: Option<HttpResponse>) -> Option<Value> {
    let answer = answer.filter(|answer| is_done(Some(answer)))?;

    serde_json::from_slice(&answer.body).ok()
}

fn request_of(method: &str, route: &str, body: &Value) -> HttpRequest {
    HttpRequest {
        method: method.to_owned(),
        url: format!("{API}{route}"),
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        body: if body.is_null() {
            Vec::new()
        } else {
            body.to_string().into_bytes()
        },
        ..HttpRequest::default()
    }
}

fn escaped(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

fn channel_link(url: &str) -> Option<(String, Option<String>)> {
    let path = CHANNEL_LINKS
        .iter()
        .find_map(|start| url.strip_prefix(start))?;
    let mut parts = path
        .split(['/', '?', '#'])
        .skip(1)
        .map(str::to_owned)
        .filter(|part| !part.is_empty());

    Some((parts.next()?, parts.next()))
}

#[derive(Clone, Copy)]
enum Wanted {
    Opened(Screen),
    Swapped(Screen),
}

impl Wanted {
    const fn capture(&self) -> &'static str {
        match self {
            Wanted::Opened(screen) | Wanted::Swapped(screen) => screen.capture,
        }
    }
}

#[derive(Clone, Default)]
struct Subject {
    channel: String,
    role: String,
    query: String,
    changes: Map<String, Value>,
}

fn link_in(job: &Value) -> Option<String> {
    let body: Value = serde_json::from_str(job["body"].as_str()?).ok()?;

    body["link"].as_str().map(str::to_owned)
}

fn place_in_list(node: &Value, above: &[&Value]) -> Option<(i32, i32)> {
    let mut row = node;

    for parent in above {
        if parent["kind"] == "list" {
            let place = parent["children"]
                .as_array()?
                .iter()
                .position(|child| child["id"] == row["id"])?;

            return Some((node_id(parent)?, i32::try_from(place).ok()?));
        }

        row = parent;
    }

    None
}

impl Simulator {
    pub fn start(setup: Setup, ask: Ask) -> Result<Simulator, String> {
        let server = world_of(&setup);
        let client = server.as_ready();
        let mut start = setup.start;

        if start.discord_directory.is_empty() {
            start.discord_directory = format!("{}/discord", start.root);
        }

        let zone = setup.zone.unwrap_or_default();

        if !zone.changes.is_empty() {
            local_clock::choose(zone.clone());
        }

        let mut store = Store::open(&start.discord_directory, &server.me)?;
        store.write(&client.rows());
        accept_support_gate(&start.root, &server.me);

        let accounts = Accounts {
            root: start.root.clone(),
            discord_directory: start.discord_directory.clone(),
            other: None,
            is_second: false,
        };

        let android = start.device.android;
        let push = start.device.push;

        if let Some(plugin) = &setup.watch {
            astral_core::lua::live_values::start(plugin, &[]);
        }

        if setup.follow_text {
            astral_core::lua::host::text_origins::start();
        }

        let phone = Phone::start(start, &property_names(), ask);
        let channel = opening_channel(&server.as_told().snapshot())
            .unwrap_or_default()
            .to_owned();

        let mut simulator = Simulator {
            phone,
            server,
            client,
            store,
            library: Library::default(),
            stack: Vec::new(),
            stops: 0,
            wanted: None,
            channel,
            draft: String::new(),
            typed: 0,
            commands: Value::Null,
            form: Form::default(),
            renaming: None,
            friend_query: None,
            person: None,
            search: Search::default(),
            slid: BTreeMap::new(),
            controls: Controls::default(),
            gripped: None,
            pictures: Pictures::default(),
            replying: None,
            quiet_reply: false,
            editing: None,
            theme: DARK.to_owned(),
            held_channel: None,
            favorites: Vec::new(),
            unfollowed: BTreeSet::new(),
            browse_query: String::new(),
            status_text: String::new(),
            status_draft: None,
            own_name: None,
            name_draft: None,
            role_color: None,
            server_muted: false,
            voice_mode: None,
            asking: None,
            photos: None,
            reordering: None,
            bot_menu: None,
            bot_form: None,
            under_sheet: None,
            answers: BTreeMap::new(),
            clear_after: CLEAR_AFTER.len() - 1,
            event: None,
            listed_asked: None,
            picking: Picking::default(),
            keyboard_height: 0.0,
            reacting: false,
            reaction: 0,
            reactors: Vec::new(),
            reaction_names: Vec::new(),
            details_tab: 0,
            forwarding: Forwarding::default(),
            gathering: Gathering::default(),
            invited: Vec::new(),
            invite_query: String::new(),
            saved: Vec::new(),
            request: Form::default(),
            tags: Vec::new(),
            managing: Subject::default(),
            pressed: None,
            collapsed: BTreeSet::new(),
            revealed: BTreeSet::new(),
            in_background: false,
            polling: Polling::default(),
            listening: None,
            viewing: None,
            reading: Reading::default(),
            loading: Loading::default(),
            signed_in: setup.me.is_some(),
            android,
            push,
            zone,
            connection: Connection::new(setup.network),
            web: Web::default(),
            busy: Busy::default(),
            accounts,
            now_ms: setup.now_ms,
            stale: false,
            pages: 0,
            frames: Vec::new(),
            unseen: false,
            resting: None,
            outbox: None,
            dark: false,
            writers: Vec::new(),
            effects: Vec::new(),
            waiting: Vec::new(),
            held: Vec::new(),
            journal: Journal::default(),
            together: Together::default(),
            crowd: None,
            calls: Calls::default(),
            heard: None,
            edits: Vec::new(),
        };

        simulator.server.connect();
        simulator.sync();

        Ok(simulator)
    }

    pub fn keep_journal(&mut self, on: bool) {
        self.journal.record(on);
        refresh_scope::record(on);
    }

    pub fn why(&self, node: i64) -> Why {
        self.phone.why(node)
    }

    /// Where a word on the screen came from, unless text is not followed.
    pub fn came_from(&self, question: &came_from::Question) -> Option<Trail> {
        came_from::came_from(&self.phone.tree()?, question)
    }

    pub fn journal(&mut self) -> &Journal {
        self.shoot();
        &self.journal
    }

    pub(crate) fn note(&mut self, cause: Option<Cause>) {
        self.shoot();

        if let Some(cause) = cause {
            self.journal.note(cause);
        }
    }

    fn shoot(&mut self) {
        if self.journal.owes_shot()
            && let Some(frame) = self.built_frame()
        {
            self.journal.shoot(self.now_ms, &frame);
        }
    }

    pub fn phone(&mut self) -> &mut Phone {
        &mut self.phone
    }

    pub fn client(&self) -> &World {
        &self.client
    }

    pub fn server(&self) -> &World {
        &self.server
    }

    /// Whether the screen `route` names can be drawn now.
    pub fn has_screen(&self, route: &str) -> bool {
        routes::find(route, self.android).is_some_and(|screen| self.library.has(screen.capture))
    }

    /// Whether an element on the screen `route` names has one of `identifiers`.
    pub fn screen_shows_any(&self, route: &str, identifiers: &BTreeSet<String>) -> bool {
        routes::find(route, self.android)
            .is_some_and(|screen| self.library.shows_any(screen.capture, identifiers))
    }

    pub fn channel(&self) -> &str {
        &self.channel
    }

    pub fn now_ms(&self) -> f64 {
        self.now_ms
    }

    /// Changes Discord's texts on every screen added after this, as a phone in another language would.
    pub fn reword(&mut self, reword: Reword) {
        self.library.reword = Some(reword);
    }

    pub fn add_screen(&mut self, name: &str, bytes: &[u8]) -> Result<usize, String> {
        let batches = self.library.add(name, bytes)?;

        match self.wanted.filter(|wanted| wanted.capture() == name) {
            Some(Wanted::Opened(screen)) => {
                self.wanted = None;
                self.show_screen(screen);
            }
            Some(Wanted::Swapped(screen)) => {
                self.wanted = None;
                self.show_swapped(screen);
            }
            None => {}
        }

        Ok(batches)
    }

    pub fn boot(&mut self) {
        self.note(Some(Cause::Start));
        self.preload_directs();
        self.open(ROOT);

        if !self.channel.is_empty() {
            self.open(CHAT);
        }
    }

    /// Signs in as the phone's other account, as Discord's account switcher does. Nothing happens when it is in use.
    pub(crate) fn switch_account(&mut self, second: bool) -> bool {
        if self.accounts.is_second == second {
            return false;
        }

        let other = self
            .accounts
            .other
            .take()
            .unwrap_or_else(|| self.server.sign_up(SECOND_ID, SECOND_NAME));

        let store = Store::open(&self.accounts.discord_directory, other.me());

        let Ok(store) = store else {
            self.accounts.other = Some(other);
            return false;
        };

        self.accounts.other = Some(self.server.sign_in(other));
        self.accounts.is_second = second;
        self.store = store;
        accept_support_gate(&self.accounts.root, &self.server.me);
        self.client = self.server.as_ready();
        self.stop_loading();
        self.store.write(&self.client.rows());
        self.calls = Calls::default();
        self.draft.clear();
        self.replying = None;
        self.editing = None;
        self.held_channel = None;
        self.person = None;
        self.search = Search::default();
        self.stack.clear();
        opening_channel(&self.server.as_told().snapshot())
            .unwrap_or_default()
            .clone_into(&mut self.channel);
        self.server.restart();
        self.sync();
        self.preload_directs();
        self.open(ROOT);
        self.stale = true;

        true
    }

    pub fn set_theme(&mut self, theme: &str, choice: Option<String>) {
        self.phone.set_theme(theme);

        if self.theme != AUTOMATIC || theme != DARK {
            self.theme = choice.unwrap_or_else(|| theme.to_owned());
        }

        self.stale = true;
    }

    pub fn set_keyboard(&mut self, height: f64) {
        let height = height.max(0.0);

        if height != self.keyboard_height {
            self.keyboard_height = height;
            self.stale = true;
        }
    }

    pub fn announce(&mut self, event: &str) {
        match event {
            "gateway.invalid_session" => self.server.drop_session(false),
            "gateway.invalid_session.resumable" => self.server.drop_session(true),
            "gateway.reconnect" => self.server.reconnect(),
            _ => {
                self.phone
                    .complete(&json!({ "kind": "event", "name": event }));
                self.follow_app(event);
                return;
            }
        }

        self.sync();
    }

    fn view(&self, snapshot: &Snapshot) -> View {
        let moderates = self.client.permissions(&self.client.me, &self.channel)
            & astral_world::permissions::MANAGE_MESSAGES
            != 0;

        View {
            me: self.signed_in.then(|| Profile {
                person: self.client.person(&self.client.me),
            }),
            drafting: !self.draft.trim().is_empty(),
            draft: Some(self.draft.clone()),
            moderates,
            replying: self.replying.clone(),
            quiet_reply: self.quiet_reply,
            editing: self.editing.is_some(),
            reaction: self.reaction,
            reactors: self.reactors.clone(),
            reaction_names: self.reaction_names.clone(),
            details_tab: self.details_tab,
            forwarding: self.forwarding.clone(),
            gathering: self.gathering.clone(),
            tags: self.tags.clone(),
            managing: self.shown_settings(),
            collapsed: self.collapsed.iter().cloned().collect(),
            revealed: self.revealed.clone(),
            polling: self.polling.clone(),
            playing: self.playing(),
            viewing: self.viewing(),
            screen: self.phone.bridge().screen(),
            read_to: self.reading.read_to.clone(),
            is_away: self.reading.is_away,
            is_past_new: self.reading.is_past_new,
            in_view: self.reading.in_view.clone(),
            suggested: suggest::suggested(&self.draft, snapshot, &self.commands),
            picker: self
                .is_picking()
                .then(|| self.picking.shown(&self.server_stickers())),
            channel_menu: self
                .held_channel
                .as_ref()
                .filter(|_| {
                    self.route()
                        .is_some_and(|route| route.starts_with("channel."))
                })
                .map(|channel| self.menu_of(channel)),
            invited: self.invited.clone(),
            invite_query: self.invite_query.clone(),
            favorites: self.favorites.clone(),
            unfollowed: self.unfollowed.iter().cloned().collect(),
            browse_query: self.browse_query.clone(),
            status_text: self.status_text.clone(),
            status_draft: self.status_draft.clone(),
            own_name: self.own_name.clone(),
            name_draft: self.name_draft.clone(),
            server_muted: self.server_muted,
            voice_mode: self.voice_mode.clone(),
            call: self.calling(),
            incoming: self.incoming(),
            bot_form: self.bot_form.clone(),
            choice: self
                .menu_choice()
                .or_else(|| self.reordering.clone())
                .or_else(|| self.photos.as_ref().map(Photos::choice))
                .or_else(|| {
                    self.asking.map(|question| {
                        question.choice(
                            snapshot,
                            &self.settings_shown(),
                            question.kept(&self.answers),
                        )
                    })
                }),
            answers: self.shown_answers(snapshot),
            clear_after: self.clear_after,
            server_profile: self.route_before(pages::CHOOSE_PROFILE)
                == Some(pages::SERVER_PROFILE_PAGE),
            event: self.event.clone(),
            listed: self.listed(),
            saved: self.saved.clone(),
            request: self.request.clone(),
            search: Some(self.search.clone()),
            order: match self.controls.chosen(SORTING) {
                Some("Date Posted") => Order::Posted,
                _ => Order::Active,
            },
            form: Some(self.form.clone()),
            renaming: self.renaming.clone(),
            friend_query: self.friend_query.clone(),
            person: self.person.clone().or_else(|| {
                (self.route() == Some(pages::MENU))
                    .then(|| self.pressed_author())
                    .flatten()
            }),
            hides_role_mentions: self.controls.is_off("inbox.filter.roles"),
            hides_indirect_mentions: self.controls.is_off("inbox.filter.indirect"),
            pressed: self.pressed.clone(),
            channel: self.channel.clone(),
            now_ms: self.now_ms as i64,
            zone: self.zone.clone(),
            ..View::default()
        }
    }

    fn grow_picker(&mut self) {
        let is_growing = self.is_picking() && {
            let picker = self.picking.shown(&self.server_stickers());
            picker.rows < picker.all_rows()
        };

        if is_growing {
            self.picking.grow();
            self.stale = true;
        }
    }

    fn is_picking(&self) -> bool {
        self.route().is_some_and(|route| route.starts_with(PICKER))
    }

    fn server_stickers(&self) -> Vec<(String, String, Vec<Value>)> {
        self.client
            .guilds
            .iter()
            .map(|(id, guild)| {
                (
                    id.clone(),
                    guild.properties["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    guild.stickers.clone(),
                )
            })
            .collect()
    }

    fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.client.snapshot();

        if self.route() == Some(CHANNELS) {
            return snapshot;
        }

        snapshot.channels.retain(|channel| {
            channel
                .parent
                .as_ref()
                .is_none_or(|parent| !self.collapsed.contains(parent))
                || channel.id == self.channel
        });

        snapshot
    }

    fn draw(&mut self) {
        self.stale = false;

        let Some(stop) = self.stack.last().copied() else {
            return;
        };

        let snapshot = self.snapshot();
        let view = self.view(&snapshot);
        let snapshot = (stop.screen.capture != OPENED).then_some(snapshot);
        wire_set_current_channel(self.channel.parse().unwrap_or_default());

        if let Some(Drawn { tree, names, rows }) = self.library.screen(
            stop.screen.capture,
            stop.screen.cut,
            snapshot.as_ref().map(|snapshot| (snapshot, &view)),
        ) {
            self.reading.rows = rows;

            let captured = if stop.screen.capture == ANDROID_CAPTURE {
                dress::ANDROID
            } else {
                dress::IPHONE
            };

            let phone = &mut self.phone;

            if let Some(line) = self
                .busy
                .draw(self.now_ms, || phone.show(&tree, names, captured))
            {
                self.effects
                    .push(json!({ "kind": "simulated", "line": line }));
            }
        }
    }

    fn built_frame(&mut self) -> Option<Frame> {
        let stop = self.stack.last().copied()?;
        let mut tree = self.phone.tree()?;
        rest::settle(stop.screen.capture, &mut tree);

        if stop.screen.route.starts_with(PICKER) {
            rest::raise_picker(&mut tree, self.picking.is_tall);
        } else if self.keyboard_height > 0.0 {
            rest::raise_keyboard(&mut tree, self.keyboard_height);
        }

        self.pictures.lend(&self.server.uploads);
        self.pictures.resolve(&mut tree);

        self.controls.draw(&mut tree);

        if matches!(stop.screen.route, NOTIFICATIONS | MUTE)
            && let Some(channel) = &self.held_channel
        {
            controls::pick_one(&mut tree, "level-", self.notification_level(channel));

            if stop.screen.route == MUTE && self.below() != Some(NOTIFICATIONS) {
                rest::drop_page_sheets(&mut tree);
                rest::shade_under_sheet(&mut tree);
            }
        }

        if stop.screen.route.starts_with("settings.appearance") {
            theme_choice::mark(&mut tree, &self.theme);
        }

        if stop.screen.route.starts_with(SERVER) {
            drawn(&self.settings_shown()).draw(&mut tree);
        }

        if !self.slid.is_empty() {
            show_slid(&mut tree, &self.slid);
        }

        if is_laid_over(stop.screen.route)
            && let Some(under) = &self.under_sheet
            && let Some(laid) = lay_over(under, &tree)
        {
            tree = laid;
        }

        self.pages =
            usize::try_from(astral_core::wire::pages::astral_page_depth()).unwrap_or_default();
        let sheets = own_sheets(&tree);
        let page = (stop.id * PAGES_PER_STOP + self.pages as u64) * SHEETS_PER_PAGE + sheets as u64;
        let mut taps = Vec::new();
        let mut holds = Vec::new();
        note_presses(
            stop.screen.route,
            &tree,
            &mut Vec::new(),
            &mut taps,
            &mut holds,
        );

        Some(Frame {
            spoken: spoken(&tree, &taps, &holds),
            tree,
            page,
            depth: self.stack.len() - 1 + self.pages + sheets,
            route: stop.screen.route,
            motion: if sheets > 0 {
                Some(Motion::Sheet)
            } else if self.pages > 0 {
                Some(if self.android {
                    Motion::Step
                } else {
                    Motion::Push
                })
            } else {
                stop.screen.motion
            },
            taps,
            holds,
            activity: astral_core::lua::host::activity::latest(),
        })
    }

    /// Stops building pictures of the screen, for a phone that only tries things.
    pub fn set_unseen(&mut self, unseen: bool) {
        self.unseen = unseen;
    }

    fn keep_frame(&mut self) {
        if self.unseen {
            return;
        }

        let Some(frame) = self.built_frame() else {
            return;
        };

        if self
            .frames
            .last()
            .is_some_and(|last| last.page == frame.page)
        {
            self.frames.pop();
        }

        self.frames.push(frame);
        self.journal.drawn();
    }

    /// Keeps what leaves the phone for Discord from now on, or stops doing so.
    pub fn count_requests(&mut self, outbox: Option<Outbox>) {
        self.outbox = outbox;
    }

    pub fn take_sent(&mut self) -> Vec<Sent> {
        self.outbox
            .as_mut()
            .map(|outbox| std::mem::take(&mut outbox.sent))
            .unwrap_or_default()
    }

    fn note_sent(&mut self, method: &str, path: &str, body: &Value) {
        if let Some(outbox) = &mut self.outbox {
            outbox.sent.push(Sent::new(method, path, body.clone()));
        }
    }

    /// Stops drawing until it is lifted, as on a phone in a pocket.
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        self.stale = true;
    }

    /// How long after midnight it is on the phone's clock.
    pub fn since_midnight_ms(&self) -> f64 {
        (self.now_ms + self.zone.offset_ms(self.now_ms as i64) as f64).rem_euclid(DAY_MS)
    }

    /// Others who wrote something since the last call.
    pub fn take_writers(&mut self) -> Vec<Writer> {
        std::mem::take(&mut self.writers)
    }

    /// The person who holds the phone.
    pub fn owner(&self) -> &str {
        &self.client.me
    }

    /// Starts to follow what moves on the screen by itself.
    pub fn expect_rest(&mut self) {
        self.resting = Some(Watch::new());
        self.watch_movement();
    }

    /// Lets people write the unread messages that `catch_up` measures, and has the chat hold all of them.
    pub fn fall_behind(&mut self) -> Result<(), String> {
        let facts = self.facts();
        let people: Vec<&Value> = facts["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|person| person["bot"] == false && person["id"] != facts["me"])
            .map(|person| &person["id"])
            .collect();

        for (author, content) in catch_up::unread(people.len()) {
            self.act_as(&json!({ "kind": "message", "user": people[author], "content": content }))?;
        }

        self.reading.in_view = InView::Unknown;
        self.stale = true;

        Ok(())
    }

    /// The things on the open screen that an addon gives colours nobody can tell apart.
    pub fn look_alike(&self) -> Vec<LookAlike> {
        self.phone
            .tree()
            .map(|screen| look_alike::find(&screen, &|node| self.phone.drawn_by_discord(node)))
            .unwrap_or_default()
    }

    /// How many swipes the open chat takes with the addons and without them.
    pub fn catch_up(&mut self) -> Option<CatchUp> {
        let screen = self.phone.tree()?;
        let plain = self.phone.screen_by_discord()?;
        let (width, height) = self.phone.bridge().screen();

        catch_up::compare(&screen, &plain, width, height)
    }

    /// What kept moving since `expect_rest`.
    pub fn end_rest(&mut self) -> Option<Movements> {
        self.resting.take().map(Watch::finish)
    }

    fn watch_movement(&mut self) {
        let Some(watch) = &mut self.resting else {
            return;
        };

        if let Some(tree) = self.phone.tree() {
            watch.look(&tree, self.now_ms, |node| {
                self.phone
                    .drawn_by_discord(node)
                    .and_then(|props| props.as_object().cloned())
                    .unwrap_or_default()
            });
        }
    }

    pub fn open(&mut self, route: &str) -> bool {
        let Some(screen) = routes::find(route, self.android) else {
            return false;
        };

        if route == pages::EVENT {
            self.event = None;
        }

        self.open_screen(screen);

        true
    }

    pub fn visit(&mut self, route: &str) -> bool {
        if channel_link(route).is_some() {
            self.follow_link(json!({ "kind": "open", "url": route }));
            return true;
        }

        let Some(screen) = routes::find(route, self.android) else {
            return false;
        };

        while app::page_open() && app::back() {}
        let base = self
            .stack
            .iter()
            .take_while(|stop| matches!(stop.screen.route, ROOT | CHAT | FORUM | POST))
            .count();
        self.stack.truncate(base);

        if self
            .stack
            .last()
            .is_some_and(|stop| stop.screen.route == route)
        {
            self.draw();
            self.keep_frame();
        } else if route == ROOT && base > 0 {
            self.stack.truncate(1);
            self.draw();
            self.keep_frame();
        } else {
            self.open_screen(screen);
        }

        true
    }

    /// Opens the settings page of an addon from Discord's settings.
    pub(crate) fn open_settings_of(&mut self, plugin: &str) {
        self.visit(SETTINGS);
        navigator::open_routes(&[settings_route_of(plugin)]);
        self.phone.settle();
    }

    pub fn go_to(&mut self, target: &str) -> Result<(), String> {
        self.note(Some(Cause::Open {
            route: target.to_owned(),
        }));
        let words: Vec<&str> = target.split_whitespace().collect();

        match words.as_slice() {
            [TEST_CHANNEL] => self.visit_channel(None),
            ["channel", _, channel] => self.visit_channel(Some(channel)),
            ["settings", page] => {
                self.visit(SETTINGS);
                let wanted = format!("{SETTINGS_PAGE}{page}");
                let row = self
                    .phone
                    .tree()
                    .and_then(|tree| node_id(find(&tree, &|node| routes::id_of(node) == wanted)?))
                    .ok_or_else(|| format!("settings has no page {page}"))?;

                if self.touch(&[row], Touch::Tap) {
                    Ok(())
                } else {
                    Err(format!("{wanted} does nothing"))
                }
            }
            [route] if self.visit(route) => Ok(()),
            _ => Err(format!("the simulated phone cannot open {target}")),
        }
    }

    fn visit_channel(&mut self, channel: Option<&str>) -> Result<(), String> {
        if let Some(channel) = channel {
            if !self.client.channels.contains_key(channel) {
                return Err(format!("{channel} is not on the simulated Discord"));
            }

            channel.clone_into(&mut self.channel);
        }

        self.visit(ROOT);
        self.open_place();
        self.begin_reading();

        Ok(())
    }

    pub fn open_captured(&mut self, cut: usize) {
        self.open_screen(Screen {
            route: "capture",
            capture: OPENED,
            cut,
            motion: None,
        });
    }

    fn load(&mut self, wanted: Wanted) {
        self.wanted = Some(wanted);
        self.effects
            .push(json!({ "kind": "load", "name": wanted.capture() }));
    }

    fn open_screen(&mut self, screen: Screen) {
        self.load_page(screen.route);
        self.show_screen(screen);
    }

    fn show_screen(&mut self, screen: Screen) {
        if !self.library.has(screen.capture) {
            self.load(Wanted::Opened(screen));
            return;
        }

        if self.held_channel.is_none() && screen.route.starts_with("channel.") {
            self.held_channel = self.channel_for(screen.route);
        }

        self.under_sheet = if is_laid_over(screen.route) {
            self.built_frame()
                .filter(|frame| screen.route != CLEAR || frame.route == STATUS)
                .map(|frame| frame.tree)
        } else {
            None
        };

        while app::page_open() && app::back() {}
        self.stops += 1;

        let stop = Stop {
            id: self.stops,
            screen,
        };

        if screen.motion.is_none() {
            self.stack.clear();
        }

        self.stack.push(stop);
        self.draw();
        self.keep_frame();
    }

    fn channel_for(&self, route: &str) -> Option<String> {
        match route {
            "channel.menu.category" => self.parent(),
            "channel.menu.direct" => self
                .client
                .snapshot()
                .directs
                .first()
                .map(|direct| direct.channel.id.clone()),
            "channel.menu.server" | "channel.menu.server.away" => Some(SERVER_ID.to_owned()),
            _ => Some(self.channel.clone()),
        }
    }

    fn below(&self) -> Option<&'static str> {
        self.stack.iter().rev().nth(1).map(|stop| stop.screen.route)
    }

    pub fn back(&mut self) -> bool {
        if app::page_open() {
            let went = app::back();
            self.phone.settle();
            return went;
        }

        if self.stack.len() < 2 {
            return false;
        }

        let left = self.stack.pop();

        if left
            .is_some_and(|stop| matches!(stop.screen.route, OVERVIEW | CHANNEL | ROLE | MODERATION))
        {
            self.managing.changes.clear();
        }

        if left.is_some_and(|stop| matches!(stop.screen.route, CHOICE | SHORT_CHOICE)) {
            self.forget_bots();
            self.photos = None;
        }

        if left.is_some_and(|stop| stop.screen.route == VIEWER) {
            self.viewing = None;
        }

        self.managing.query.clear();
        let in_place = matches!(self.route(), Some(CHAT | FORUM));

        if left.is_some_and(|stop| matches!(stop.screen.route, POST | CHAT))
            && in_place
            && let Some(parent) = self.parent()
        {
            self.channel = parent;
            self.forget_writing();
        }

        self.keep_loaded();
        self.draw();
        self.keep_frame();

        true
    }

    fn route(&self) -> Option<&'static str> {
        self.stack.last().map(|stop| stop.screen.route)
    }

    fn forget_writing(&mut self) {
        self.draft.clear();
        self.replying = None;
        self.editing = None;
    }

    fn close_menu(&mut self) {
        if self.route() == Some("menu") {
            self.back();
        }

        if self.route() == Some(VIEWER) {
            self.back();
        }
    }

    /// The node of the page's own tree behind one on the screen, where a sheet lies over another page.
    fn recorded(&self, node: i32) -> i32 {
        if self.route().is_some_and(is_laid_over) {
            recorded_id(node)
        } else {
            node
        }
    }

    pub fn touch(&mut self, nodes: &[i32], touch: Touch) -> bool {
        let Some(tree) = self.phone.tree() else {
            return false;
        };

        let event = match touch {
            Touch::Tap => "press",
            Touch::Hold => "longPress",
        };

        let nodes = if self.route().is_some_and(is_laid_over) {
            on_sheet(nodes)
        } else {
            nodes.to_vec()
        };

        let mut dead = None;

        if let Some(menu) = find(&tree, &is_popover)
            && !nodes.iter().any(|id| {
                let id = self.recorded(*id);
                find(menu, &|node| node["id"] == i64::from(id)).is_some()
            })
        {
            return self.back();
        }

        for id in nodes {
            let id = self.recorded(id);
            let mut above = Vec::new();

            let Some(node) = locate(&tree, i64::from(id), &mut above) else {
                continue;
            };

            above.reverse();

            let pressed = Pressed {
                node,
                above: &above,
            };

            if dead.is_none() && routes::looks_pressable(node, event) {
                dead = Some(name_of(&pressed));
            }

            let deed = (touch == Touch::Tap)
                .then(|| {
                    deed(
                        self.route().unwrap_or_default(),
                        &pressed,
                        &self.settings_shown(),
                    )
                })
                .flatten();
            let act = routes::act(&pressed, touch);
            let errand = (touch == Touch::Tap)
                .then(|| errand(self.route().unwrap_or_default(), &pressed))
                .flatten();

            if deed.is_none() && act.is_none() && errand.is_none() && !routes::listens(node, event)
            {
                continue;
            }

            if touch == Touch::Hold {
                self.touch_row(&pressed);
            }

            if self.deliver_press(id, event) {
                return true;
            }

            if let Some(errand) = errand {
                self.run(errand);
                return true;
            }

            if let Some(deed) = deed {
                self.manage(deed);
                return true;
            }

            if let Some(act) = act {
                self.perform(act, node);
                return true;
            }
        }

        let is_dead = dead.is_some();
        self.effects
            .extend(dead.map(|name| json!({ "kind": "unsimulated", "name": name })));

        is_dead
    }

    pub fn tap_link(&mut self, id: i32, link: &str, shown: &str) -> bool {
        if self
            .phone
            .event(id, "linkPress", &Payload::Text(link.to_owned()))
            .is_some_and(|outcome| outcome.handled)
        {
            return true;
        }

        let Some(tree) = self.phone.tree() else {
            return false;
        };

        let mut above = Vec::new();

        let Some(node) = locate(&tree, i64::from(id), &mut above) else {
            return false;
        };

        above.reverse();
        let message = routes::message_row(&Pressed {
            node,
            above: &above,
        })
        .and_then(|row| row["props"]["key"].as_str())
        .and_then(|key| self.message_anywhere(key));
        let found = message.and_then(|message| {
            let snapshot = self.client.snapshot();
            astral_mirror::link(&snapshot, &self.view(&snapshot), &message, shown)
                .map(|link| (message.id, link))
        });

        match found {
            Some((message, link)) => self.follow_text(message, link, node),
            None => self.unsimulated(shown.trim()),
        }

        true
    }

    fn message_anywhere(&self, id: &str) -> Option<Message> {
        self.client
            .message(&self.channel, id)
            .or_else(|| {
                self.client
                    .messages
                    .keys()
                    .find_map(|channel| self.client.message(channel, id))
            })
            .map(|message| self.client.shown_message(message))
    }

    fn follow_text(&mut self, message: String, link: Link, node: &Value) {
        match link {
            Link::Url(url) => self.follow_link(json!({ "kind": "open", "url": url })),
            Link::Person(person) => self.open_profile(person),
            Link::Channel(channel) => self.open_channel(&channel, node),
            Link::Spoiler => self.uncover(message),
            Link::Everyone => {}
            Link::Role(role) => self.unsimulated(&format!("members of the role {role}")),
            Link::Emoji(emoji) => self.unsimulated(&format!("details of {emoji}")),
        }
    }

    fn uncover(&mut self, covered: String) {
        self.revealed.insert(covered);
        self.draw();
    }

    fn reveal_latest(&mut self) {
        let latest = self
            .client
            .messages
            .get(&self.channel)
            .and_then(|messages| messages.values().next_back())
            .and_then(|message| message["id"].as_str())
            .map(str::to_owned);

        if self.reading.show_newest() {
            self.draw();
            self.keep_frame();
        }

        self.effects
            .extend(latest.map(|message| json!({ "kind": "reveal", "message": message })));
    }

    fn unsimulated(&mut self, name: &str) {
        self.effects
            .push(json!({ "kind": "unsimulated", "name": name }));
    }

    fn touch_row(&mut self, pressed: &Pressed<'_>) {
        if let Some((list, place)) = place_in_list(pressed.node, pressed.above) {
            self.phone.event(list, "rowPressDown", &Payload::Row(place));
        }
    }

    pub fn press_row(&mut self, nodes: &[i32], twice: bool) -> bool {
        let Some(tree) = self.phone.tree() else {
            return false;
        };

        let row = nodes.iter().find_map(|id| {
            let mut above = Vec::new();
            let node = locate(&tree, i64::from(*id), &mut above)?;
            above.reverse();
            place_in_list(node, &above)
        });
        let event = if twice { "rowDoubleTap" } else { "rowPress" };

        row.is_some_and(|(list, place)| {
            self.phone
                .event(list, event, &Payload::Row(place))
                .is_some_and(|outcome| outcome.handled)
        })
    }

    fn deliver_press(&mut self, node: i32, event: &str) -> bool {
        let Some(outcome) = self.phone.event(node, event, &Payload::Empty) else {
            return false;
        };

        if let Some(text) = outcome.composed {
            self.draft = text;
        }

        if outcome.close_menu {
            self.close_menu();
        }

        outcome.handled
    }

    pub fn dismiss(&mut self, node: i32) {
        let handled = self
            .phone
            .event(node, "dismiss", &Payload::Empty)
            .is_some_and(|outcome| outcome.handled);

        if !handled {
            self.back();
        }
    }

    pub fn event(&mut self, node: i32, event: &str, payload: &Payload) -> bool {
        self.phone
            .event(node, event, payload)
            .is_some_and(|outcome| outcome.handled)
    }

    fn grip(&mut self, node: i32) -> Option<(i64, Value)> {
        let tree = self.phone.tree()?;

        if let Some(found) = locate(&tree, i64::from(node), &mut Vec::new()) {
            self.gripped = Some((node, routes::id_of(found).to_owned()));
            return Some((i64::from(node), found["props"]["value"].clone()));
        }

        let (_, name) = self
            .gripped
            .as_ref()
            .filter(|(gripped, name)| *gripped == node && !name.is_empty())?;
        let found = find(&tree, &|other| routes::id_of(other) == name)?;

        Some((found["id"].as_i64()?, found["props"]["value"].clone()))
    }

    pub fn slide(&mut self, node: i32, value: f64) -> bool {
        let Some((id, from)) = self.grip(node) else {
            return false;
        };

        let node = i32::try_from(id).unwrap_or(node);

        self.slid.insert(id, Slid { from, to: value });

        if self.route() == Some(CHANNEL)
            && let Some(cooldown) = COOLDOWNS.get(value as usize)
        {
            self.change_setting("rate_limit_per_user", json!(cooldown));
        }

        self.keep_frame();
        self.event(node, "change", &Payload::Number(value))
    }

    pub fn type_into(&mut self, node: i32, text: &str) {
        let node = self.recorded(node);
        let mut composer = false;
        let mut searching = false;
        let mut friends = false;
        let mut field = String::new();
        let mut limit = None;

        if let Some(tree) = self.phone.tree() {
            let mut above = Vec::new();

            if let Some(found) = locate(&tree, i64::from(node), &mut above) {
                limit = found["props"]["maxLength"].as_i64();
                routes::id_of(found).clone_into(&mut field);
                composer = field == COMPOSER;
                friends = above
                    .iter()
                    .any(|node| routes::id_of(node) == "friends.root");
                searching = above
                    .iter()
                    .any(|node| routes::id_of(node) == "search-screen");
            }
        }

        let label = self.phone.tree().and_then(|tree| {
            let found = locate(&tree, i64::from(node), &mut Vec::new())?;

            found["props"]["accessibilityLabel"]
                .as_str()
                .map(str::to_owned)
        });
        self.typed += 1;
        let handled = self
            .phone
            .event(
                node,
                "changeText",
                &Payload::Typed(text.to_owned(), self.typed),
            )
            .is_some_and(|outcome| outcome.handled);

        let wanted = pages::field(
            self.route().unwrap_or_default(),
            label.as_deref().unwrap_or_default(),
        );

        if let Some(wanted) = wanted.filter(|_| !handled) {
            self.write_page(wanted, text);
        } else if !handled && self.route().is_some_and(|route| route.starts_with(SERVER)) {
            self.write_setting(&label.unwrap_or_default(), text);
        } else if !handled {
            self.fill_in(&field, text);
        }

        if !handled && self.route() == Some("invite") {
            text.clone_into(&mut self.invite_query);
            self.stale = true;
        }

        if !handled && self.route() == Some("friends.username") {
            let written = if limit == Some(FRIEND_NOTE_LIMIT) {
                &mut self.request.message
            } else {
                &mut self.request.title
            };

            text.clone_into(written);
            self.stale = true;
        }

        if searching && !handled {
            self.search_for(text);
        }

        if field == "expression.search" && !handled {
            if matches!(self.route(), Some(GIFS | FOUND_GIFS)) {
                self.search_gifs(text);
            } else {
                self.picking.search(text);
                self.stale = true;
            }
        }

        if friends && !handled {
            self.friend_query = Some(text.to_owned());
            self.stale = true;
        }

        if !handled && matches!(self.route(), Some(NEW_MESSAGE | NEW_GROUP)) {
            text.clone_into(&mut self.gathering.query);
            self.stale = true;
        }

        if composer && !handled && self.route() == Some(NEW_THREAD) {
            text.clone_into(&mut self.form.message);
            self.stale = true;
        } else if composer && !handled {
            if self.draft.is_empty() && !text.is_empty() {
                self.discord_request(
                    "POST",
                    &format!("/channels/{}/typing", self.channel),
                    &Value::Null,
                );
            }

            self.write(text);
        }
    }

    fn fill_in(&mut self, field: &str, text: &str) {
        match field {
            "post-title" => text.clone_into(&mut self.form.title),
            "post-message" => text.clone_into(&mut self.form.message),
            "channel.settings.name" => self.renaming = Some(text.to_owned()),
            "thread.name" => text.clone_into(&mut self.form.title),
            "share.search" => text.clone_into(&mut self.forwarding.query),
            "share-message" => text.clone_into(&mut self.forwarding.note),
            _ => {
                self.fill_bot_form(field, text);
                return;
            }
        }

        self.stale = true;
    }

    fn publish(&mut self) {
        let forum = self.channel.clone();
        let body = json!({ "name": self.form.title, "auto_archive_duration": 4320, "message": { "content": self.form.message } });

        self.request_then(
            "POST",
            &format!("/channels/{forum}/threads"),
            &body,
            move |simulator, answer| simulator.published(&forum, answer),
        );
    }

    fn published(&mut self, forum: &str, answer: Option<HttpResponse>) {
        let Some(opened) = body_when_done(answer) else {
            return;
        };

        if self.channel != forum {
            return;
        }

        self.form = Form::default();
        self.back();

        if let Some(id) = opened["id"].as_str() {
            self.channel = id.to_owned();
            self.open(POST);
        }
    }

    fn shown_answers(&self, snapshot: &Snapshot) -> Vec<(String, String)> {
        let route = self.route().unwrap_or_default();
        let mut answers = choices::answers(route, snapshot, &self.settings_shown());
        answers.extend(
            self.answers
                .iter()
                .map(|(control, shown)| ((*control).to_owned(), shown.clone())),
        );

        if route == pages::STATUS && self.clear_after + 1 < CLEAR_AFTER.len() {
            let clock = Clock {
                now_ms: self.now_ms as i64,
                zone: &self.zone,
            };

            answers.push((
                pages::CLEAR_ROW.to_owned(),
                clear_name(&clock, self.clear_after),
            ));
        }

        answers
    }

    fn route_before(&self, route: &str) -> Option<&'static str> {
        let place = self
            .stack
            .iter()
            .rposition(|stop| stop.screen.route == route)?;

        Some(self.stack.get(place.checked_sub(1)?)?.screen.route)
    }

    fn answer(&mut self, picked: &str) {
        if self.answer_bot(picked) {
            return;
        }

        if let Some(photos) = self.photos.take() {
            self.answer_photos(photos, picked);
            return;
        }

        if self.reordering.take().is_some() {
            self.back();

            if let Some(entry) = self.listed_asked.take() {
                self.act_on_listed(&entry, picked);
            }

            return;
        }

        let Some(question) = self.asking.take() else {
            return;
        };

        self.back();

        match question.outcome(picked) {
            Outcome::Setting(field, value) => {
                self.change_setting(field, value);

                if self.route() == Some(COMMUNITY) {
                    self.save_settings();
                }
            }
            Outcome::Kept(control, shown) => {
                self.answers.insert(control, shown);
            }
        }
    }

    fn act_on_profile(&mut self, row: MenuRow) {
        let person = self.person.clone().or_else(|| self.pressed_author());
        self.back();

        let Some(person) = person else {
            return;
        };

        let path = format!("/users/@me/relationships/{person}");

        match row {
            MenuRow::Link => self.copy(&format!("https://discord.com/users/{person}")),
            MenuRow::Info => {
                let user = self.client.users.get(&person).cloned().unwrap_or_default();
                self.copy(&user.to_string());
            }
            MenuRow::Ignore => {
                self.discord_request("PUT", &format!("{path}/ignore"), &Value::Null);
            }
            MenuRow::Block => {
                self.discord_request("PUT", &path, &json!({ "type": BLOCKED }));
            }
        }
    }

    fn write_page(&mut self, field: Field, text: &str) {
        match field {
            Field::Browse => text.clone_into(&mut self.browse_query),
            Field::Status => self.status_draft = Some(text.to_owned()),
            Field::Name => self.name_draft = Some(text.to_owned()),
            Field::EventName => text.clone_into(&mut self.event_draft().name),
            Field::EventPlace => text.clone_into(&mut self.event_draft().location),
            Field::EventAbout => text.clone_into(&mut self.event_draft().about),
        }

        self.stale = true;
    }

    fn follow(&mut self, channels: &[String], on: bool) {
        for channel in channels {
            if on {
                self.unfollowed.remove(channel);
            } else {
                self.unfollowed.insert(channel.clone());
            }
        }
    }

    fn show_status(&mut self, text: String) {
        let me = self.server.me.clone();

        let activities = if text.is_empty() {
            json!([])
        } else {
            json!([{ "type": CUSTOM_STATUS, "name": "Custom Status", "id": "custom", "state": text }])
        };

        let status = self.client.snapshot().status(astral_mirror::ME).to_owned();
        self.server.set_presence(&me, &status, &activities);
        self.sync();
        self.status_text = text;
        self.status_draft = None;

        if self.route() == Some(pages::STATUS) {
            self.back();
        }
    }

    fn run(&mut self, errand: Errand) {
        match errand {
            Errand::Follow(channel) => {
                let on = self.unfollowed.contains(&channel);
                self.follow(&[channel], on);
            }
            Errand::FollowCategory(category) => {
                let held: Vec<String> = self
                    .client
                    .snapshot()
                    .channels
                    .iter()
                    .filter(|channel| channel.parent.as_deref() == Some(category.as_str()))
                    .map(|channel| channel.id.clone())
                    .collect();
                let on = held.iter().any(|channel| self.unfollowed.contains(channel));
                self.follow(&held, on);
            }
            Errand::SaveStatus => {
                let text = self
                    .status_draft
                    .take()
                    .unwrap_or_else(|| self.status_text.clone());
                self.show_status(text.trim().to_owned());
            }
            Errand::ClearStatusText => self.status_draft = Some(String::new()),
            Errand::DeleteStatus => self.show_status(String::new()),
            Errand::SaveProfile => {
                if let Some(name) = self
                    .name_draft
                    .take()
                    .filter(|name| !name.trim().is_empty())
                {
                    self.discord_request(
                        "PATCH",
                        "/users/@me",
                        &json!({ "global_name": name.trim() }),
                    );
                    self.own_name = Some(name.trim().to_owned());
                }

                self.back();
            }
            Errand::OpenHas => {
                self.back();
                self.open(pages::HAS);
            }
            Errand::FilterBy(filter) => {
                self.back();

                let filter = if filter.ends_with(':') {
                    filter.to_owned()
                } else {
                    format!("has:{filter}")
                };

                let query = format!("{} {filter}", self.search.query);
                self.search_for(query.trim());
            }
            Errand::Color(color) => self.role_color = Some(color),
            Errand::Visit(page) => {
                self.open(page);
            }
            Errand::Person(person) => self.open_profile(person),
            Errand::Back => {
                self.back();
            }
            Errand::VoiceMode(mode) => {
                self.voice_mode = Some(mode);
                self.back();
            }
            Errand::MuteServer => {
                self.server_muted = !self.server_muted;
                self.discord_request(
                    "PATCH",
                    &format!("/users/@me/guilds/{SERVER_ID}/settings"),
                    &json!({ "muted": self.server_muted }),
                );
            }
            Errand::Ask(question) => {
                self.asking = Some(question);
                self.open(question.page());
            }
            Errand::Answer(picked) => self.answer(&picked),
            Errand::Reorder(choice) => {
                self.listed_asked = None;
                self.reordering = Some(*choice);
                self.open(CHOICE);
            }
            Errand::ClearAfter(place) => self.clear_after = place,
            Errand::ChooseProfile(server) => {
                self.back();
                self.swap(if server {
                    pages::SERVER_PROFILE_PAGE
                } else {
                    pages::PROFILE
                });
            }
            Errand::MoveTo(category) => {
                self.back();
                self.change_setting("parent_id", json!(category));
            }
            Errand::AuditAction(action) => {
                self.back();
                self.back();
                self.answers.insert(pages::AUDIT_CHIP, action);
            }
            Errand::Event(step) => self.plan_event(&step),
            Errand::Listed(entry) => self.press_listed(&entry),
            Errand::AddWebhook => self.add_webhook(),
            Errand::AddExpression(shelf) => self.ask_expression(shelf),
            Errand::RemoveReaction => self.remove_reaction(),
            Errand::CopyText(text) => self.copy(text),
            Errand::Link(url) => self.effects.push(json!({ "kind": "open", "url": url })),
            Errand::Tooltip(text) => self
                .effects
                .push(json!({ "kind": "tooltip", "text": text })),
            Errand::Confirm(confirm) => self.confirm(confirm),
            Errand::ParentChannel => {
                if let Some(parent) = self.parent() {
                    self.back();
                    self.open_channel(&parent, &Value::Null);
                }
            }
            Errand::DropFilter(filter) => {
                let query = self.search.query.replace(&filter, "");
                self.search_for(&query.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            Errand::ProfileMenu(row) => self.act_on_profile(row),
            Errand::ResetSorting => self.controls.choose(SORTING, SORTING),
            Errand::SaveColor => {
                self.back();

                if let Some(color) = self.role_color.take() {
                    self.change_setting("color", json!(color));
                }
            }
            Errand::ResetColor => {
                self.back();
                self.role_color = None;
                self.change_setting("color", json!(0));
            }
        }

        self.stale = true;
    }

    fn server_name(&self) -> String {
        self.client
            .guilds
            .get(SERVER_ID)
            .and_then(|guild| guild.properties["name"].as_str())
            .unwrap_or_default()
            .to_owned()
    }

    fn managed_channel_name(&self) -> String {
        self.client
            .channels
            .get(&self.managing.channel)
            .and_then(|channel| channel["name"].as_str())
            .unwrap_or_default()
            .to_owned()
    }

    fn confirm(&mut self, confirm: Confirm) {
        let (title, message, button) = match confirm {
            Confirm::LeaveServer => {
                let name = self.server_name();
                (
                    format!("Leave '{name}'"),
                    format!(
                        "Are you sure you want to leave {name}? You won't be able to rejoin this server unless you are re-invited."
                    ),
                    "Leave Server",
                )
            }
            Confirm::DeleteChannel => (
                "Delete Channel".to_owned(),
                format!(
                    "Are you sure you want to delete #{}? This cannot be undone.",
                    self.managed_channel_name()
                ),
                "Delete",
            ),
            Confirm::DeleteRule => (
                "Delete Rule".to_owned(),
                "Are you sure you want to delete this rule? This cannot be undone.".to_owned(),
                "Delete",
            ),
            Confirm::DisableCommunity => (
                "Disable Community".to_owned(),
                "Are you sure you want to disable Community? Community features will be turned off for this server.".to_owned(),
                "Disable",
            ),
            Confirm::ClearBrowserData => (
                "Clear Browser Data".to_owned(),
                "This removes the cookies and site data saved by pages opened in Discord.".to_owned(),
                "Clear",
            ),
        };

        self.effects.push(json!({
            "kind": "alert",
            "title": title,
            "message": message,
            "buttons": ["Cancel", button],
        }));
    }

    fn act_on_thread(&mut self, action: &str) {
        let path = format!("/channels/{}", self.channel);
        let thread = self
            .client
            .channels
            .get(&self.channel)
            .cloned()
            .unwrap_or_default();
        let state = &thread["thread_metadata"];

        match action {
            "Follow" | "Following" | "Unfollow Post" => {
                let method = if thread["member"].is_object() {
                    "DELETE"
                } else {
                    "PUT"
                };

                self.discord_request(method, &format!("{path}/thread-members/@me"), &Value::Null);
            }
            "Share Link" | "Copy Link" => {
                let guild = self.client.guild_of(&self.channel).unwrap_or_default();
                self.copy(&format!("{SERVER_LINK}/{guild}/{}", self.channel));
            }
            "Open Post" => {
                let archived = state["archived"] != true;
                self.discord_request("PATCH", &path, &json!({ "archived": archived }));
            }
            "Lock Post" => {
                let locked = state["locked"] != true;
                self.discord_request("PATCH", &path, &json!({ "locked": locked }));
            }
            "Save" => {
                if let Some(name) = self.renaming.take() {
                    self.discord_request("PATCH", &path, &json!({ "name": name }));
                }
            }
            "Delete Post" => {
                let parent = thread["parent_id"].as_str().map(str::to_owned);
                let deleted = self
                    .discord_request("DELETE", &path, &Value::Null)
                    .is_some_and(|answer| answer.status < 300);

                if let Some(parent) = parent.filter(|_| deleted) {
                    self.channel = parent;
                    self.visit(ROOT);
                    self.open(FORUM);
                }
            }
            _ => {}
        }

        self.stale = true;
    }

    fn write(&mut self, text: &str) {
        if suggest::wants_commands(text) && !suggest::wants_commands(&self.draft) {
            self.load_commands();
        }

        text.clone_into(&mut self.draft);
        app::composer_styles(text);
        self.stale = true;
    }

    fn load_commands(&mut self) {
        let place = self.client.guild_of(&self.channel).map_or_else(
            || format!("/channels/{}", self.channel),
            |guild| format!("/guilds/{guild}"),
        );

        self.request_then(
            "GET",
            &format!("{place}/application-command-index"),
            &Value::Null,
            |simulator, answer| {
                if let Some(commands) = body_when_done(answer) {
                    simulator.commands = serde_json::from_value(commands).unwrap_or_default();
                }
            },
        );
    }

    fn suggestion(&mut self, picked: &str, label: &str) {
        let snapshot = self.client.snapshot();

        let written = match picked.split_once(':') {
            Some(("emoji", _)) => Some(suggest::pick_emoji(&self.draft, label)),
            Some(("user", id)) => Some(suggest::pick_person(&self.draft, &snapshot, id)),
            Some(("command", id)) => suggest::pick_command(&self.commands, id),
            _ => None,
        };

        if let Some(written) = written {
            self.draft = written;
            self.effects
                .push(json!({ "kind": "composer", "text": self.draft }));
            self.stale = true;
        }
    }

    fn search_for(&mut self, query: &str) {
        let typed = !query.trim().is_empty();

        if typed == self.search.query.trim().is_empty() {
            self.search.tab = 0;
        }

        query.clone_into(&mut self.search.query);
        self.swap(if typed { SEARCH_RESULTS } else { SEARCH });
    }

    fn swap(&mut self, route: &str) {
        let Some(screen) = routes::find(route, self.android) else {
            return;
        };

        self.load_page(screen.route);
        self.show_swapped(screen);
    }

    fn show_swapped(&mut self, screen: Screen) {
        if !self.library.has(screen.capture) {
            self.load(Wanted::Swapped(screen));
        } else if let Some(stop) = self.stack.last_mut() {
            stop.screen = screen;
            self.draw();
            self.keep_frame();
        }
    }

    pub fn submit(&mut self, node: i32) {
        let handled = self
            .phone
            .event(node, "submit", &Payload::Empty)
            .is_some_and(|outcome| outcome.handled);
        let send = self
            .phone
            .tree()
            .and_then(|tree| node_id(find(&tree, &|node| routes::id_of(node) == "send")?));

        if !handled && let Some(send) = send {
            self.touch(&[send], Touch::Tap);
        }
    }

    /// The newest message in the open channel, by the person who holds the phone or by someone else.
    pub fn newest_message(&self, own: bool) -> Option<String> {
        self.client
            .messages
            .get(&self.channel)?
            .iter()
            .rev()
            .find(|(_, message)| (message["author"]["id"] == self.client.me) == own)
            .map(|(id, _)| id.to_string())
    }

    /// Lets someone from the open channel call, unless nobody else wrote there.
    pub fn let_someone_call(&mut self) -> bool {
        let caller = self.newest_message(false).and_then(|message| {
            let id: u64 = message.parse().ok()?;
            let author = &self.client.messages.get(&self.channel)?.get(&id)?["author"]["id"];

            author.as_str().map(str::to_owned)
        });

        caller.is_some_and(|user| {
            self.act_as(&json!({ "kind": "ring", "user": user }))
                .is_ok()
        })
    }

    pub fn decline_call(&mut self) {
        self.press_call(routes::CallPress::Decline);
    }

    pub fn edit(&mut self, message: &str) {
        self.replying = None;
        self.editing = Some(message.to_owned());
        self.stale = true;
    }

    pub fn reply_to(&mut self, message: &str) {
        self.replying = Some(message.to_owned());
        self.stale = true;
    }

    fn perform(&mut self, act: Act, node: &Value) {
        match act {
            Act::Back => {
                self.back();
            }
            Act::Open(route) => {
                if route == SEARCH {
                    self.search = Search::default();
                }

                if matches!(route, NEW_MESSAGE | NEW_GROUP) {
                    self.gathering = Gathering::default();
                }

                self.renaming = None;
                self.details_tab = 0;
                self.reacting = false;

                if route == PICKER {
                    self.picking.open();
                }

                let is_thread = self
                    .client
                    .channels
                    .get(&self.channel)
                    .is_some_and(astral_world::is_thread);

                self.open(match route {
                    "members" if is_thread => "thread.details",
                    "members" if self.is_direct() => "dm.details",
                    _ => route,
                });
            }
            Act::Swap(route) => self.swap(route),
            Act::Tab(place) => {
                if self.route().is_some_and(|route| route.starts_with(SEARCH)) {
                    self.search.tab = place;
                } else {
                    self.details_tab = place;
                }

                self.stale = true;
            }
            Act::Reactions(message, place) => {
                self.pressed = Some(message);
                self.show_reactors(place);
                self.open(REACTIONS);
            }
            Act::Reactors(place) => self.show_reactors(place),
            Act::AddReaction(message) => {
                self.pressed = Some(message);
                self.act_on_message("add_reaction", node);
            }
            Act::Emoji(emoji) => self.pick_emoji(&emoji),
            Act::EmojiDetails(emoji) => {
                self.picking.hold(named_emoji(&emoji));
                self.open("emoji.details");
            }
            Act::Invite(person) => self.invite(&person),
            Act::Saved(channel, message) => {
                self.visit("home");
                self.channel = channel;
                self.pressed = Some(message);
                self.open_place();
            }
            Act::Mute => {
                let channel = self.channel.clone();
                self.held_channel = Some(channel.clone());

                if self.client.is_muted(&channel) {
                    self.mute(&channel, None);
                } else {
                    self.open(MUTE);
                }
            }
            Act::RequestFriend => self.request_friend(),
            Act::EmojiFavorite => {
                self.back();
                self.picking.flip_favorite();
                self.stale = true;
            }
            Act::Expressions(shows) => self.show_expressions(shows),
            Act::Shelf(shelf) => {
                self.picking.choose(&shelf);
                self.show_shelf(&shelf);
            }
            Act::UnicodeShelves => {
                self.picking.choose_unicode();
                self.show_shelf("people");
            }
            Act::GifSearch(query) => self.search_gifs(&query),
            Act::Gif(picture, height) => self.send_gif(&picture, height),
            Act::Sticker(sticker) => self.send_sticker(&sticker),
            Act::Erase => self.erase(),
            Act::ChannelMenu(channel) => self.open_channel_menu(&channel),
            Act::ChannelAction(action) => self.act_on_channel(&action, node),
            Act::Theme(theme) => {
                self.effects
                    .push(json!({ "kind": "theme", "theme": theme }));
                self.theme = theme;
                self.draw();
                self.keep_frame();
            }
            Act::Control(message, control) => self.press_control(&message, &control),
            Act::Dismiss(message) => self.dismiss_whisper(&message),
            Act::Reveal(message) => self.reveal(&message),
            Act::OpenThread(thread) => self.open_thread(&thread, node),
            Act::Destination(destination) => {
                let picked = &mut self.forwarding.picked;

                if let Some(place) = picked.iter().position(|known| *known == destination) {
                    picked.remove(place);
                } else {
                    picked.push(destination);
                }

                self.stale = true;
            }
            Act::Forward => self.forward(),
            Act::ReplyMention => {
                self.quiet_reply = !self.quiet_reply;
                self.stale = true;
            }
            Act::ClearSearch => self.search_for(""),
            Act::Found(message) => {
                self.pressed = Some(message);
                self.open(SEARCH_PREVIEW);
            }
            Act::Jump => {
                self.open_place();
            }
            Act::Choose(group, name) => {
                self.controls.choose(&group, &name);

                if group == OWN_STATUS {
                    self.set_status(&name);
                }

                self.stale = true;
                self.keep_frame();
            }
            Act::Publish => self.publish(),
            Act::Thread(action) => self.act_on_thread(&action),
            Act::Suggestion(picked, label) => self.suggestion(&picked, &label),
            Act::Flip(switch) => {
                self.controls.flip(&switch);
                self.keep_frame();
            }
            Act::Tick(row) => {
                self.controls.tick(&row);
                self.keep_frame();
            }
            Act::Pick(option) => {
                self.controls.pick(&option);
                self.keep_frame();
            }
            Act::Channel(id) => self.open_channel(&id, node),
            Act::Category(id) => {
                if !self.collapsed.remove(&id) {
                    self.collapsed.insert(id);
                }

                self.stale = true;
            }
            Act::Person(person) => self.open_profile(person),
            Act::Peer => {
                if let Some(peer) = self.peer() {
                    self.open_profile(peer);
                }
            }
            Act::Notice(id) => {
                let place = self
                    .client
                    .messages
                    .iter()
                    .find(|(_, messages)| messages.values().any(|message| message["id"] == id))
                    .map(|(channel, _)| channel.clone());

                match place {
                    Some(channel) => self.open_channel(&channel, node),
                    None => self.open_profile(id),
                }
            }
            Act::AcceptFriend(person) => {
                self.discord_request(
                    "PUT",
                    &format!("/users/@me/relationships/{person}"),
                    &json!({}),
                );
            }
            Act::IgnoreFriend(person) => {
                self.discord_request(
                    "DELETE",
                    &format!("/users/@me/relationships/{person}"),
                    &Value::Null,
                );
            }
            Act::Call(press) => self.press_call(press),
            Act::Greet => {
                let person = self.person.clone().or_else(|| self.pressed_author());

                if let Some(person) = person {
                    self.open_private(&[person], node);
                }
            }
            Act::Gather(person) => {
                let picked = &mut self.gathering.picked;

                if let Some(place) = picked.iter().position(|known| *known == person) {
                    picked.remove(place);
                } else if picked.len() < MAX_GROUP_PICKS {
                    picked.push(person);
                }

                self.gathering.query.clear();
                self.stale = true;
            }
            Act::Tag(tag) => {
                if let Some(place) = self.tags.iter().position(|known| *known == tag) {
                    self.tags.remove(place);
                } else {
                    self.tags.push(tag);
                }

                self.stale = true;
            }
            Act::ClearTags => {
                self.tags.clear();
                self.stale = true;
            }
            Act::CreateGroup => {
                let picked = std::mem::take(&mut self.gathering.picked);

                if !picked.is_empty() {
                    self.open_private(&picked, node);
                }
            }
            Act::Direct(person) => self.open_private(&[person], node),
            Act::Profile(message) => {
                self.person = None;
                self.pressed = Some(message);
                self.open("profile");
            }
            Act::Menu(message) => {
                self.pressed = Some(message);
                self.open("menu");
            }
            Act::Message(action) => self.act_on_message(&action, node),
            Act::React(message, place) => self.toggle_reaction(&message, place),
            Act::Send if self.route() == Some(NEW_THREAD) => self.create_thread(),
            Act::Send => self.send(),
            Act::StopReplying => {
                if self.editing.take().is_some() {
                    self.compose(String::new());
                }

                self.replying = None;
                self.stale = true;
            }
            Act::Photos => {
                photos::list();
                self.photos = Some(Photos::All);
                self.open(CHOICE);
            }
            Act::Type => {
                if node["kind"] != "input" {
                    self.effects
                        .push(json!({ "kind": "composer", "text": self.draft, "focus": true }));
                }
            }
            Act::Link(url) => self.effects.push(json!({ "kind": "open", "url": url })),
            Act::Copy(text) => self
                .effects
                .push(json!({ "kind": "clipboard", "text": text })),
            Act::Myself => self.open_profile(self.client.me.clone()),
            Act::Latest => self.reveal_latest(),
            Act::Uncover(picture) => self.uncover(picture),
            Act::Poll(message, tap) => self.touch_poll(&message, tap),
            Act::Listen(message) => self.listen(&message),
            Act::ViewMedia(source) => self.view_media(&source),
            Act::ViewAvatar => self.view_avatar(),
            Act::TurnViewer(place) => self.turn_viewer(place),
            Act::TouchViewer => self.touch_viewer(),
            Act::MuteViewer => self.mute_viewer(),
            Act::MoreInViewer => {
                self.open("menu");
            }
            Act::FollowMedia(url) => self.follow_link(json!({ "kind": "open", "url": url })),
            Act::Speed => self.change_speed(),
            Act::FirstNew => self.reveal_first_new(),
            Act::Nothing => self.not_simulated(node),
        }
    }

    pub fn controls(&self) -> Vec<(String, bool)> {
        let mut found = Vec::new();

        if let Some(mut tree) = self.phone.tree() {
            rest::uncover(&mut tree);

            if let Some(menu) = find(&tree, &is_popover) {
                tree = menu.clone();
            }

            note_answers(
                self.route().unwrap_or_default(),
                &tree,
                &mut Vec::new(),
                &self.settings_shown(),
                &mut found,
            );
        }

        found
    }

    fn not_simulated(&mut self, node: &Value) {
        self.unsimulated(label_of(node));
    }

    fn is_direct(&self) -> bool {
        self.client
            .channels
            .get(&self.channel)
            .is_some_and(astral_world::is_private)
    }

    fn peer(&self) -> Option<String> {
        self.client.channels.get(&self.channel)?["recipient_ids"][0]
            .as_str()
            .map(str::to_owned)
    }

    fn pressed_author(&self) -> Option<String> {
        self.client
            .message(&self.channel, self.pressed.as_deref()?)
            .map(|message| {
                message["author"]["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
    }

    fn open_profile(&mut self, person: String) {
        self.person = Some(person);
        self.open(PROFILE);
    }

    fn open_private(&mut self, people: &[String], node: &Value) {
        let answer = self.discord_request(
            "POST",
            "/users/@me/channels",
            &json!({ "recipients": people }),
        );
        let opened = answer
            .filter(|answer| answer.status < 300)
            .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok());

        if let Some(id) = opened.as_ref().and_then(|channel| channel["id"].as_str()) {
            self.visit("dms");
            self.open_channel(id, node);
        }
    }

    fn open_channel(&mut self, id: &str, node: &Value) {
        if self
            .client
            .channels
            .get(id)
            .is_some_and(|channel| channel["type"] == VOICE_CHANNEL)
        {
            self.open_call_page(id);
            return;
        }

        if !self.server.messages.contains_key(id) {
            let readable = self.client.channels.get(id).is_some_and(|channel| {
                matches!(
                    channel["type"].as_u64(),
                    Some(0 | 5 | 10 | 11 | 12 | 15 | 1 | 3)
                )
            });

            if !readable {
                self.not_simulated(node);
                return;
            }
        }

        if self.channel != id {
            self.channel = id.to_owned();
            self.forget_writing();
            self.tags.clear();

            if self.route() == Some(ROOT) {
                self.draw();
                self.keep_frame();
            }
        }

        self.open(self.place());
        self.begin_reading();
    }

    fn parent(&self) -> Option<String> {
        self.client.channels.get(&self.channel)?["parent_id"]
            .as_str()
            .map(str::to_owned)
    }

    fn place(&self) -> &'static str {
        let kind = |id: &str| self.client.channels.get(id).map(|channel| &channel["type"]);
        let parent = self
            .client
            .channels
            .get(&self.channel)
            .and_then(|channel| channel["parent_id"].as_str());

        if self.is_direct() {
            DIRECT
        } else if kind(&self.channel).is_some_and(|kind| kind == FORUM_KIND) {
            FORUM
        } else if parent.and_then(kind).is_some_and(|kind| kind == FORUM_KIND) {
            POST
        } else {
            CHAT
        }
    }

    fn open_place(&mut self) {
        let place = self.place();

        if place != POST || self.stack.iter().any(|stop| stop.screen.route == FORUM) {
            self.visit(place);
            return;
        }

        let post = self.channel.clone();

        if let Some(forum) = self.parent() {
            self.channel = forum;
        }

        self.visit(FORUM);
        self.channel = post;
        self.visit(POST);
    }

    fn act_on_message(&mut self, action: &str, node: &Value) {
        if let Some(codes) = action.strip_prefix("quick_reaction:unicode:") {
            self.react(codes);
            self.close_menu();
            return;
        }

        if action == "create_thread" {
            self.start_thread();
            return;
        }

        let Some(message) = self.pressed.clone() else {
            return;
        };

        let path = format!("/channels/{}/messages/{message}", self.channel);
        let pin = format!("/channels/{}/pins/{message}", self.channel);
        let content = self
            .client
            .message(&self.channel, &message)
            .map(|found| found["content"].as_str().unwrap_or_default().to_owned())
            .unwrap_or_default();
        self.close_menu();

        match action {
            "reply" => {
                if self.editing.take().is_some() {
                    self.compose(String::new());
                }

                self.quiet_reply = false;
                self.replying = Some(message);
            }
            "edit" => {
                self.replying = None;
                self.editing = Some(message);
                let shown =
                    suggest::without_mentions(&content, &self.client.snapshot(), &self.client.me);
                self.compose(shown);
            }
            "copy_text" => self.copy(&content),
            "copy_id" => self.copy(&message),
            "copy_link" => {
                let guild = self
                    .client
                    .guild_of(&self.channel)
                    .unwrap_or_else(|| "@me".to_owned());
                self.copy(&format!("{SERVER_LINK}/{guild}/{}/{message}", self.channel));
            }
            "retry" => self.retry(&message),
            "delete" if self.client.unsent(&self.channel, &message).is_some() => {
                self.client.drop_unsent(&self.channel, &message);
            }
            "delete" => {
                self.discord_request("DELETE", &path, &Value::Null);
            }
            "bookmark_save" => self.saved.push((self.channel.clone(), message)),
            "bookmark_remove" => self.saved.retain(|(_, saved)| *saved != message),
            "pin" => {
                self.discord_request("PUT", &pin, &Value::Null);
            }
            "unpin" => {
                self.discord_request("DELETE", &pin, &Value::Null);
            }
            "remove_all_reactions" => {
                self.discord_request("DELETE", &format!("{path}/reactions"), &Value::Null);
            }
            "reactions" => {
                self.show_reactors(0);
                self.open(REACTIONS);
            }
            "add_reaction" => {
                self.picking.open();
                self.open(PICKER);
                self.reacting = true;
            }
            "forward" => {
                self.forwarding = Forwarding::default();
                self.open(FORWARD);
            }
            "view_thread" => self.open_thread(&message, node),
            "mark_unread" => self.mark_unread(&message),
            "send_dm" => {
                if let Some(author) = self.pressed_author() {
                    self.open_private(&[author], node);
                }
            }
            "mention" => {
                if let Some(author) = self.pressed_author() {
                    let shown = self.client.shown_as(&author);
                    let draft = suggest::pick_person(
                        &format!("{}@", self.draft),
                        &self.client.snapshot(),
                        &shown,
                    );
                    self.compose(draft);
                }
            }
            _ => self.not_simulated(node),
        }

        self.stale = true;
    }

    fn compose(&mut self, text: String) {
        self.effects
            .push(json!({ "kind": "composer", "text": text, "focus": !text.is_empty() }));
        self.draft = text;
        self.stale = true;
    }

    fn mark_unread(&mut self, message: &str) {
        let before = self
            .client
            .messages
            .get(&self.channel)
            .into_iter()
            .flat_map(|messages| messages.values())
            .filter_map(|known| known["id"].as_str())
            .take_while(|known| *known != message)
            .last()
            .unwrap_or("0")
            .to_owned();
        self.discord_request(
            "POST",
            &format!("/channels/{}/messages/{before}/ack", self.channel),
            &json!({ "manual": true, "mention_count": 0 }),
        );
        self.reading.leave_unread(before);
    }

    fn react(&mut self, codes: &str) {
        let Some(emoji) = routes::emoji_text(codes) else {
            return;
        };

        self.react_with(&emoji);
    }

    fn react_with(&mut self, emoji: &str) {
        let Some(message) = self.pressed.clone() else {
            return;
        };

        self.discord_request(
            "PUT",
            &format!(
                "/channels/{}/messages/{message}/reactions/{}/@me",
                self.channel,
                escaped(emoji)
            ),
            &Value::Null,
        );
    }

    fn menu_of(&self, id: &str) -> ChannelMenu {
        if let Some(guild) = self.client.guilds.get(id) {
            return ChannelMenu {
                id: id.to_owned(),
                name: guild.properties["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                kind: "server".to_owned(),
                ..ChannelMenu::default()
            };
        }

        let channel = self.client.channels.get(id).cloned().unwrap_or_default();
        let peers = channel["recipients"].as_array().map_or(0, Vec::len);
        let allowed = self.client.permissions(&self.client.me, id);

        let kind = match channel["type"].as_u64() {
            Some(4) => "category",
            Some(1) => "direct",
            Some(3) => "group",
            _ => "text",
        };

        let name = if kind == "direct" {
            channel["recipients"][0]["global_name"]
                .as_str()
                .or_else(|| channel["recipients"][0]["username"].as_str())
        } else {
            channel["name"].as_str()
        };

        ChannelMenu {
            id: id.to_owned(),
            name: name.unwrap_or_default().to_owned(),
            kind: kind.to_owned(),
            in_group: kind == "group" || peers > 1,
            favorite: self.favorites.iter().any(|known| known == id),
            muted: self.client.is_muted(id),
            can_invite: allowed & permissions::CREATE_INVITES != 0,
            can_manage: allowed & permissions::MANAGE_CHANNELS != 0,
        }
    }

    fn open_channel_menu(&mut self, id: &str) {
        self.held_channel = Some(id.to_owned());
        self.open(match self.menu_of(id).kind.as_str() {
            "category" => "channel.menu.category",
            "server" if self.route() == Some("dms") => "channel.menu.server.away",
            "server" => "channel.menu.server",
            "direct" | "group" => "channel.menu.direct",
            _ => "channel.menu",
        });
    }

    fn act_on_channel(&mut self, action: &str, node: &Value) {
        let Some(id) = self.held_channel.clone() else {
            return;
        };

        if let Some(seconds) = action.strip_prefix("mute:") {
            self.back();
            self.mute(&id, seconds.parse().ok());
            return;
        }

        if action.starts_with("level-") {
            self.set_notifications(&id, action);
            return;
        }

        match action {
            "dismiss" => self.leave_channel_menu(),
            "more" => {
                self.leave_channel_menu();
                self.open("server");
            }
            "mute" => {
                self.leave_channel_menu();
                self.open(MUTE);
            }
            "unmute" => {
                self.leave_channel_menu();
                self.mute(&id, None);
            }
            "notifications" => {
                self.leave_channel_menu();
                self.open(NOTIFICATIONS);
            }
            "favorite" => {
                if let Some(place) = self.favorites.iter().position(|known| *known == id) {
                    self.favorites.remove(place);
                } else {
                    self.favorites.push(id);
                }

                self.leave_channel_menu();
            }
            "read" => {
                self.mark_read(&id);
                self.leave_channel_menu();
            }
            "copy_id" => {
                self.copy(&id);
                self.leave_channel_menu();
            }
            "copy_link" => {
                let guild = self
                    .client
                    .guild_of(&id)
                    .unwrap_or_else(|| "@me".to_owned());
                self.copy(&format!("{SERVER_LINK}/{guild}/{id}"));
                self.leave_channel_menu();
            }
            "invite" => {
                self.leave_channel_menu();
                self.open("invite");
            }
            "edit" => {
                self.leave_channel_menu();
                self.managing.channel = id;
                self.managing.changes.clear();
                self.open(CHANNEL);
            }
            "close" => {
                self.leave_channel_menu();
                self.discord_request("DELETE", &format!("/channels/{id}"), &Value::Null);
                self.stale = true;
            }
            "profile" => {
                self.leave_channel_menu();

                if let Some(person) = self
                    .client
                    .channels
                    .get(&id)
                    .and_then(|channel| channel["recipients"][0]["id"].as_str())
                    .map(str::to_owned)
                {
                    self.open_profile(person);
                }
            }
            _ => self.not_simulated(node),
        }
    }

    fn leave_channel_menu(&mut self) {
        if self
            .route()
            .is_some_and(|route| route.starts_with("channel.menu"))
        {
            self.back();
        }
    }

    fn override_channel(&mut self, id: &str, changes: &Value) {
        let guild = self.client.guild_of(id).unwrap_or_else(|| "@me".to_owned());
        let mut own = self
            .client
            .channel_override(id)
            .cloned()
            .unwrap_or_else(|| json!({ "message_notifications": 3, "muted": false, "mute_config": null, "collapsed": false, "flags": 0 }));

        for (name, value) in changes.as_object().into_iter().flatten() {
            own[name] = value.clone();
        }

        self.discord_request(
            "PATCH",
            &format!("/users/@me/guilds/{guild}/settings"),
            &json!({ "channel_overrides": { id: own } }),
        );
        self.stale = true;
    }

    fn mute(&mut self, id: &str, seconds: Option<i64>) {
        let ends = seconds
            .filter(|seconds| *seconds > 0)
            .map(|seconds| ids::timestamp(self.now_ms as i64 + seconds * 1000));
        let config =
            seconds.map(|seconds| json!({ "selected_time_window": seconds, "end_time": ends }));
        self.override_channel(
            id,
            &json!({ "muted": seconds.is_some(), "mute_config": config }),
        );
    }

    fn set_notifications(&mut self, id: &str, level: &str) {
        let (level, flags) = match level {
            "level-0" => (0, 0),
            "level-hybrid" => (1, UNREADS_FOR_ALL),
            "level-1" => (1, UNREADS_FOR_MENTIONS),
            "level-2" => (2, 0),
            _ => (3, 0),
        };

        self.override_channel(
            id,
            &json!({ "message_notifications": level, "flags": flags }),
        );
    }

    fn notification_level(&self, id: &str) -> &'static str {
        let own = self.client.channel_override(id);
        let flags = own
            .and_then(|own| own["flags"].as_u64())
            .unwrap_or_default();

        match own.and_then(|own| own["message_notifications"].as_u64()) {
            Some(0) => "level-0",
            Some(1) if flags & UNREADS_FOR_ALL != 0 => "level-hybrid",
            Some(1) => "level-1",
            Some(2) => "level-2",
            _ => "level-3",
        }
    }

    fn mark_read(&mut self, id: &str) {
        let read: Vec<Value> = self
            .client
            .channels
            .iter()
            .filter(|(known, channel)| {
                *known == id || channel["parent_id"] == id || channel["guild_id"] == id
            })
            .filter_map(|(known, channel)| {
                Some(json!({
                    "channel_id": known,
                    "message_id": channel["last_message_id"].as_str()?,
                    "read_state_type": 0,
                }))
            })
            .collect();
        self.discord_request(
            "POST",
            "/read-states/ack-bulk",
            &json!({ "read_states": read }),
        );
        self.stale = true;
    }

    fn show_shelf(&mut self, shelf: &str) {
        let picker = self.picking.shown(&self.server_stickers());
        let needed = (picker.rows_before(shelf) + ROWS_AT_ONCE).min(picker.all_rows());
        self.draw();

        for _ in 0..needed.saturating_sub(picker.rows).div_ceil(ROWS_AT_ONCE) {
            self.picking.grow();
            self.draw();
        }

        self.keep_frame();
        self.effects
            .push(json!({ "kind": "reveal", "message": shelf_key(shelf), "edge": "start" }));
    }

    fn show_expressions(&mut self, shows: Pickings) {
        self.picking.show(shows);
        self.swap(match shows {
            Pickings::Emoji => PICKER,
            Pickings::Gifs => GIFS,
            Pickings::Stickers => "emoji.stickers",
        });
    }

    fn search_gifs(&mut self, query: &str) {
        self.picking.search(query);

        if query.trim().is_empty() {
            self.swap(GIFS);
        } else {
            self.swap(FOUND_GIFS);
            self.unsimulated("live GIF search, so these are recorded results");
        }
    }

    fn close_picker(&mut self) {
        if self.is_picking() {
            self.back();
        }
    }

    fn post(&mut self, content: &str, stickers: &[&str]) -> Option<String> {
        let body = json!({
            "content": content,
            "nonce": self.server.fresh_id(),
            "tts": false,
            "flags": 0,
            "sticker_ids": stickers,
        });
        let sent = self.discord_request(
            "POST",
            &format!("/channels/{}/messages", self.channel),
            &body,
        )?;
        let message: Value = serde_json::from_slice(&sent.body).ok()?;

        (sent.status < 300)
            .then(|| message["id"].as_str().map(str::to_owned))
            .flatten()
    }

    fn send_gif(&mut self, picture: &str, height: f64) {
        let (url, embed) = gif_embed(picture, height);
        let sent = self.post(&url, &[]);
        self.close_picker();

        if let Some(message) = sent {
            self.server
                .edit_message(&self.channel, &message, &json!({ "embeds": [embed] }));
        }

        self.stale = true;
    }

    fn send_sticker(&mut self, sticker: &str) {
        self.post("", &[sticker]);

        if let Some(used) = self.server.find_sticker(sticker).cloned() {
            self.picking.use_sticker(&used);
        }

        self.close_picker();
        self.stale = true;
    }

    fn erase(&mut self) {
        self.draft.pop();

        while self
            .draft
            .chars()
            .last()
            .is_some_and(|last| matches!(last, '\u{200d}' | '\u{fe0f}'))
        {
            self.draft.pop();
        }

        self.effects
            .push(json!({ "kind": "composer", "text": self.draft }));
        self.stale = true;
    }

    fn pick_emoji(&mut self, emoji: &str) {
        self.picking.use_emoji(named_emoji(emoji));

        if std::mem::take(&mut self.reacting) {
            self.back();
            self.react_with(emoji);
            return;
        }

        let spaced = if self.draft.is_empty() || self.draft.ends_with(' ') {
            ""
        } else {
            " "
        };

        self.draft = format!("{}{spaced}{emoji} ", self.draft);
        self.effects
            .push(json!({ "kind": "composer", "text": self.draft }));
        self.stale = true;
    }

    fn start_thread(&mut self) {
        if self.route() != Some("menu") {
            self.pressed = None;
        }

        self.close_menu();

        if self.route() != Some(CHAT) {
            self.back();
        }

        self.form = Form::default();
        self.open(NEW_THREAD);
    }

    fn create_thread(&mut self) {
        let channel = self.channel.clone();
        let source = self.pressed.clone();
        let said = source
            .as_deref()
            .and_then(|message| self.client.message(&channel, message))
            .map(|message| self.client.shown_message(message).content)
            .unwrap_or_default();
        let typed = self.form.title.trim().to_owned();

        let name = if typed.is_empty() {
            suggested_thread_name(&said)
        } else {
            typed
        };

        let first = self.form.message.trim().to_owned();

        if source.is_none() && first.is_empty() {
            return;
        }

        let path = source.map_or_else(
            || format!("/channels/{channel}/threads"),
            |message| format!("/channels/{channel}/messages/{message}/threads"),
        );
        let opened = self
            .discord_request(
                "POST",
                &path,
                &json!({ "name": name, "type": PUBLIC_THREAD, "auto_archive_duration": 4320 }),
            )
            .filter(|answer| answer.status < 300)
            .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok());

        let Some(thread) = opened.as_ref().and_then(|thread| thread["id"].as_str()) else {
            return;
        };

        if !first.is_empty() {
            let nonce = self.server.fresh_id();
            self.discord_request(
                "POST",
                &format!("/channels/{thread}/messages"),
                &json!({ "content": first, "nonce": nonce, "tts": false, "flags": 0 }),
            );
        }

        self.form = Form::default();
        self.open_thread(thread, &Value::Null);
    }

    fn open_thread(&mut self, thread: &str, node: &Value) {
        if !self.client.channels.contains_key(thread) {
            self.not_simulated(node);
            return;
        }

        let base = self
            .stack
            .iter()
            .take_while(|stop| matches!(stop.screen.route, ROOT | CHAT))
            .count();
        self.stack.truncate(base);

        if self.channel != thread {
            thread.clone_into(&mut self.channel);
            self.forget_writing();
        }

        self.open(self.place());
        self.begin_reading();
    }

    fn forward(&mut self) {
        let Some(message) = self.pressed.clone() else {
            return;
        };

        let source = self.channel.clone();
        let Forwarding { picked, note, .. } = std::mem::take(&mut self.forwarding);

        for destination in picked {
            let Some(channel) = self.destination(&destination) else {
                continue;
            };

            let path = format!("/channels/{channel}/messages");
            let nonce = self.server.fresh_id();
            self.discord_request(
                "POST",
                &path,
                &json!({
                    "content": "",
                    "nonce": nonce,
                    "tts": false,
                    "flags": 0,
                    "message_reference": { "type": FORWARDED, "channel_id": source, "message_id": message },
                }),
            );

            if !note.trim().is_empty() {
                let nonce = self.server.fresh_id();
                self.discord_request(
                    "POST",
                    &path,
                    &json!({ "content": note.trim(), "nonce": nonce, "tts": false, "flags": 0 }),
                );
            }
        }

        self.back();
    }

    fn set_status(&mut self, name: &str) {
        let status = match name {
            "Online" => "online",
            "Do Not Disturb" => "dnd",
            "Invisible" => "invisible",
            _ => "idle",
        };

        let me = self.server.me.clone();
        self.server.set_presence(&me, status, &json!([]));
        self.sync();
        self.stale = true;
    }

    fn invite(&mut self, person: &str) {
        if let Some(channel) = self.destination(&format!("user:{person}")) {
            let nonce = self.server.fresh_id();
            self.discord_request(
                "POST",
                &format!("/channels/{channel}/messages"),
                &json!({ "content": routes::INVITE, "nonce": nonce, "tts": false, "flags": 0 }),
            );
            self.invited.push(person.to_owned());
        }

        self.stale = true;
    }

    fn request_friend(&mut self) {
        let Form { title, message } = self.request.clone();
        let answer = self.discord_request(
            "POST",
            "/users/@me/relationships",
            &json!({ "username": title.trim(), "discriminator": null, "friend_request_message": message }),
        );

        if answer.is_some_and(|answer| answer.status < 300) {
            self.request = Form::default();
        }

        self.stale = true;
    }

    fn destination(&mut self, picked: &str) -> Option<String> {
        match picked.split_once(':')? {
            ("user", person) => self
                .discord_request(
                    "POST",
                    "/users/@me/channels",
                    &json!({ "recipients": [person] }),
                )
                .filter(|answer| answer.status < 300)
                .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok())
                .and_then(|channel| channel["id"].as_str().map(str::to_owned)),
            (_, channel) => Some(channel.to_owned()),
        }
    }

    fn save_edit(&mut self, message: &str, written: &str) {
        let content = suggest::with_mentions(written, &self.client.snapshot(), &self.client.me);
        let edited = message.to_owned();

        self.request_then(
            "PATCH",
            &format!("/channels/{}/messages/{message}", self.channel),
            &json!({ "content": content }),
            move |simulator, answer| {
                if is_done(answer.as_ref()) && simulator.editing.as_ref() == Some(&edited) {
                    simulator.editing = None;
                    simulator.compose(String::new());
                }
            },
        );
    }

    fn copy(&mut self, text: &str) {
        self.phone.bridge().set_clipboard(Some(text.to_owned()));
        self.effects
            .push(json!({ "kind": "clipboard", "text": text }));
    }

    fn reaction_at(&self, message: &str, place: usize) -> Option<(String, bool)> {
        let reaction = &self.client.message(&self.channel, message)?["reactions"][place];
        let name = reaction["emoji"]["name"].as_str()?;
        let emoji = reaction["emoji"]["id"]
            .as_str()
            .map_or_else(|| escaped(name), |id| format!("{name}:{id}"));

        Some((emoji, reaction["me"] == true))
    }

    fn names_of_reactions(&self, message: &str) -> Vec<String> {
        self.client
            .message(&self.channel, message)
            .and_then(|message| message["reactions"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|reaction| reaction["emoji"]["name"].as_str())
            .map(|name| format!(":{}:", suggest::name_of(name).unwrap_or(name)))
            .collect()
    }

    fn show_reactors(&mut self, place: usize) {
        self.reaction = place;
        self.reactors.clear();
        self.stale = true;

        let Some(message) = self.pressed.clone() else {
            return;
        };

        self.reaction_names = self.names_of_reactions(&message);

        let Some((emoji, _)) = self.reaction_at(&message, place) else {
            return;
        };

        let route = format!(
            "/channels/{}/messages/{message}/reactions/{emoji}?limit=100&type=0",
            self.channel
        );

        self.request_then("GET", &route, &Value::Null, move |simulator, answer| {
            if simulator.reaction == place && simulator.pressed.as_ref() == Some(&message) {
                simulator.list_reactors(&body_when_done(answer).unwrap_or_default());
            }
        });
    }

    fn list_reactors(&mut self, people: &Value) {
        self.reactors = people
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|person| person["id"].as_str())
            .map(|id| self.client.shown_as(id))
            .collect();
    }

    fn remove_reaction(&mut self) {
        let Some(message) = self.pressed.clone() else {
            return;
        };

        let Some((emoji, true)) = self.reaction_at(&message, self.reaction) else {
            return;
        };

        self.discord_request(
            "DELETE",
            &format!(
                "/channels/{}/messages/{message}/reactions/{emoji}/@me",
                self.channel
            ),
            &Value::Null,
        );
        self.show_reactors(self.reaction);
    }

    fn toggle_reaction(&mut self, message: &str, place: usize) {
        let Some((emoji, mine)) = self.reaction_at(message, place) else {
            return;
        };

        let method = if mine { "DELETE" } else { "PUT" };
        self.discord_request(
            method,
            &format!(
                "/channels/{}/messages/{message}/reactions/{emoji}/@me",
                self.channel
            ),
            &Value::Null,
        );
    }

    /// Writes `text` in the open channel and sends it, as the send button does.
    /// The names of the gateway events Discord sent since the last call, or nothing at the first.
    pub(crate) fn heard(&mut self) -> BTreeSet<String> {
        self.heard.replace(BTreeSet::new()).unwrap_or_default()
    }

    pub fn say(&mut self, text: &str) {
        text.clone_into(&mut self.draft);
        self.send();
        self.draft.clear();
    }

    fn answer_photos(&mut self, photos: Photos, pressed: &str) {
        let next = match photos {
            Photos::All => Photos::Picked(pressed.to_owned()),
            Photos::Picked(tile) if pressed == SEND_PICKED => {
                self.back();
                self.send_photo(&tile);
                return;
            }
            Photos::Picked(_) => Photos::All,
        };

        let under = self.under_sheet.take();
        self.back();
        self.photos = Some(next);
        self.open(CHOICE);
        self.under_sheet = under;
    }

    fn send_photo(&mut self, tile: &str) {
        let Some(attachment) = photos::attachment(tile) else {
            return;
        };

        let body = json!({
            "content": "",
            "nonce": self.server.fresh_id(),
            "attachments": [attachment],
        });
        self.discord_request(
            "POST",
            &format!("/channels/{}/messages", self.channel),
            &body,
        );
        self.stale = true;
    }

    fn send(&mut self) {
        let written = self.draft.trim().to_owned();

        if let Some(message) = self.editing.clone() {
            self.save_edit(&message, &written);
            return;
        }

        if written.is_empty() || self.run_command(&written) {
            return;
        }

        let written = suggest::built_in(&written).unwrap_or(written);
        let content = suggest::with_mentions(&written, &self.client.snapshot(), &self.client.me);

        let mut body = json!({
            "content": content,
            "nonce": self.server.fresh_id(),
            "tts": false,
            "flags": 0,
        });

        if let Some(message) = &self.replying {
            body["message_reference"] =
                json!({ "channel_id": self.channel, "message_id": message });

            if self.quiet_reply {
                body["allowed_mentions"] =
                    json!({ "parse": ["users", "roles", "everyone"], "replied_user": false });
            }
        }

        if self.connection.network == Network::Online {
            self.send_now(body);
        } else {
            self.send_later(&body);
            self.sent_from_composer();
        }

        self.stale = true;
    }

    fn send_now(&mut self, body: Value) {
        let channel = self.channel.clone();
        let nonce = body["nonce"].as_str().unwrap_or_default().to_owned();
        let route = format!("/channels/{channel}/messages");
        let sender = channel.clone();
        let (tell, told) = std::sync::mpsc::channel();

        self.request_then("POST", &route, &body, move |simulator, answer| {
            let is_sent = is_done(answer.as_ref());

            if !is_sent {
                simulator.client.mark_unsent(&sender, &nonce, true);
            }

            let _ = tell.send(is_sent);
        });

        match told.try_recv() {
            Ok(false) => {}
            Ok(true) => self.sent_from_composer(),
            Err(_) => {
                self.client.show_unsent(&channel, &body);
                self.sent_from_composer();
            }
        }
    }

    fn sent_from_composer(&mut self) {
        self.draft.clear();
        self.replying = None;
        self.reading.show_newest();
        self.effects
            .push(json!({ "kind": "composer", "text": "", "sent": true }));
    }

    fn run_command(&mut self, written: &str) -> bool {
        let guild = self.client.guild_of(&self.channel);
        let asked = suggest::interaction(written, &self.commands, &self.channel, guild.as_deref());

        match asked {
            None => return false,
            Some(Asked::Missing(option)) => {
                self.effects
                    .push(json!({ "kind": "unsimulated", "name": format!("the form for the option {option}") }));
            }
            Some(Asked::Run(mut body)) => {
                body["nonce"] = json!(self.server.fresh_id());
                self.discord_request("POST", "/interactions", &body);
                self.draft.clear();
                self.effects
                    .push(json!({ "kind": "composer", "text": "", "sent": true }));
                self.stale = true;
            }
        }

        true
    }

    fn carry_out(
        &mut self,
        request: HttpRequest,
        decision: exchange::Decision,
    ) -> Option<HttpResponse> {
        let (request, exchange) = match decision {
            exchange::Decision::Block => return None,
            exchange::Decision::Respond(response) => return Some(response),
            exchange::Decision::Forward {
                request: changed,
                exchange,
            } => (changed.unwrap_or(request), exchange),
        };

        let path = request
            .url
            .strip_prefix(API)
            .unwrap_or(&request.url)
            .to_owned();
        let body = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        self.note_sent(&request.method, &path, &body);

        if self.connection.is_offline() {
            self.effects
                .push(json!({ "kind": "offline", "method": request.method, "path": path }));

            if let Some(exchange) = exchange {
                exchange::abandon(exchange, OFFLINE_ERROR);
            }

            return None;
        }

        self.server.reason = request
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(AUDIT_REASON))
            .map(|(_, reason)| reason.clone());
        let answer = self.server.request(&request.method, &path, &body);
        self.sync();

        let response = HttpResponse {
            status: i64::from(answer.status),
            headers: header_pairs(&answer),
            body: answer.body.to_string().into_bytes(),
        };

        exchange
            .and_then(|exchange| exchange::finish_response(exchange, response.clone()))
            .or(Some(response))
    }

    fn sync(&mut self) {
        for _ in 0..MAXIMUM_ROUNDS {
            let events = self.server.take_events();

            if events.is_empty() {
                return;
            }

            for event in events {
                if let Some(crowd) = &mut self.crowd {
                    crowd.heard(&self.server, &event);
                }

                self.hold_or_arrive(event);
            }
        }
    }

    fn arrive(&mut self, event: Value) {
        if let Some(heard) = &mut self.heard {
            heard.extend(event["t"].as_str().map(str::to_owned));
        }

        match app::process_gateway_message(&event.to_string()) {
            None => self.receive(&event),
            Some(changed) => {
                if let Ok(event) = serde_json::from_str(&changed) {
                    self.receive(&event);
                }
            }
        }

        if self.outbox.is_some() && event["t"] == "MESSAGE_CREATE" {
            let writer = writer_of(&event).filter(|writer| writer.user != self.client.me);
            self.writers.extend(writer);
        }

        self.hear_push(&event);
        self.hear_sound(&event);
    }

    fn receive(&mut self, event: &Value) {
        if let Some(nonce) = event["d"]["nonce"].as_str() {
            let channel = event["d"]["channel_id"].as_str().unwrap_or_default();
            self.client.drop_unsent(channel, nonce);
        }

        if event["t"] == "INTERACTION_MODAL_CREATE" {
            self.open_bot_form(&event["d"]);
        }

        let before = self.client.revision();
        let rows = self.client.receive(event);
        self.store.write(&rows);
        self.stale |= self.client.revision() != before;
    }

    fn deed_of(&self, command: &Value) -> Cause {
        let user = command["user"].as_str().unwrap_or_default();

        Cause::Person {
            name: self.client.person(user).name,
            deed: command["kind"].as_str().unwrap_or_default().to_owned(),
            command: command.clone(),
        }
    }

    pub fn view_as(&mut self, roles: Option<Vec<String>>) {
        self.server.view_as(roles.clone());
        self.client.viewing_as = roles;
        self.sync();
        self.stale = true;
    }

    pub fn install_apps(&self, apps: Vec<App>) {
        self.phone.bridge().install_apps(apps);
    }

    pub fn lift_rate_limits(&mut self) {
        self.server.unhurried = true;
    }

    pub fn change_channel(&mut self, channel: &str, fields: &Value) {
        let Some(found) = self.server.channels.get(channel).cloned() else {
            return;
        };

        self.server.change_channel(channel, &found, fields);
        self.sync();
    }

    pub fn act_as(&mut self, command: &Value) -> Result<Value, String> {
        self.note(Some(self.deed_of(command)));
        self.note_deed(
            Again::Person {
                command: command.clone(),
            },
            command["kind"].as_str().unwrap_or_default(),
        );
        let act: Doing =
            serde_json::from_value(command.clone()).map_err(|error| error.to_string())?;
        let channel = command["channel"]
            .as_str()
            .unwrap_or(&self.channel)
            .to_owned();
        let guild = self
            .server
            .guild_of(&channel)
            .unwrap_or_else(|| SERVER_ID.to_owned());
        let user = command["user"].as_str().unwrap_or_default();
        let done = self.server.act(user, &guild, &channel, act)?;
        self.sync();

        if !self.connection.is_offline() {
            self.voice_frames(command, user);
        }

        Ok(done)
    }

    pub fn gather(&mut self, crowd: Option<(u64, Pace, bool)>) {
        let previous = self.crowd.take();

        self.crowd = match (crowd, previous) {
            (Some((seed, pace, model)), Some(previous)) => {
                Some(Crowd::new(seed, pace, model).following(previous))
            }
            (Some((seed, pace, model)), None) => Some(Crowd::new(seed, pace, model)),
            (None, Some(mut previous)) => {
                previous.rest();
                Some(previous)
            }
            (None, None) => None,
        };

        self.stale = true;
    }

    pub fn say_line(&mut self, request: u64, line: Option<&str>) {
        let now = self.server.now_ms;

        if let Some(crowd) = &mut self.crowd {
            crowd.line(now, request, line);
        }
    }

    fn let_crowd_act(&mut self) {
        for _ in 0..MAXIMUM_ROUNDS {
            let Some(deed) = self
                .crowd
                .as_mut()
                .and_then(|crowd| crowd.due(&self.server, &self.channel))
            else {
                break;
            };

            self.note(Some(Cause::Person {
                name: deed.name.clone(),
                deed: deed.kind.to_owned(),
                command: Value::Null,
            }));
            let outcome = self
                .server
                .act(&deed.user, &deed.guild, &deed.channel, deed.act.clone());

            if let Some(crowd) = &mut self.crowd {
                crowd.did(self.server.now_ms, &deed, &outcome);
            }

            self.sync();
        }

        if let Some(crowd) = &mut self.crowd {
            self.effects.append(&mut crowd.asked());
        }
    }

    pub fn gateway(&mut self, event: Value) {
        self.note_deed(
            Again::Gateway {
                event: event.clone(),
            },
            event["t"].as_str().unwrap_or_default(),
        );
        let name = event["t"].as_str().unwrap_or_default().to_owned();
        self.note(Some(Cause::Gateway {
            event: name,
            data: event["d"].clone(),
        }));
        self.arrive(event);
    }

    fn settle_effects(&mut self, effects: Vec<Value>) {
        for effect in effects {
            match effect["kind"].as_str().unwrap_or_default() {
                "discord" => self.answer_addon(&effect),
                "gateway" => self.sent_to_gateway(&effect),
                "composer" => {
                    let text = effect["text"].as_str().unwrap_or_default();

                    if effect["replace"] == true {
                        text.clone_into(&mut self.draft);
                    } else {
                        self.draft.push_str(text);
                    }

                    self.stale = true;
                    self.effects
                        .push(json!({ "kind": "composer", "text": self.draft }));
                }
                "press" => {
                    if let Some(node) = effect["node"]
                        .as_i64()
                        .and_then(|node| i32::try_from(node).ok())
                    {
                        self.route_press(node);
                    }
                }
                "open" => self.follow_link(effect),
                "refresh" => self.stale = true,
                "findVideo" => photos::find(
                    effect["url"].as_str().unwrap_or_default(),
                    effect["source"].as_str().unwrap_or_default(),
                    self.connection.network != Network::Offline,
                ),
                "restartGateway" => {
                    self.server.restart();
                    self.sync();
                }
                _ => self.effects.push(effect),
            }
        }
    }

    fn follow_link(&mut self, effect: Value) {
        let linked = effect["url"].as_str().and_then(channel_link);

        match linked {
            Some((channel, message)) if self.client.channels.contains_key(&channel) => {
                self.open_channel(&channel, &effect);

                if let Some(message) = message {
                    self.reveal(&message);
                }
            }
            _ => self.effects.push(effect),
        }
    }

    fn route_press(&mut self, id: i32) {
        let Some(tree) = self.phone.tree() else {
            return;
        };

        let mut above = Vec::new();

        let Some(node) = locate(&tree, i64::from(id), &mut above) else {
            return;
        };

        above.reverse();

        let pressed = Pressed {
            node,
            above: &above,
        };

        let place = self.route().unwrap_or_default();

        if let Some(errand) = errand(place, &pressed) {
            self.run(errand);
        } else if let Some(deed) = deed(place, &pressed, &self.settings_shown()) {
            self.manage(deed);
        } else if let Some(act) = routes::act(&pressed, Touch::Tap) {
            self.perform(act, node);
        } else {
            self.not_simulated(node);
        }
    }

    fn sent_to_gateway(&mut self, effect: &Value) {
        let message = effect["message"]
            .as_str()
            .and_then(|message| serde_json::from_str::<Value>(message).ok())
            .unwrap_or_default();

        if self.connection.is_offline() {
            return;
        }

        let data = &message["d"];

        match message["op"].as_u64() {
            Some(PRESENCE_UPDATE) => {
                let me = self.server.me.clone();
                let status = data["status"].as_str().unwrap_or("online");
                self.server.set_presence(&me, status, &data["activities"]);
            }
            Some(VOICE_STATE) => self.take_seat(data),
            Some(REQUEST_MEMBERS) => self.server.ask_members(data),
            Some(CALL_CONNECT) => self
                .server
                .ask_call(data["channel_id"].as_str().unwrap_or_default()),
            _ => self.effects.push(json!({
                "kind": "unsupported", "name": format!("gateway operation {}", message["op"]),
            })),
        }

        self.sync();
    }

    pub fn tick(&mut self, now_ms: f64) -> Tick {
        self.now_ms = now_ms;
        self.server.now_ms = now_ms as i64;
        self.client.now_ms = now_ms as i64;
        self.journal.stamp(now_ms);
        let (due, later) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|waiting| waiting.due_ms <= now_ms);
        self.waiting = later;

        for waiting in due {
            self.phone.complete(&waiting.answer);
        }

        self.web.deliver(now_ms);
        self.send_waiting();
        self.bring_loaded();
        self.keep_loaded();
        self.deliver();

        let pumped = self.phone.pump(now_ms);
        self.settle_effects(pumped.effects);

        for message in pumped.inbound {
            if let Ok(event) = serde_json::from_str::<Value>(&message) {
                self.receive(&event);
            }
        }

        for message in pumped.injected {
            if let Ok(event) = serde_json::from_str::<Value>(&message) {
                self.alone(|simulator| simulator.gateway(event));
            }
        }

        self.let_go();
        self.server.keep_promises();
        self.sync();
        self.let_crowd_act();
        self.keep_listening();
        self.keep_talking();
        self.read_along();
        let drawn = self.stale && !self.dark;

        if drawn {
            self.draw();
        }

        if drawn || pumped.changed || self.phone.take_changed() {
            self.keep_frame();
            self.watch_movement();
        }

        let unsimulated = std::mem::take(&mut self.server.unsimulated);
        self.effects.extend(
            unsimulated
                .into_iter()
                .map(|request| json!({ "kind": "unsupported", "name": request })),
        );
        self.journal.tell(&self.effects);
        let steps = self.take_steps();
        self.effects.extend(steps);
        self.look_up_links();
        self.journal.refreshed(refresh_scope::take_asked());

        if self.journal.shot_due_in(now_ms) == Some(0.0) {
            self.shoot();
        }

        self.grow_picker();

        let next = self
            .waiting
            .iter()
            .map(|waiting| waiting.due_ms)
            .chain(self.connection.next_ms())
            .chain(self.server.next_promise_ms().map(|due| due as f64))
            .map(|due_ms| (due_ms - now_ms).max(0.0))
            .chain(self.journal.shot_due_in(now_ms))
            .chain(pumped.next_ms)
            .chain(self.crowd_due_in())
            .chain(self.listening_due_in())
            .chain(self.talking_due_in())
            .chain((self.stale && !self.dark).then_some(0.0))
            .reduce(f64::min);

        Tick {
            frames: std::mem::take(&mut self.frames),
            effects: std::mem::take(&mut self.effects),
            next,
        }
    }

    fn crowd_due_in(&self) -> Option<f64> {
        let now = self.server.now_ms;

        self.crowd
            .as_ref()
            .and_then(|crowd| crowd.next_ms(now))
            .map(|due| (due - now).max(0) as f64)
    }

    pub fn complete(&mut self, answer: &Value) {
        if self.takes_file(answer) || self.takes_lookup(answer) {
            return;
        }

        self.phone.complete(answer);
    }

    pub fn dev(&mut self, job: &Value) -> Value {
        if job["route"] == PLUGIN_ROUTE {
            self.note(Some(Cause::Addon {
                route: PLUGIN_ROUTE.to_owned(),
            }));
        }

        if job["route"] == LINK_ROUTE
            && let Some(link) = link_in(job)
        {
            self.note(Some(Cause::Open { route: link }));
        }

        self.pictures.forget();
        self.phone.dev(job)
    }

    fn voice_channel(&self, shown: &Snapshot) -> String {
        let server = self
            .client
            .channels
            .get(&self.channel)
            .map(|channel| &channel["guild_id"]);
        let mut voice = self
            .client
            .channels
            .values()
            .filter(|channel| channel["type"] == VOICE_CHANNEL);
        let raw = voice
            .clone()
            .find(|channel| Some(&channel["guild_id"]) == server)
            .or_else(|| voice.next())
            .and_then(|channel| channel["id"].as_str());

        raw.or_else(|| {
            shown
                .channels
                .iter()
                .find(|channel| channel.kind == "voice")
                .map(|channel| channel.id.as_str())
        })
        .unwrap_or(SIMULATED_VOICE_CHANNEL)
        .to_owned()
    }

    pub fn facts(&self) -> Value {
        let shown = self.client.snapshot();

        json!({
            "me": self.client.me,
            "channel": self.channel,
            "voice": self.voice_channel(&shown),
            "server": self.client.channels.get(&self.channel).map(|channel| channel["guild_id"].clone()),
            "route": self.stack.last().map(|stop| stop.screen.route),
            "writable": shown.channel(&self.channel).is_some_and(|channel| channel.writable),
            "channels": shown.channels.iter().map(|channel| json!({
                "id": channel.id, "name": channel.name, "kind": channel.kind, "writable": channel.writable,
            })).collect::<Vec<_>>(),
            "people": shown.people.iter().map(|(id, person)| json!({
                "id": if id == ME { &self.client.me } else { id }, "name": person.name, "bot": person.bot,
                "status": self.client.presences.get(if id == ME { &self.client.me } else { id }).map_or(Value::Null, |presence| presence["status"].clone()),
                "tie": self.client.relationship(if id == ME { &self.client.me } else { id }),
            })).collect::<Vec<_>>(),
            "roles": self.client.guilds.get(SERVER_ID).into_iter().flat_map(|guild| guild.roles.values()).filter(|role| role["id"] != SERVER_ID).map(|role| json!({
                "id": role["id"], "name": role["name"],
            })).collect::<Vec<_>>(),
            "viewingAs": self.client.viewing_as,
            "messages": self.client.messages.get(&self.channel).into_iter().flat_map(|messages| messages.values().rev()).take(RECENT_MESSAGES).map(|message| json!({
                "id": message["id"], "author": message["author"]["id"], "content": message["content"],
                "name": message["author"]["global_name"].as_str().or_else(|| message["author"]["username"].as_str()),
            })).collect::<Vec<_>>(),
        })
    }
}

impl Simulator {
    fn settings_base(&self) -> Value {
        let guild = self.client.guilds.get(SERVER_ID);

        match self.route() {
            Some(CHANNEL | CHANNEL_CATEGORY | CHANNEL_PERMISSIONS) => self
                .client
                .channels
                .get(&self.managing.channel)
                .cloned()
                .unwrap_or_default(),
            Some(ROLE | PERMISSIONS) => guild
                .and_then(|guild| guild.roles.get(&self.managing.role))
                .cloned()
                .unwrap_or_default(),
            _ => guild
                .map(|guild| guild.properties.clone())
                .unwrap_or_default(),
        }
    }

    fn settings_shown(&self) -> Value {
        merged(&self.settings_base(), &self.managing.changes)
    }

    fn shown_settings(&self) -> Managing {
        if !self.route().is_some_and(|route| route.starts_with(SERVER)) {
            return Managing::default();
        }

        Managing {
            channel: self.managing.channel.clone(),
            role: self.managing.role.clone(),
            query: self.managing.query.clone(),
            values: self.settings_shown(),
            changed: !self.managing.changes.is_empty(),
        }
    }

    fn change_setting(&mut self, field: &str, value: Value) {
        if self.settings_base()[field] == value {
            self.managing.changes.remove(field);
        } else {
            self.managing.changes.insert(field.to_owned(), value);
        }

        self.stale = true;
    }

    fn write_setting(&mut self, label: &str, text: &str) {
        let route = self.route().unwrap_or_default();

        if matches!(route, ROLES | MEMBERS | ROLE_MEMBERS) {
            text.clone_into(&mut self.managing.query);
            self.stale = true;
        } else if let Some(field) = field(route, label) {
            self.change_setting(field, json!(text));
        }
    }

    fn save_settings(&mut self) {
        let changes = Value::Object(std::mem::take(&mut self.managing.changes));

        let path = match self.route() {
            Some(CHANNEL | CHANNEL_PERMISSIONS) => format!("/channels/{}", self.managing.channel),
            Some(ROLE | PERMISSIONS) => {
                format!("/guilds/{SERVER_ID}/roles/{}", self.managing.role)
            }
            _ => format!("/guilds/{SERVER_ID}"),
        };

        self.discord_request("PATCH", &path, &changes);
        self.stale = true;
    }

    fn manage_role(&mut self, role: &str) {
        self.managing.changes.clear();

        if role.is_empty() {
            SERVER_ID.clone_into(&mut self.managing.role);
            self.open(PERMISSIONS);
        } else {
            role.clone_into(&mut self.managing.role);
            self.open(ROLE);
        }
    }

    fn manage(&mut self, deed: Deed) {
        match deed {
            Deed::Open(route) if self.route() == Some(SERVER) => self.swap(route),
            Deed::Open(route) => {
                self.open(route);
            }
            Deed::Back => {
                self.back();
            }
            Deed::Channel(channel) => {
                self.managing.changes.clear();
                self.managing.channel = channel;
                self.open(CHANNEL);
            }
            Deed::Role(role) => self.manage_role(&role),
            Deed::NewRole => {
                let made = self
                    .discord_request(
                        "POST",
                        &format!("/guilds/{SERVER_ID}/roles"),
                        &json!({ "name": "new role" }),
                    )
                    .filter(|answer| answer.status < 300)
                    .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok());

                if let Some(id) = made.and_then(|role| role["id"].as_str().map(str::to_owned)) {
                    self.manage_role(&id);
                }
            }
            Deed::DeleteRole => {
                let path = format!("/guilds/{SERVER_ID}/roles/{}", self.managing.role);
                let gone = self
                    .discord_request("DELETE", &path, &Value::Null)
                    .is_some_and(|answer| answer.status < 300);

                if gone {
                    self.back();
                }
            }
            Deed::Set(field, value) => self.change_setting(field, value),
            Deed::Save => self.save_settings(),
            Deed::MarkRead => {
                let unread: Vec<(String, String)> = self
                    .client
                    .channels
                    .iter()
                    .filter(|(id, channel)| {
                        channel["guild_id"] == SERVER_ID && self.client.unread(id)
                    })
                    .filter_map(|(id, channel)| {
                        Some((id.clone(), channel["last_message_id"].as_str()?.to_owned()))
                    })
                    .collect();

                for (channel, newest) in unread {
                    self.discord_request(
                        "POST",
                        &format!("/channels/{channel}/messages/{newest}/ack"),
                        &json!({ "token": null }),
                    );
                }

                self.back();
            }
            Deed::CopyId => {
                self.copy(SERVER_ID);
                self.back();
            }
            Deed::CopyIcon => {
                if let Some(icon) = self.client.snapshot().server.icon {
                    self.copy(&icon);
                }

                self.back();
            }
        }
    }
}

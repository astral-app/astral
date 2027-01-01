mod accounts;
pub mod activity;
pub mod ai;
pub mod api;
pub mod arrange;
mod authorize;
pub mod background_holds;
pub mod background_work;
pub mod boundary;
pub mod bus;
pub mod calendar;
pub mod capture;
pub mod client;
mod colors;
pub mod commands;
pub mod conflicts;
pub mod controls;
pub mod crypto;
pub mod debug_alt;
pub(crate) mod drawing;
mod drawn_messages;
pub mod events;
pub mod exceptions;
pub mod exports;
mod failures;
pub mod freeze;
pub mod gateway_events;
pub mod gateway_recording;
pub mod graphemes;
mod growth;
pub mod haptics;
pub mod heap;
mod history_pages;
pub mod hooks;
pub mod http;
pub mod images;
pub mod inspector;
pub mod install;
pub mod intents;
mod interception;
pub mod kept_answers;
pub mod kept_secrets;
pub mod keys;
mod large_ready;
pub mod live;
pub mod live_steps;
mod lock_boost;
mod login_text;
pub mod markdown;
pub mod message_layers;
mod message_lists;
mod message_originals;
mod message_preview;
pub mod motion;
pub mod native_rules;
pub mod nodes;
pub mod notes;
pub mod older;
pub mod outgoing;
mod patch_props;
pub mod permission_prompt;
pub mod phoenix;
pub mod picked_files;
pub mod platform_call;
pub mod plugin_apis;
pub(crate) mod prepare;
pub mod private_text;
mod recent_rows;
pub mod regex;
pub mod regions;
mod registrations;
pub mod required_hooks;
pub mod rooms;
pub mod row_order;
pub mod rules;
pub mod scopes;
pub mod score;
mod send_budget;
pub mod sent_frames;
pub mod shapes;
pub mod shared_answer;
pub mod shared_data;
pub mod shared_gets;
pub mod sheet_style;
pub mod sheet_text;
pub mod sockets;
pub mod sound_volume;
pub mod spans;
pub mod standalone;
pub mod started;
pub mod stored_marks;
pub mod suggestions;
mod switches;
mod synced_settings;
pub mod taps;
pub mod test_globals;
pub mod text_origins;
pub mod text_style;
pub mod theme;
pub mod theme_elements;
pub mod threads;
pub mod timers;
pub mod type_checks;
pub mod ui;
pub mod voice;
pub mod voice_gateway;
pub mod web_scripts;
pub mod worker;

pub use started::Callback;

use crate::enums::{Event, Failure};
use crate::plugins::capability::Capability;
use crate::support::trace;
use astral_pluto_vm::marks::{self, Marks};
use core::cell::{Cell, RefCell, UnsafeCell};
use core::ffi::{c_char, c_int};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use serde_json::{Value, json};

use crate::api::{self as lua, Mode, NOREF, State};
use crate::handle::Lua;
use crate::plugins::package::{self as plugin_package, Limits, Package};
use crate::plugins::package::{COMMAND_ACTIVATION, EVENT_ACTIVATION, SCREEN_ACTIVATION};
use crate::sandbox::{Ran, Sandbox};
use crate::support::settings_store::{AstralSettingsHandle, Store};
use crate::wire::provenance;

const INSERT_PATH_SEPARATOR: char = '\u{1f}';
const PATCH_PATH_SEPARATOR: char = '\u{1e}';
pub const MEMORY_LIMIT: usize = 8 << 20;
pub const SOURCE_LIMIT: usize = 256 << 10;
pub const MODULES_LIMIT: usize = 1 << 20;
pub const BUDGET_SLICES: c_int = 40;
pub const SLICE_INSTRUCTIONS: c_int = 5000;
pub const MAX_ERRORS: i32 = 5;
pub const MAX_DISPLAYED_TEXTS: usize = 512;
pub const MAX_DISPLAYED_TEXT: usize = 8000;

static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
static HOLD_NUMBER: AtomicU64 = AtomicU64::new(1);
static LOCK_WAITS: AtomicU64 = AtomicU64::new(0);
static LOCK_WAIT_NANOS: AtomicU64 = AtomicU64::new(0);
static LOCK_WAIT_MAX_NANOS: AtomicU64 = AtomicU64::new(0);

fn note_lock_wait(started: std::time::Instant) {
    let waited = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
    LOCK_WAITS.fetch_add(1, Ordering::Relaxed);
    LOCK_WAIT_NANOS.fetch_add(waited, Ordering::Relaxed);
    LOCK_WAIT_MAX_NANOS.fetch_max(waited, Ordering::Relaxed);
}

pub fn lock_wait_stats() -> Value {
    let nanos_to_ms = |nanos: u64| nanos as f64 / 1_000_000.0;

    json!({
        "lockWaits": LOCK_WAITS.load(Ordering::Relaxed),
        "lockWaitMs": nanos_to_ms(LOCK_WAIT_NANOS.load(Ordering::Relaxed)),
        "lockWaitMaxMs": nanos_to_ms(LOCK_WAIT_MAX_NANOS.load(Ordering::Relaxed)),
        "busyFallbacks": hooks::busy_fallbacks(),
        "busySites": hooks::busy_sites(),
        "longHolds": long_holds(),
        "boosts": lock_boost::boosts(),
        "loweredSkips": lock_boost::lowered_skips(),
    })
}

type LuaGuard = parking_lot::MutexGuard<'static, ()>;

fn contended_lock() -> LuaGuard {
    LOCK.try_lock().unwrap_or_else(|| {
        let started = std::time::Instant::now();
        let guard = LOCK.lock();
        note_lock_wait(started);
        guard
    })
}

fn keep(guard: LuaGuard) {
    HELD.set(Some(guard));
    lock_boost::taken();
}

fn give_back() {
    let _boosted = lock_boost::giving_back();
    drop(HELD.take());
}

thread_local! {
    static HELD: RefCell<Option<LuaGuard>> = const { RefCell::new(None) };
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    static HOLD: Cell<Option<Hold>> = const { Cell::new(None) };
    /// Forgets what the host read of private text while it held the lock.
    static HOST_MARKS: Cell<Option<marks::Scope>> = const { Cell::new(None) };
    static GAVE_UP_ON: Cell<u64> = const { Cell::new(0) };
    static DRAW_PATIENCE: Cell<Option<std::time::Duration>> = const { Cell::new(None) };
}

const LONG_HOLD: std::time::Duration = std::time::Duration::from_millis(8);

type Caller = &'static std::panic::Location<'static>;

#[derive(Clone, Copy)]
struct Hold {
    started: std::time::Instant,
    caller: Caller,
}

impl Hold {
    #[track_caller]
    fn now() -> Self {
        HOLD_NUMBER.fetch_add(1, Ordering::Relaxed);

        Self {
            started: std::time::Instant::now(),
            caller: std::panic::Location::caller(),
        }
    }
}

#[derive(Default)]
struct HoldTotals {
    count: u64,
    total_ms: f64,
    max_ms: f64,
}

static HOLDS: Mutex<Option<std::collections::HashMap<String, HoldTotals>>> = Mutex::new(None);

fn note_hold(Hold { started, caller }: Hold) {
    let held = started.elapsed();

    if held < LONG_HOLD {
        return;
    }

    let millis = held.as_secs_f64() * 1000.0;

    let mut holds = HOLDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let entry = holds
        .get_or_insert_with(std::collections::HashMap::new)
        .entry(format!("{}:{}", caller.file(), caller.line()))
        .or_default();
    entry.count += 1;
    entry.total_ms += millis;
    entry.max_ms = entry.max_ms.max(millis);
}

fn long_holds() -> Value {
    let holds = HOLDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut rows: Vec<_> = holds.iter().flatten().collect();
    rows.sort_by(|left, right| right.1.total_ms.total_cmp(&left.1.total_ms));

    rows.into_iter()
        .take(12)
        .map(|(site, totals)| {
            json!({ "site": site, "count": totals.count, "totalMs": totals.total_ms, "maxMs": totals.max_ms })
        })
        .collect()
}

pub struct Held;

pub fn holds_lock() -> bool {
    DEPTH.get() > 0
}

#[track_caller]
pub fn lock() -> Held {
    if DEPTH.get() == 0 {
        let guard = contended_lock();
        keep(guard);
        HOLD.set(Some(Hold::now()));
        HOST_MARKS.set(Some(marks::Scope::with(marks::current())));
    }

    DEPTH.set(DEPTH.get() + 1);

    Held
}

const LOCK_PATIENCE_MS: u64 = 4;
const ENDLESS_PATIENCE_MS: u64 = 60_000;
static ALWAYS_WAITS: AtomicBool = AtomicBool::new(false);

fn lock_patience() -> std::time::Duration {
    std::time::Duration::from_millis(if ALWAYS_WAITS.load(Ordering::Relaxed) {
        ENDLESS_PATIENCE_MS
    } else {
        LOCK_PATIENCE_MS
    })
}

/// Has draw hooks wait for a busy addon instead of drawing without it, so that a test or a simulated phone draws the same
/// on a slow computer.
pub fn always_wait_for_addons(always: bool) {
    ALWAYS_WAITS.store(always, Ordering::Relaxed);
}

fn lock_within(patience: std::time::Duration) -> Option<LuaGuard> {
    if let Some(guard) = LOCK.try_lock() {
        return Some(guard);
    }

    if patience.is_zero() || GAVE_UP_ON.get() == HOLD_NUMBER.load(Ordering::Relaxed) {
        lock_boost::note_skip();
        return None;
    }

    let started = std::time::Instant::now();
    let boost = lock_boost::WaitingBoost::begin();
    let guard = LOCK.try_lock_for(patience);
    drop(boost);

    if guard.is_none() {
        lock_boost::note_skip();
        GAVE_UP_ON.set(HOLD_NUMBER.load(Ordering::Relaxed));
    }

    note_lock_wait(started);
    DRAW_PATIENCE.set(
        DRAW_PATIENCE
            .get()
            .map(|left| left.saturating_sub(started.elapsed())),
    );
    guard
}

static PRETENDS_BUSY: AtomicBool = AtomicBool::new(false);

/// Has draw hooks find the lock taken, as they do on a phone whose addons are busy. The studio's phone has one thread,
/// so it never happens there by itself.
pub fn pretend_busy(is_busy: bool) {
    PRETENDS_BUSY.store(is_busy, Ordering::Relaxed);
}

#[track_caller]
pub fn try_lock() -> Option<Held> {
    if DEPTH.get() == 0 {
        if PRETENDS_BUSY.load(Ordering::Relaxed) {
            return None;
        }

        let guard = lock_within(DRAW_PATIENCE.get().unwrap_or_else(lock_patience))?;
        keep(guard);
        HOLD.set(Some(Hold::now()));
        HOST_MARKS.set(Some(marks::Scope::with(marks::current())));
    }

    DEPTH.set(DEPTH.get() + 1);

    Some(Held)
}

pub fn while_unlocked<T>(work: impl FnOnce() -> T) -> T {
    if DEPTH.get() != 1 {
        return work();
    }

    give_back();
    let hold = HOLD.take();

    if let Some(hold) = hold {
        note_hold(hold);
    }

    let result = work();
    let guard = contended_lock();
    HOLD_NUMBER.fetch_add(1, Ordering::Relaxed);
    keep(guard);
    HOLD.set(hold.map(|hold| Hold {
        started: std::time::Instant::now(),
        ..hold
    }));

    result
}

/// Lets threads that wait for the lock have it for a moment, between two pieces of a long job.
/// Another thread may stop or remove addons meanwhile, so look them up again.
#[track_caller]
pub(crate) fn give_way() {
    if DEPTH.get() != 1 {
        return;
    }

    HELD.with(|held| {
        if let Some(guard) = held.borrow_mut().as_mut() {
            let boosted = lock_boost::giving_back();
            LuaGuard::bump(guard);
            drop(boosted);
            lock_boost::taken();
        }
    });

    if let Some(hold) = HOLD.take() {
        note_hold(hold);
        HOLD.set(Some(Hold::now()));
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);

        if DEPTH.get() == 0 {
            drop(HOST_MARKS.take());
            give_back();

            if let Some(hold) = HOLD.take() {
                note_hold(hold);
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct Option_ {
    pub value: String,
    pub title: String,
    pub subtitle: String,
}

#[derive(Clone, Default)]
pub struct Switch {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub section: String,
    pub fallback: bool,
    pub options: Vec<Option_>,
    pub fallback_choice: String,
    pub number: bool,
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
    pub fallback_number: f64,
    pub icon: String,
    pub order: usize,
    pub searchable: bool,
    pub segmented: bool,
}

#[derive(Clone, Default)]
pub struct TextSetting {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub section: String,
    pub fallback: String,
    pub maximum_length: usize,
    pub color: bool,
    pub entities: String,
    pub icon: String,
    pub order: usize,
}

pub struct ComposerButton {
    pub key: String,
    pub label: String,
    pub icon: String,
}

pub struct SettingsButton {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub section: String,
    pub icon: String,
    pub detail: String,
    pub order: usize,
    pub reference: c_int,
}

#[derive(Clone, Default)]
pub struct SettingsNotice {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub section: String,
    pub tone: NoticeTone,
    pub order: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum NoticeTone {
    #[default]
    Info,
    Danger,
}

impl NoticeTone {
    pub fn parse(text: &str) -> Option<NoticeTone> {
        match text {
            "" | "info" => Some(NoticeTone::Info),
            "danger" => Some(NoticeTone::Danger),
            _ => None,
        }
    }

    pub fn value(self) -> &'static str {
        match self {
            NoticeTone::Info => "info",
            NoticeTone::Danger => "danger",
        }
    }
}

pub struct NodePatch {
    pub prefix: String,
    pub kind: String,
    pub reference: c_int,
    pub rule: Option<std::sync::Arc<rules::PatchRule>>,
    pub event: Option<ViewEvent>,
}

#[derive(Clone)]
pub struct ViewEvent {
    pub name: String,
    pub bit: u32,
}

impl NodePatch {
    pub fn covers(&self, identifier: &str, kind: &str) -> bool {
        identifier.starts_with(&self.prefix)
            && if is_node_path(kind) {
                self.kind == kind
            } else {
                !is_node_path(&self.kind) && (self.kind.is_empty() || self.kind == kind)
            }
    }
}

impl NodePatch {
    pub fn hides(&self, prefix: &str, kind: &str) -> bool {
        self.reference == NOREF && self.rule.is_none() && self.prefix == prefix && self.kind == kind
    }
}

pub struct NodeInsert {
    pub identifier: u64,
    pub prefix: String,
    pub kind: String,
    pub build: c_int,
    pub press: c_int,
    pub arrange: String,
}

pub struct EventCallback {
    pub event: crate::enums::Event,
    pub reference: c_int,
    pub types: BTreeSet<String>,
    /// Only takes gateway events that have the fields astral promises.
    pub checked: bool,
}

pub const OVERLAY_ACTION_PREFIX: &str = "astral.action.overlay.";
pub const INSERTED_SLIDER_PREFIX: &str = "astral.slide.";
pub const INSERTED_INPUT_PREFIX: &str = "astral.type.";
pub const INSERTED_TOUCH_PREFIX: &str = "astral.touch.";

pub struct MessageAction {
    pub identifier: u64,
    pub label: String,
    pub icon: String,
    pub danger: bool,
    pub keep_menu: bool,
    pub before_delete: bool,
    pub after: String,
    pub reference: c_int,
    pub when: c_int,
}

impl MessageAction {
    pub fn tap_identifier(&self) -> String {
        let prefix = if self.keep_menu {
            OVERLAY_ACTION_PREFIX
        } else {
            "astral.action."
        };

        format!("{prefix}{}", self.identifier)
    }
}

pub struct HttpHook {
    pub id: u64,
    pub method: String,
    pub pattern: String,
    pub request: c_int,
    pub response: c_int,
    pub failed: c_int,
    pub expired: c_int,
    pub required: bool,
}

#[derive(Clone, Copy)]
pub struct OutgoingTransform {
    pub reference: c_int,
    pub required: bool,
}

#[derive(Clone)]
pub struct Timer {
    pub callback: Callback,
    pub interval: i64,
    pub delay: i64,
    pub idle_deadline: Option<std::time::Instant>,
}

pub struct Decorator {
    pub target: crate::enums::Target,
    pub reference: c_int,
    pub registration: u64,
    pub press: Option<c_int>,
}

#[derive(Default)]
pub struct Plugin {
    pub package: Package,
    pub permissions: BTreeSet<Capability>,
    pub used_permissions: BTreeSet<Capability>,
    pub missed_settings: BTreeSet<String>,
    pub errors: i32,
    pub slow_calls: u32,
    pub refused: bool,
    pub has_played: bool,
    pub refusals: BTreeSet<String>,
    pub failed: bool,
    pub last_error: String,
    pub last_trace: String,
    pub started: Option<started::Started>,
    pub signed: bool,
    pub enabled: bool,
    pub internal: bool,
    pub sandbox: Option<core::ptr::NonNull<Sandbox>>,
    pub state: Option<core::ptr::NonNull<State>>,
    pub switches: Vec<Switch>,
    pub settings_buttons: Vec<SettingsButton>,
    pub composer_buttons: Vec<ComposerButton>,
    pub settings_notices: Vec<SettingsNotice>,
    pub text_settings: Vec<TextSetting>,
    pub setting_count: usize,
    pub decorators: Vec<Decorator>,
    pub relabelers: Vec<(crate::enums::Target, c_int)>,
    pub motion_off: Vec<crate::wire::motion::Motion>,
    pub text_stylers: Vec<c_int>,
    pub text_rules: Vec<std::sync::Arc<rules::TextRule>>,
    pub sheet_stylers: Vec<c_int>,
    pub outgoing_message_transforms: Vec<OutgoingTransform>,
    pub media_save_handlers: Vec<c_int>,
    pub composer_decorators: Vec<c_int>,
    pub message_background_decorators: Vec<c_int>,
    pub node_patches: Vec<NodePatch>,
    pub node_inserts: Vec<NodeInsert>,
    pub profile_tabs: Vec<crate::wire::profile_tabs::Registered>,
    pub regions: Vec<crate::wire::regions::Registered>,
    pub row_orders: Vec<crate::wire::row_order::RowOrder>,
    pub message_actions: Vec<MessageAction>,
    pub menu_actions: Vec<MessageAction>,
    pub network_requests: BTreeMap<u64, Callback>,
    pub discord_requests: BTreeSet<u64>,
    pub timers: BTreeMap<u64, Timer>,
    pub web_auth_requests: BTreeMap<u64, Callback>,
    pub confirm_requests: BTreeMap<u64, Callback>,
    pub date_requests: BTreeMap<u64, Callback>,
    pub registrations: registrations::Registrations,
    pub phoenix_calls: BTreeMap<u64, Callback>,
    pub key_commands: BTreeMap<u64, keys::KeyBinding>,
    pub edit_requests: BTreeMap<u64, Callback>,
    pub sheets: BTreeMap<u64, Callback>,
    pub toasts: BTreeMap<u64, Callback>,
    pub file_picks: BTreeMap<u64, Callback>,
    pub captures: BTreeMap<u64, Callback>,
    pub file_shares: BTreeMap<u64, Callback>,
    pub background_works: BTreeMap<u64, background_work::BackgroundJob>,
    pub image_conversions: BTreeMap<u64, Callback>,
    pub upload_reads: BTreeMap<u64, Callback>,
    pub event_callbacks: BTreeMap<u64, EventCallback>,
    pub event_mask: u64,
    pub bus_subscriptions: BTreeMap<u64, bus::Subscription>,
    pub exposed_apis: BTreeMap<String, c_int>,
    pub http_hooks: Vec<HttpHook>,
    pub message_layers: Vec<message_layers::Layer>,
    pub send_previews: Vec<c_int>,
    pub required_hooks: Vec<required_hooks::RequiredHook>,
    pub image_rewriters: Vec<(String, c_int)>,
    pub text_transforms: Vec<c_int>,
    pub drawing: drawing::Drawing,
    pub commands: Vec<commands::Command>,
    pub control_handlers: Vec<controls::Handler>,
    pub live_views: Vec<live::View>,
    pub web_scripts: Vec<web_scripts::WebScript>,
}

impl Plugin {
    pub fn rewrites_message_text(&self) -> bool {
        !self.text_transforms.is_empty() || self.styles_text()
    }

    pub fn styles_text(&self) -> bool {
        !self.text_stylers.is_empty() || !self.text_rules.is_empty()
    }

    pub fn identifier(&self) -> &str {
        &self.package.identifier
    }

    pub fn state(&self) -> *mut State {
        self.state
            .map_or(core::ptr::null_mut(), core::ptr::NonNull::as_ptr)
    }

    /// The plugin's Lua state, while it has one.
    pub fn lua(&self) -> Option<Lua> {
        // SAFETY: `state` is set from the plugin's sandbox when it starts and cleared before the
        // sandbox is freed, so a present state is live, and callers drop the handle within the call.
        self.state
            .map(|state| unsafe { Lua::from_raw(state.as_ptr()) })
    }

    pub fn running(&self) -> bool {
        self.state.is_some() && !self.failed
    }

    pub fn activates_on_event(&self) -> bool {
        !self.package.activate_on.is_empty()
    }

    pub fn dormant(&self) -> bool {
        self.enabled
            && self.activates_on_event()
            && !self.running()
            && !self.failed
            && !permission_prompt::starts_after_answer(self.identifier())
    }

    pub fn reset_health(&mut self) {
        self.errors = 0;
        self.slow_calls = 0;
        self.refused = false;
        self.refusals.clear();
        self.failed = false;
        self.last_error.clear();
        self.last_trace.clear();
    }

    pub fn mark_failed(&mut self) -> bool {
        if self.failed {
            return false;
        }

        self.failed = true;

        true
    }

    pub fn record_error(&mut self, stage: &str, message: &str) -> bool {
        self.last_error = format!("{stage}: {message}");
        self.errors += 1;

        self.errors >= MAX_ERRORS && self.mark_failed()
    }

    pub fn string_key(&self, id: i64) -> Option<String> {
        usize::try_from(id)
            .ok()
            .and_then(|index| self.package.string_ids.get(index))
            .cloned()
    }

    pub fn translate(&self, key: &str, values: &[(String, String)]) -> String {
        let count = plural_count(values);
        let own = self.package.locale.as_str();
        let fallback = plugin_package::STRING_ID_LOCALE;
        let (locale, text) = plural_form(&self.package.strings, own, key, count)
            .map(|text| (own, text))
            .or_else(|| {
                plural_form(&self.package.fallback_strings, fallback, key, count)
                    .map(|text| (fallback, text))
            })
            .unwrap_or((fallback, key));

        plugin_package::fill_placeholders(locale, text, values)
    }
}

fn plural_count(values: &[(String, String)]) -> Option<f64> {
    values
        .iter()
        .find(|(name, _)| name == "count")
        .and_then(|(_, value)| value.parse::<f64>().ok())
}

fn plural_form<'a>(
    strings: &'a BTreeMap<String, String>,
    locale: &str,
    key: &str,
    count: Option<f64>,
) -> Option<&'a str> {
    let plural = count.and_then(|count| {
        let category = crate::support::locale_format::plural_category(locale, count);

        strings
            .get(&format!("{key}.{category}"))
            .or_else(|| strings.get(&format!("{key}.{}", plugin_package::PLURAL_FALLBACK)))
    });

    plural.or_else(|| strings.get(key)).map(String::as_str)
}

pub type PlatformCall = unsafe fn(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
) -> crate::support::bridge::AstralRustString;

#[derive(Default)]
pub struct Config {
    pub preferred_languages: Vec<String>,
    pub storage_path: String,
    pub discord_directory: String,
    pub resource_directory: String,
    pub internal_plugins: bool,
    pub ask_permissions: bool,
}

#[derive(Default)]
pub struct Host {
    pub plugins: Vec<*mut Plugin>,
    pub store: usize,
    pub started: bool,
    pub directories: Vec<String>,
    pub start_enabled: bool,
    pub only: Option<BTreeSet<String>>,
    pub config: Config,
    pub displayed_texts: BTreeMap<u64, (String, String, String)>,
    pub menu_channel: u64,
    pub menu_message: u64,
    pub menu_media: Vec<String>,
    pub popover_title: String,
    pub popover_channel: String,
    pub popover_guild: String,
    pub popover_user: String,
    pub current_user_id: String,
    pub code_block_code: HashMap<String, String>,
    pub typed_inputs: HashMap<String, String>,
}

struct HostCell(UnsafeCell<Option<Host>>);

unsafe impl Sync for HostCell {}

static HOST: HostCell = HostCell(UnsafeCell::new(None));
static PLATFORM: Mutex<Option<PlatformCall>> = Mutex::new(None);
pub static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);
pub static NEXT_MESSAGE_ACTION: AtomicU64 = AtomicU64::new(1);
pub static NEXT_INSERT: AtomicU64 = AtomicU64::new(1);
static REDRAW_AFTER_BUSY: AtomicBool = AtomicBool::new(false);

pub fn host() -> &'static mut Host {
    unsafe { (*HOST.0.get()).get_or_insert_with(Host::default) }
}

/// The loaded addon at an address, if it is still loaded.
pub(crate) fn running_at(address: usize) -> Option<*mut Plugin> {
    host()
        .plugins
        .iter()
        .copied()
        .find(|plugin| plugin.addr() == address)
}

pub fn plugins() -> Vec<*mut Plugin> {
    host().plugins.clone()
}

static LISTENED_EVENTS: AtomicU64 = AtomicU64::new(0);
const _: () = assert!(crate::enums::Event::COUNT <= u64::BITS as usize);

pub const fn event_bit(event: crate::enums::Event) -> u64 {
    1 << event as u8
}

pub fn listening(event: crate::enums::Event) -> bool {
    LISTENED_EVENTS.load(Ordering::Acquire) & event_bit(event) != 0
}

pub fn any_listening(event: crate::enums::Event, wants: impl Fn(&Plugin) -> bool) -> bool {
    host().plugins.iter().any(|plugin| {
        let plugin = unsafe { &**plugin };
        plugin.event_mask & event_bit(event) != 0 && wants(plugin)
    })
}

pub fn listening_plugins(event: crate::enums::Event) -> Vec<*mut Plugin> {
    host()
        .plugins
        .iter()
        .copied()
        .filter(|plugin| unsafe { (**plugin).event_mask } & event_bit(event) != 0)
        .collect()
}

pub fn refresh_event_mask(plugin: &mut Plugin) {
    plugin.event_mask = plugin
        .event_callbacks
        .values()
        .fold(0, |mask, callback| mask | event_bit(callback.event));
    let listened = host()
        .plugins
        .iter()
        .fold(0, |mask, other| mask | unsafe { (**other).event_mask });
    LISTENED_EVENTS.store(listened | plugin.event_mask, Ordering::Release);
}

pub struct UnusedPermissions {
    pub id: String,
    pub name: String,
    pub unused: Vec<&'static str>,
}

pub fn unused_permissions() -> Vec<UnusedPermissions> {
    plugins()
        .into_iter()
        .filter_map(|plugin| unsafe { plugin.as_ref() })
        .filter(|plugin| !plugin.internal && plugin.running())
        .map(|plugin| UnusedPermissions {
            id: plugin.package.identifier.clone(),
            name: plugin.package.name.clone(),
            unused: plugin
                .permissions
                .difference(&plugin.used_permissions)
                .map(|capability| capability.value())
                .collect(),
        })
        .filter(|report| !report.unused.is_empty())
        .collect()
}

pub fn next_request() -> u64 {
    let request = NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);

    if request == 0 {
        NEXT_REQUEST.fetch_add(1, Ordering::Relaxed)
    } else {
        request
    }
}

pub fn find(identifier: &str) -> Option<*mut Plugin> {
    host()
        .plugins
        .iter()
        .copied()
        .find(|plugin| unsafe { (**plugin).identifier() } == identifier)
}

pub enum Platform {
    Missing,
    Threw,
    Value(Value),
}

fn dispatch_gateway(message: &str) -> bool {
    platform_flag(crate::host::platform_call::Call::DispatchGateway { message })
}

pub fn set_platform(call: Option<PlatformCall>) {
    crate::discord::settings_override::on_dispatch(dispatch_gateway);
    *PLATFORM
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = call;
}

pub fn platform(call: platform_call::Call) -> Platform {
    let Some(host) = *PLATFORM
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    else {
        return Platform::Missing;
    };

    let method = call.method().name();
    let arguments = crate::support::platform_codec::encode_arguments(&call.arguments());
    let reply = crate::support::bridge::take(unsafe {
        host(
            method.as_ptr().cast(),
            method.len(),
            arguments.as_ptr().cast(),
            arguments.len(),
        )
    });

    match crate::support::platform_codec::decode_reply(&reply) {
        crate::support::platform_codec::Reply::Missing => Platform::Missing,
        crate::support::platform_codec::Reply::Threw => Platform::Threw,
        crate::support::platform_codec::Reply::Value(argument) => {
            Platform::Value(crate::support::platform_codec::reply_value(argument))
        }
    }
}

pub fn platform_value(call: platform_call::Call) -> Option<Value> {
    match platform(call) {
        Platform::Value(value) => Some(value),
        _ => None,
    }
}

pub fn platform_flag(call: platform_call::Call) -> bool {
    matches!(platform(call), Platform::Value(Value::Bool(true)))
}

pub fn platform_has(method: platform_call::Method) -> bool {
    !matches!(
        platform(crate::host::platform_call::Call::Has { method }),
        Platform::Value(Value::Bool(false)) | Platform::Missing
    )
}

pub fn developer_log(line: &str) {
    platform(crate::host::platform_call::Call::DeveloperLog { line });
}

/// Changes whenever what addons answer may have changed, such as when one is turned on or off.
pub fn answers_edition() -> u64 {
    drawing::edition()
}

pub fn refresh_decorations() {
    drawing::outdate_answers();
    redraw();
}

/// Draws everything again although nothing the callbacks answer from has changed.
pub(crate) fn redraw() {
    nodes::forget_decorations();
    platform(crate::host::platform_call::Call::RefreshDecorations);
}

/// Draws the parts a scope names again, with answers worked out anew.
pub fn redraw_parts(scope: crate::wire::refresh_scope::Scope) {
    drawing::outdate_answers();
    nodes::forget_decorations_in(&scope);
    crate::wire::refresh_scope::narrow(scope);
    platform(crate::host::platform_call::Call::RefreshParts);
}

/// Asks again what an addon was too busy to answer. The known answers still hold: working them all out anew would keep
/// the addons busy, and the next drawing would end up here again.
pub fn redraw_after_busy() {
    if REDRAW_AFTER_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }

    crate::support::executor::after(std::time::Duration::from_millis(250), || {
        REDRAW_AFTER_BUSY.store(false, Ordering::SeqCst);
        crate::wire::patch::refresh_all_node_patches();
        crate::wire::refresh_scope::widen();
        platform(crate::host::platform_call::Call::RefreshParts);
    });
}

pub fn with_store<T>(fallback: T, work: impl FnOnce(&mut Store) -> T) -> T {
    let handle = host().store as *const AstralSettingsHandle;

    match unsafe { crate::support::settings_store::store(handle) } {
        Some(mut store) => work(&mut store),
        None => fallback,
    }
}

fn revoked_permissions_key(plugin: &str) -> String {
    format!("{plugin}.revoked-permissions")
}

pub fn revoked_permissions(plugin: &str) -> Vec<String> {
    stored(&revoked_permissions_key(plugin))
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|permission| permission.as_str().map(str::to_owned))
        .collect()
}

pub fn set_permission_revoked(plugin: &str, permission: &str, revoked: bool) {
    let _held = lock();
    let mut permissions = revoked_permissions(plugin);
    permissions.retain(|known| known != permission);

    if revoked {
        permissions.push(permission.to_owned());
    }

    if revoked && permission == Capability::DiscordApi.value() {
        authorize::forget_approvals(plugin);
    }

    permissions.sort();
    store_now([
        (revoked_permissions_key(plugin), json!(permissions)),
        always_permission(plugin, permission, !revoked),
    ]);
}

fn always_permissions_key(plugin: &str) -> String {
    format!("{plugin}.granted-permissions")
}

pub fn always_permissions(plugin: &str) -> Vec<String> {
    stored(&always_permissions_key(plugin))
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|permission| permission.as_str().map(str::to_owned))
        .collect()
}

fn always_permission(plugin: &str, permission: &str, always: bool) -> (String, Value) {
    let mut permissions = always_permissions(plugin);
    permissions.retain(|known| known != permission);

    if always {
        permissions.push(permission.to_owned());
    }

    permissions.sort();

    (always_permissions_key(plugin), json!(permissions))
}

pub fn set_permission_always(plugin: &str, permission: &str, always: bool) {
    let _held = lock();
    store_now([always_permission(plugin, permission, always)]);
}

fn allowed_permissions(package: &Package) -> BTreeSet<Capability> {
    let revoked = revoked_permissions(&package.identifier);

    package
        .permissions
        .iter()
        .filter(|permission| !revoked.contains(permission))
        .filter_map(|permission| Capability::parse(permission))
        .collect()
}

pub fn composer_pill_key(plugin: &str, key: &str) -> String {
    format!("{plugin}.composer-pill.{key}")
}

pub fn composer_in_pill(plugin: &str, key: &str) -> bool {
    stored_bool(&composer_pill_key(plugin, key), false)
}

pub fn set_composer_in_pill(plugin: &str, key: &str, pill: bool) {
    store(&composer_pill_key(plugin, key), Value::Bool(pill));
}

pub fn setting_key(plugin: &Plugin, key: &str) -> String {
    format!("{}.setting.{key}", plugin.identifier())
}

pub fn stored(key: &str) -> Option<Value> {
    with_store(None, |store| store.get("plugins", key))
}

fn forget_stored(key: &str) {
    with_store((), |store| store.remove("plugins", key));
    save_store_soon();
}

/// What a setting reads as right now: the exception that applies, or else what the user chose.
pub fn setting_value(key: &str) -> Option<Value> {
    exceptions::value(key).or_else(|| stored(key))
}

pub fn stored_string(key: &str, fallback: &str) -> String {
    stored(key)
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| fallback.to_owned())
}

pub fn stored_bool(key: &str, fallback: bool) -> bool {
    stored(key)
        .and_then(|value| value.as_bool())
        .unwrap_or(fallback)
}

pub fn stored_number(key: &str, fallback: f64) -> f64 {
    stored(key)
        .and_then(|value| value.as_f64())
        .unwrap_or(fallback)
}

/// Keeps a value and saves it shortly, together with others that change until then.
pub fn store(key: &str, value: Value) {
    stored_marks::forget_setting(key);

    if with_store(false, |store| store.set("plugins", key, value)) {
        save_store_soon();
    }
}

fn save_store_soon() {
    unsafe { crate::support::settings_store::save_soon(host().store as *const _) };
}

/// Keeps values and returns once they are saved, for what has to hold even if Discord ends right after.
fn store_now(values: impl IntoIterator<Item = (String, Value)>) {
    with_store((), |store| {
        for (key, value) in values {
            store.set("plugins", &key, value);
        }

        store.save();
    });
}

pub fn stepped_number(entry: &Switch, value: f64) -> f64 {
    let clamped = value.max(entry.minimum).min(entry.maximum);
    let steps = ((clamped - entry.minimum) / entry.step).round();

    entry.maximum.min(entry.minimum + steps * entry.step)
}

pub fn record_failure(plugin: &Plugin) {
    if plugin.last_error.is_empty() {
        crate::support::log::log(
            crate::support::log::ERROR,
            "plugin",
            &format!("{} stopped without an error to report", plugin.identifier()),
        );
        return;
    }

    if api::is_refusal(&plugin.last_error) {
        return;
    }

    platform(crate::host::platform_call::Call::RecordFailure {
        identifier: plugin.identifier(),
        name: &plugin.package.name,
        error: &plugin.last_error,
        trace: &plugin.last_trace,
    });
}

pub(crate) fn mark_failed(plugin: *mut Plugin) {
    let plugin = unsafe { &mut *plugin };

    if plugin.mark_failed() {
        record_failure(plugin);
    }
}

/// Notes a call refused for a permission the user withheld or still has to allow, once per message: it is no bug, so it
/// neither counts towards stopping the plugin nor becomes a crash report.
fn note_refusal(plugin: &mut Plugin, stage: &str, message: &str) {
    plugin.last_error = format!("{stage}: {message}");
    plugin.refused = true;

    if plugin.refusals.insert(message.to_owned()) {
        let line = format!("{} {}", plugin.identifier(), plugin.last_error);
        crate::support::log::log(crate::support::log::INFO, "plugin", &line);
        developer_log(&line);
    }
}

pub(crate) fn report(plugin: *mut Plugin, stage: &str, message: &str) {
    report_started(plugin, stage, message, None, None);
}

fn report_started(
    plugin: *mut Plugin,
    stage: &str,
    message: &str,
    started: Option<&started::Started>,
    trace: Option<String>,
) {
    let plugin = unsafe { &mut *plugin };

    if api::is_refusal(message) {
        note_refusal(plugin, stage, message);
        return;
    }

    let mut message = suggestions::with_api_hint(message).to_string();

    if let Some(started) = started.and_then(|started| started.place.as_deref()) {
        message.push_str(&format!(" (started at {started})"));
    }

    let failed_now = plugin.record_error(stage, &message);
    plugin.last_trace = trace.unwrap_or_default();
    crate::support::log::log(
        crate::support::log::ERROR,
        "plugin",
        &format!("{} {}", plugin.identifier(), plugin.last_error),
    );
    developer_log(&format!(
        "{} error: {}",
        plugin.identifier(),
        [plugin.last_error.as_str(), plugin.last_trace.as_str()]
            .join("\n")
            .trim_end()
    ));

    if failed_now {
        record_failure(plugin);
    }
}

/// Pauses a plugin whose callbacks keep Discord waiting: one over five seconds, or two over one.
fn guard_against_freezes(plugin: *mut Plugin, stage: &str, held: std::time::Duration) {
    let plugin = unsafe { &mut *plugin };

    match freeze::verdict(plugin.slow_calls, held) {
        freeze::Verdict::Fine => {}
        freeze::Verdict::Slow => plugin.slow_calls += 1,
        freeze::Verdict::Pause => {
            plugin.slow_calls = 0;
            plugin.last_error = freeze::message(stage, held);
            plugin.last_trace.clear();
            crate::support::log::log(
                crate::support::log::ERROR,
                "plugin",
                &format!("{} {}", plugin.identifier(), plugin.last_error),
            );

            if plugin.mark_failed() {
                record_failure(plugin);
                announce_pause(plugin, stage, held);
            }
        }
    }
}

fn announce_pause(plugin: &Plugin, stage: &str, held: std::time::Duration) {
    let title = crate::support::translations::tr_with(
        "ASTRAL_PLUGIN_PAUSED_FOR_FREEZING",
        &[("plugin", plugin.package.name.clone())],
    );
    let content = crate::support::translations::tr_with(
        "ASTRAL_PLUGIN_PAUSED_FOR_FREEZING_DETAIL",
        &[
            ("part", stage.to_owned()),
            ("seconds", format!("{:.1}", held.as_secs_f64())),
        ],
    );
    platform(crate::host::platform_call::Call::ShowToast {
        toast: 0,
        spec: &json!({"title": title, "content": content}),
    });
}

fn trace_enter(identifier: &str) {
    unsafe {
        crate::plugins::trace::astral_trace_enter(identifier.as_ptr().cast(), identifier.len())
    };
}

fn trace_enter_stage(identifier: &str, stage: &str) {
    unsafe {
        crate::plugins::trace::astral_trace_enter_stage(
            identifier.as_ptr().cast(),
            identifier.len(),
            stage.as_ptr().cast(),
            stage.len(),
        )
    };
}

fn trace_leave() {
    crate::plugins::trace::astral_trace_leave();
}

const ANSWER_DEPTH: usize = 4;
const LOWEST_COLOR: i64 = 0x0100_0000;

fn note_answer(lua: &mut Lua, owner: &str, stage: &str, depth: usize) {
    if lua.is_integer(-1) {
        let number = lua.to_integer(-1);

        if let Some(color) = u32::try_from(number)
            .ok()
            .filter(|_| number >= LOWEST_COLOR)
        {
            provenance::answered(owner, stage, provenance::Answer::Color(color), 0);
        }
    } else if lua.is_string(-1) {
        let origin = lua.origin_at(-1).id();

        if let Some(text) = lua.text(-1) {
            provenance::answered(owner, stage, provenance::Answer::Text(text), origin);
        }
    } else if lua.is_table(-1) && depth > 0 {
        lua.push_nil();

        while lua.next(-2) {
            note_answer(lua, owner, stage, depth - 1);
            lua.pop(1);
        }
    }
}

const SETUP_STAGES: [&str; 3] = ["prelude", "settings schema", "type checks"];

pub(crate) fn call(plugin: *mut Plugin, arguments: c_int, results: c_int, stage: &str) -> bool {
    call_started(plugin, None, arguments, results, stage)
}

/// Calls like `call`; an error then says where the work was started.
pub(crate) fn call_started(
    plugin: *mut Plugin,
    started: Option<&started::Started>,
    arguments: c_int,
    results: c_int,
    stage: &str,
) -> bool {
    if text_origins::is_on() && !SETUP_STAGES.contains(&stage) {
        text_origins::hand_over(unsafe { &*plugin }, arguments, stage);
    }

    run_stage(plugin, started, results, stage, |sandbox| {
        match sandbox.call(arguments, results) {
            Some(message) => Ran::Failed(message),
            None => Ran::Finished,
        }
    }) == Stage::Finished
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Finished,
    Paused,
    Failed,
}

/// Runs a part of a plugin with everything that watches over it, and reports its error.
pub(crate) fn run_stage(
    plugin: *mut Plugin,
    started: Option<&started::Started>,
    results: c_int,
    stage: &str,
    work: impl FnOnce(&mut Sandbox) -> Ran,
) -> Stage {
    let (identifier, sandbox) = unsafe { ((*plugin).identifier().to_owned(), (*plugin).sandbox) };

    let Some(sandbox) = sandbox else {
        return Stage::Failed;
    };

    unsafe { (*plugin).refused = false };
    trace_enter_stage(&identifier, stage);
    let observed = unsafe { !(*plugin).signed } && !SETUP_STAGES.contains(&stage);

    if observed {
        activity::enter(&identifier, stage);
    }

    let _interval = crate::support::system_trace::interval(|| format!("{identifier} {stage}"));
    let began = std::time::Instant::now();

    if stage != timers::IDLE_STAGE {
        timers::note_activity(began);
    }

    let cpu_before = freeze::thread_cpu_time();
    let outer = unsafe { core::mem::replace(&mut (*plugin).started, started.cloned()) };
    let ran = work(unsafe { &mut *sandbox.as_ptr() });
    unsafe { (*plugin).started = outer };
    let cpu_after = freeze::thread_cpu_time();
    let finished = std::time::Instant::now();
    crate::diagnostics::frame_blame::record_run(&identifier, stage, began, finished);
    trace_leave();

    if observed {
        let message = match &ran {
            Ran::Failed(message) => Some(String::from_utf8_lossy(message)),
            Ran::Finished | Ran::Paused => None,
        };

        activity::leave(unsafe { (*sandbox.as_ptr()).spent() }, message.as_deref());
    }

    guard_against_freezes(
        plugin,
        stage,
        freeze::held(finished - began, cpu_before, cpu_after),
    );

    match ran {
        Ran::Paused => Stage::Paused,
        Ran::Finished => {
            if results == 1 && provenance::is_on() {
                let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
                note_answer(&mut lua, &identifier, stage, ANSWER_DEPTH);
            }

            Stage::Finished
        }
        Ran::Failed(error) => {
            let trace = unsafe { (*sandbox.as_ptr()).take_trace() };
            report_started(
                plugin,
                stage,
                &String::from_utf8_lossy(&error),
                started,
                trace,
            );
            Stage::Failed
        }
    }
}

pub(crate) fn fail_and_stop(plugin: *mut Plugin) {
    mark_failed(plugin);
    stop_plugin(plugin);
}

thread_local! {
    static DRAWING: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Marks this thread as drawing Discord's screen while `work` runs, so that a plugin that fails
/// is only stopped once the draw has let go of its locks, and all its draw hooks share one wait for the lock.
pub fn while_drawing<T>(work: impl FnOnce() -> T) -> T {
    struct Restore {
        drawing: bool,
        patience: Option<std::time::Duration>,
    }

    impl Drop for Restore {
        fn drop(&mut self) {
            DRAWING.set(self.drawing);
            DRAW_PATIENCE.set(self.patience);
        }
    }

    let patience = DRAW_PATIENCE.get();

    let _restore = Restore {
        drawing: DRAWING.replace(true),
        patience,
    };

    DRAW_PATIENCE.set(patience.or_else(|| Some(lock_patience())));
    work()
}

/// Stops a plugin whose callback failed, unless it only ran into a permission it does not have.
pub(crate) fn callback_failed(plugin: *mut Plugin) {
    if DRAWING.get() {
        draw_failed(plugin);
        return;
    }

    if !refused(plugin) {
        fail_and_stop(plugin);
    }
}

/// Stops a plugin whose hook failed; a required one also when it only ran into a refused permission.
pub(crate) fn hook_failed(plugin: *mut Plugin, required: bool) {
    if required {
        unsafe { (*plugin).refused = false };
    }

    callback_failed(plugin);
}

/// Like `callback_failed` for a callback that draws. Stopping a plugin takes the locks a draw
/// holds, so the plugin is marked as failed at once and stopped on a worker.
pub(crate) fn draw_failed(plugin: *mut Plugin) {
    if refused(plugin) {
        return;
    }

    mark_failed(plugin);
    let identifier = unsafe { (*plugin).identifier().to_owned() };

    crate::support::executor::spawn(move || {
        let _held = lock();
        let failed = plugins().into_iter().find(|plugin| {
            let plugin = unsafe { &**plugin };
            plugin.identifier() == identifier && plugin.failed && plugin.state.is_some()
        });

        if let Some(plugin) = failed {
            stop_plugin(plugin);
        }
    });
}

fn refused(plugin: *mut Plugin) -> bool {
    let plugin = unsafe { &*plugin };
    plugin.refused && !plugin.failed
}

pub(crate) fn call_or_stop(
    plugin: *mut Plugin,
    arguments: c_int,
    results: c_int,
    stage: &str,
) -> bool {
    if call(plugin, arguments, results, stage) {
        return true;
    }

    callback_failed(plugin);

    false
}

pub fn trace_running() {
    let running: Vec<Vec<u8>> = plugins()
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).running() })
        .map(|plugin| unsafe { (*plugin).identifier().as_bytes().to_vec() })
        .collect();
    let joined = running.join(&0u8);

    unsafe {
        crate::plugins::trace::astral_trace_set_running(joined.as_ptr().cast(), joined.len())
    };
}

fn release_all(lua: Option<&mut Lua>, references: impl IntoIterator<Item = c_int>) {
    let Some(lua) = lua else { return };

    for reference in references {
        lua.release(reference);
    }
}

fn references(callbacks: BTreeMap<u64, Callback>) -> impl Iterator<Item = c_int> {
    callbacks.into_values().map(|callback| callback.reference)
}

pub(crate) fn stop_plugin(plugin: *mut Plugin) {
    halt(plugin);
    permission_prompt::forget(unsafe { (*plugin).identifier() });
}

/// Ends a start that needs an answer first; the answer starts the plugin again.
fn wait_for_answer(plugin: *mut Plugin) {
    halt(plugin);
    permission_prompt::forget_held(unsafe { (*plugin).identifier() });
}

/// Ends a plugin's Lua state but keeps the permission question it may be waiting on.
fn halt(plugin: *mut Plugin) {
    boundary::forget(plugin);
    picked_files::forget(unsafe { (*plugin).identifier() });
    background_holds::forget(unsafe { (*plugin).identifier() });
    let mut lua = unsafe { (*plugin).lua() };

    if let Some(lua) = &mut lua {
        let top = lua.top();
        lua.get_global("astral");

        if lua.is_table(-1) {
            lua.get_field(-1, "on_stop");

            if lua.is_function(-1) {
                lua.push_nil();
                lua.set_field(-3, "on_stop");
                call(plugin, 0, 0, "on_stop");
            } else {
                lua.pop(1);
            }

            lua.get_field(-1, "_close_tasks");

            if lua.is_function(-1) {
                call(plugin, 0, 0, "on_stop");
            }
        }

        lua.set_top(top);
    }

    switches::forget(unsafe { (*plugin).identifier() });

    let plugin_ref = unsafe { &mut *plugin };

    if core::mem::take(&mut plugin_ref.has_played) {
        api::stop_sounds(plugin_ref, None);
    }

    let timers = core::mem::take(&mut plugin_ref.timers);
    release_all(
        lua.as_mut(),
        timers.values().map(|timer| timer.callback.reference),
    );

    for (request, callback) in core::mem::take(&mut plugin_ref.network_requests) {
        if !authorize::forget(request)
            && !rooms::forget(request)
            && !sockets::close(request)
            && shared_gets::leave(request)
        {
            platform(crate::host::platform_call::Call::CancelNetworkRequest { request });
        }

        release_all(lua.as_mut(), [callback.reference]);
    }

    for (request, job) in core::mem::take(&mut plugin_ref.background_works) {
        platform(crate::host::platform_call::Call::EndWork {
            request,
            success: false,
        });
        release_all(lua.as_mut(), job.references());
    }

    for (sheet, callback) in core::mem::take(&mut plugin_ref.sheets) {
        platform(crate::host::platform_call::Call::CloseSheet { sheet });
        release_all(lua.as_mut(), [callback.reference]);
    }

    if crate::discord::settings_override::clear_plugin(plugin_ref.identifier()) {
        crate::discord::settings_override::redispatch();
    }

    for (toast, callback) in core::mem::take(&mut plugin_ref.toasts) {
        platform(crate::host::platform_call::Call::CloseToast { toast });
        release_all(lua.as_mut(), [callback.reference]);
    }

    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.confirm_requests)),
    );
    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.date_requests)),
    );
    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.phoenix_calls)),
    );

    let key_commands = core::mem::take(&mut plugin_ref.key_commands);

    if !key_commands.is_empty() {
        release_all(
            lua.as_mut(),
            key_commands.into_values().map(|binding| binding.reference),
        );
        keys::publish();
    }

    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.edit_requests)),
    );
    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.file_shares)),
    );
    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.image_conversions)),
    );
    release_all(
        lua.as_mut(),
        references(core::mem::take(&mut plugin_ref.upload_reads)),
    );

    for (request, callback) in core::mem::take(&mut plugin_ref.web_auth_requests) {
        platform(crate::host::platform_call::Call::CancelWebAuth { request });
        release_all(lua.as_mut(), [callback.reference]);
    }

    for (request, callback) in core::mem::take(&mut plugin_ref.file_picks) {
        platform(crate::host::platform_call::Call::CancelFilePick { request });
        release_all(lua.as_mut(), [callback.reference]);
    }

    release_all(
        lua.as_mut(),
        capture::cancel_all(core::mem::take(&mut plugin_ref.captures)),
    );

    crate::host::http::release_hooks(plugin);
    message_layers::release(plugin);
    let plugin_ref = unsafe { &mut *plugin };
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.image_rewriters)
            .into_iter()
            .map(|(_, reference)| reference),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.commands)
            .into_iter()
            .flat_map(|command| command.references().collect::<Vec<_>>()),
    );
    plugin_ref.web_scripts.clear();

    if plugin_ref.rewrites_message_text() {
        crate::wire::message_text::astral_wire_invalidate_transforms();
    }

    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.text_transforms),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.drawing).into_references(),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.event_callbacks)
            .into_values()
            .map(|callback| callback.reference),
    );
    refresh_event_mask(plugin_ref);
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.bus_subscriptions)
            .into_values()
            .map(|subscription| subscription.reference),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.exposed_apis).into_values(),
    );
    shared_data::forget(plugin_ref.identifier());
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.message_actions)
            .into_iter()
            .map(|action| action.reference),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.menu_actions)
            .into_iter()
            .map(|action| action.reference),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.outgoing_message_transforms)
            .into_iter()
            .map(|transform| transform.reference),
    );
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.media_save_handlers),
    );
    release_all(lua.as_mut(), core::mem::take(&mut plugin_ref.send_previews));
    release_all(
        lua.as_mut(),
        core::mem::take(&mut plugin_ref.live_views)
            .iter()
            .flat_map(live::View::references),
    );

    if let Some(sandbox) = plugin_ref.sandbox.take() {
        drop(unsafe { Box::from_raw(sandbox.as_ptr()) });
    }

    plugin_ref.state = None;
    plugin_ref.switches.clear();
    plugin_ref.text_settings.clear();
    plugin_ref.settings_buttons.clear();
    plugin_ref.composer_buttons.clear();
    plugin_ref.settings_notices.clear();
    plugin_ref.setting_count = 0;
    plugin_ref.registrations = registrations::Registrations::default();
    plugin_ref.decorators.clear();
    nodes::drop_decorations();
    plugin_ref.relabelers.clear();
    plugin_ref.control_handlers.clear();
    plugin_ref.motion_off.clear();
    sync_motion();
    plugin_ref.text_stylers.clear();
    plugin_ref.text_rules.clear();
    plugin_ref.sheet_stylers.clear();
    plugin_ref.composer_decorators.clear();
    plugin_ref.message_background_decorators.clear();
    plugin_ref.node_patches.clear();
    taps::forget_plugin(plugin_ref.identifier());
    intents::forget_plugin(plugin_ref.identifier());
    motion::forget_plugin(plugin_ref.identifier());
    conflicts::forget(plugin_ref.identifier());
    colors::forget(plugin_ref.identifier());
    sync_patch_prefixes();
    let plugin_ref = unsafe { &mut *plugin };
    plugin_ref.node_inserts.clear();
    plugin_ref.profile_tabs.clear();
    plugin_ref.regions.clear();
    plugin_ref.row_orders.clear();
    sync_insert_prefixes();
    sync_profile_tabs();
    regions::sync_regions();
    row_order::sync_row_orders();
    voice::note_running_plugins();
    trace_running();
}

fn sync_prefixes(
    collect: impl Fn(&Plugin) -> Vec<String>,
    apply: unsafe fn(*const *const c_char, usize),
) {
    sync_prefixes_with(collect, Vec::new(), apply);
}

fn sync_prefixes_with(
    collect: impl Fn(&Plugin) -> Vec<String>,
    mut prefixes: Vec<String>,
    apply: unsafe fn(*const *const c_char, usize),
) {
    for plugin in plugins() {
        let plugin = unsafe { &*plugin };

        if !plugin.running() {
            continue;
        }

        for prefix in collect(plugin) {
            if !prefixes.contains(&prefix) {
                prefixes.push(prefix);
            }
        }
    }

    let owned: Vec<std::ffi::CString> = prefixes
        .into_iter()
        .filter_map(|prefix| std::ffi::CString::new(prefix).ok())
        .collect();
    let pointers: Vec<*const c_char> = owned.iter().map(|prefix| prefix.as_ptr()).collect();
    unsafe { apply(pointers.as_ptr(), pointers.len()) };
}

pub fn is_node_path(kind: &str) -> bool {
    let steps = kind.as_bytes();

    crate::wire::relative::is_relative(steps)
        || (!steps.is_empty()
            && steps
                .iter()
                .all(|step| crate::wire::relative::is_step(*step)))
}

fn wire_patch_prefix(patch: &NodePatch) -> String {
    if is_node_path(&patch.kind) {
        format!("{}{PATCH_PATH_SEPARATOR}{}", patch.prefix, patch.kind)
    } else {
        patch.prefix.clone()
    }
}

pub fn sync_patch_prefixes() {
    sync_prefixes_with(
        |plugin| plugin.node_patches.iter().map(wire_patch_prefix).collect(),
        theme_elements::prefixes(),
        crate::wire::patch::astral_wire_set_patch_prefixes,
    );
}

fn wire_insert_prefix(insert: &NodeInsert) -> String {
    if is_node_path(&insert.kind) {
        format!("{}{INSERT_PATH_SEPARATOR}{}", insert.prefix, insert.kind)
    } else {
        insert.prefix.clone()
    }
}

/// What each running addon patches and inserts at: its id, the start of an element's id and the
/// type or path after it.
pub fn node_selectors() -> Vec<(String, String, String)> {
    plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running())
        .flat_map(|plugin| {
            let patches = plugin
                .node_patches
                .iter()
                .map(|patch| (&patch.prefix, &patch.kind));
            let inserts = plugin
                .node_inserts
                .iter()
                .map(|insert| (&insert.prefix, &insert.kind));

            patches.chain(inserts).map(|(prefix, kind)| {
                (plugin.identifier().to_owned(), prefix.clone(), kind.clone())
            })
        })
        .collect()
}

pub fn sync_insert_prefixes() {
    sync_prefixes(
        |plugin| plugin.node_inserts.iter().map(wire_insert_prefix).collect(),
        crate::wire::insert::astral_wire_set_insert_prefixes,
    );
}

pub fn sync_motion() {
    let disabled: Vec<crate::wire::motion::Motion> = plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running())
        .flat_map(|plugin| plugin.motion_off.iter().copied())
        .collect();
    crate::wire::motion::set_disabled(&disabled);
}

pub fn sync_profile_tabs() {
    let registered = plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running())
        .flat_map(|plugin| plugin.profile_tabs.iter().cloned())
        .collect();
    crate::wire::profile_tabs::set_registered(registered);
}

pub(crate) fn runnable(plugin: &Plugin) -> bool {
    plugin.signed
        || with_store(false, |store| {
            store.get_boolean("astral", "developer-mode", false)
        })
}

fn missing_dependency(plugin: &Plugin) -> Option<String> {
    plugin
        .package
        .depends
        .iter()
        .find(|dependency| !satisfied(dependency))
        .map(crate::plugins::dependency::Dependency::describe)
}

fn satisfied(dependency: &crate::plugins::dependency::Dependency) -> bool {
    find(&dependency.id).is_some_and(|owner| {
        let owner = unsafe { &*owner };
        runnable(owner) && dependency.accepts(&owner.package.version)
    })
}

/// Limits which addons may run, whatever their switches say, or lifts the limit.
pub fn run_only(identifiers: Option<BTreeSet<String>>) {
    let _held = lock();
    host().only = identifiers;
}

fn may_run(plugin: &Plugin) -> bool {
    plugin.internal
        || host()
            .only
            .as_ref()
            .is_none_or(|only| only.contains(plugin.identifier()))
}

fn needs_of(plugin: &Plugin) -> impl Iterator<Item = String> {
    let provided = plugin
        .package
        .uses
        .iter()
        .filter_map(|spec| plugin_apis::provider_of(spec))
        .map(|provider| unsafe { (*provider).identifier().to_owned() });

    plugin
        .package
        .depends
        .iter()
        .map(|dependency| dependency.id.clone())
        .chain(provided)
}

fn all_needs_of(plugin: &Plugin) -> Vec<String> {
    let mut needs: Vec<String> = Vec::new();
    let mut waiting: Vec<String> = needs_of(plugin).collect();

    while let Some(need) = waiting.pop() {
        if need == plugin.identifier() || needs.contains(&need) {
            continue;
        }

        if let Some(needed) = find(&need) {
            waiting.extend(needs_of(unsafe { &*needed }));
        }

        needs.push(need);
    }

    needs.sort();
    needs
}

/// The addons that are switched on, each with everything it can't run without.
pub fn enabled_with_needs() -> Vec<(String, Vec<String>)> {
    let _held = lock();

    plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| {
            plugin.enabled && !plugin.internal && !plugin.package.library && runnable(plugin)
        })
        .map(|plugin| (plugin.identifier().to_owned(), all_needs_of(plugin)))
        .collect()
}

pub(crate) fn start_plugin(plugin: *mut Plugin) -> bool {
    if !may_run(unsafe { &*plugin }) {
        return false;
    }

    if !runnable(unsafe { &*plugin }) {
        stop_plugin(plugin);
        let plugin = unsafe { &mut *plugin };
        plugin.failed = true;
        plugin.last_error = crate::runtime::runtime()
            .and_then(|runtime| runtime.unsigned_reason(plugin.identifier()))
            .unwrap_or_else(|| {
                "unsigned; turn on developer mode in astral's settings to run it".into()
            });
        return false;
    }

    stop_plugin(plugin);

    if unsafe { (*plugin).package.min_api_version } > older::api_version() {
        let plugin = unsafe { &mut *plugin };
        plugin.failed = true;
        plugin.last_error = format!(
            "requires Astral API v{}; this client provides v{}",
            plugin.package.min_api_version,
            older::api_version()
        );
        return false;
    }

    if let Some(missing) = missing_dependency(unsafe { &*plugin }) {
        let plugin = unsafe { &mut *plugin };
        plugin.failed = true;
        plugin.last_error = format!("needs {missing}; install it from the marketplace");
        return false;
    }

    if let Some(api) = plugin_apis::missing_api(unsafe { &*plugin }) {
        let plugin = unsafe { &mut *plugin };
        plugin.failed = true;
        plugin.last_error =
            format!("needs a plugin that provides {api}; install one from the marketplace");
        return false;
    }

    let _span = trace::span_with("start", unsafe { (*plugin).identifier() });
    crate::plugins::trace::note_version(unsafe { (*plugin).identifier() }, unsafe {
        &(*plugin).package.version
    });
    let prepared = prepare::take(unsafe { (*plugin).identifier() });
    let ready = prepared.is_some();
    let sandbox = prepared.unwrap_or_else(|| {
        Box::new(Sandbox::new(
            MEMORY_LIMIT,
            BUDGET_SLICES,
            SLICE_INSTRUCTIONS,
        ))
    });
    let plugin_ref = unsafe { &mut *plugin };
    plugin_ref.permissions = allowed_permissions(&plugin_ref.package);

    if plugin_ref.permissions.contains(&Capability::MediaPicker) {
        crate::wire::host_taps::watch_library();
    }

    plugin_ref.missed_settings.clear();
    plugin_ref.reset_health();
    plugin_ref.required_hooks.clear();
    suggestions::unknown_permissions(plugin_ref);
    plugin_ref.state = core::ptr::NonNull::new(sandbox.state());
    plugin_ref.sandbox = core::ptr::NonNull::new(Box::into_raw(sandbox));

    if !ready {
        let _span = trace::span("install api");
        let identity = install::Identity::of(unsafe { &*plugin });
        let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
        install::install_api(&mut lua, plugin, &identity);
        install::install_require(&mut lua, plugin);

        if provenance::is_on() {
            crate::origins::install(&mut lua);
        }

        if crate::branches::hunting() {
            crate::branches::install(&mut lua);
        }

        if crate::pins::keeping() {
            crate::pins::install(&mut lua);
        }
    }

    if !(ready || run_prelude(plugin)) || !apply_settings_schema(plugin) {
        fail_and_stop(plugin);
        return false;
    }

    let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
    older::take_out(&mut lua);

    if !unsafe { (*plugin).signed } && !crate::host::type_checks::install(plugin) {
        fail_and_stop(plugin);
        return false;
    }

    let plugin_ref = unsafe { &mut *plugin };
    let compiled = plugin_ref.signed && !plugin_ref.package.main_bytecode.is_empty();
    let identifier = plugin_ref.identifier().to_owned();

    let Some(sandbox) = plugin_ref.sandbox else {
        return false;
    };

    let load_span = trace::span("load main");

    let loaded = unsafe {
        if ready {
            let mut lua = Lua::from_raw((*plugin).state());
            lua.push_value(1);
            lua.remove(1);
            None
        } else if compiled {
            (*sandbox.as_ptr()).load(
                &plugin_ref.package.main_bytecode,
                identifier.as_bytes(),
                Mode::Bytecode,
            )
        } else {
            crate::compiler::from_folder(Path::new(&plugin_ref.package.directory), || {
                load_marked(sandbox, &plugin_ref.package.source, identifier.as_bytes())
            })
        }
    };

    drop(load_span);

    if let Some(error) = loaded {
        let message = String::from_utf8_lossy(&error).into_owned();

        if compiled && message.contains(STALE_BYTECODE) {
            reinstall_stale(plugin, &message);
            stop_plugin(plugin);
            return false;
        }

        report(plugin, "load", &message);
        fail_and_stop(plugin);
        return false;
    }

    voice::note_running_plugins();
    let main_span = trace::span("run main");

    if !call(plugin, 0, 0, "start") {
        if refused(plugin) && permission_prompt::starts_after_answer(&identifier) {
            wait_for_answer(plugin);
        } else {
            fail_and_stop(plugin);
        }

        return false;
    }

    drop(main_span);
    trace_running();

    true
}

/// Loads a plugin's source, marked with where its tables were written while astral keeps track of who made what.
/// `source` with whatever a studio tool asked to follow in it, or nothing when none did.
pub(crate) fn marked_source(chunk: &str, source: &str) -> Option<String> {
    let mut insertions = Vec::new();

    if crate::branches::hunting() {
        insertions.append(&mut crate::branches::insertions(chunk, source));
    }

    if provenance::is_on() {
        insertions.append(&mut crate::origins::insertions(source));
    }

    insertions.append(&mut crate::pins::insertions(chunk, source));

    (!insertions.is_empty()).then(|| crate::origins::splice(source, insertions))
}

unsafe fn load_marked(
    sandbox: core::ptr::NonNull<Sandbox>,
    source: &[u8],
    identifier: &[u8],
) -> Option<Vec<u8>> {
    crate::live_values::loads(&String::from_utf8_lossy(identifier), source);

    let load = |source: &[u8]| {
        let source =
            crate::platform_constants::source_for(source, crate::platform_constants::current());
        unsafe { (*sandbox.as_ptr()).load_source(&source, identifier) }
    };

    let marked = core::str::from_utf8(source).ok().and_then(|source| {
        let chunk = String::from_utf8_lossy(identifier);
        marked_source(&chunk, source)
    });

    match marked {
        Some(marked) if load(marked.as_bytes()).is_none() => None,
        _ => load(source),
    }
}

const STALE_BYTECODE: &str = "bad binary format";

fn reinstall_stale(plugin: *mut Plugin, message: &str) {
    let identifier = unsafe { (*plugin).identifier().to_owned() };
    developer_log(&format!(
        "{identifier} was compiled for another Lua runtime; reinstalling it: {message}"
    ));

    if let Some(runtime) = crate::runtime::runtime() {
        crate::support::executor::spawn(move || runtime.reinstall_plugin(&identifier));
    }
}

fn run_prelude(plugin: *mut Plugin) -> bool {
    let _span = trace::span("prelude");

    let Some(sandbox) = (unsafe { (*plugin).sandbox }) else {
        return false;
    };

    let error = unsafe { (*sandbox.as_ptr()).load_prelude() };

    if let Some(error) = error {
        report(plugin, "prelude", &String::from_utf8_lossy(&error));
        return false;
    }

    call(plugin, 0, 0, "prelude")
}

fn apply_settings_schema(plugin: *mut Plugin) -> bool {
    let Some(schema) = (unsafe { (*plugin).package.settings_schema.clone() }) else {
        return true;
    };

    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return false;
    };

    lua.get_global("astral");
    lua.get_field(-1, "settings");
    lua.get_field(-1, "apply_schema");
    lua.insert(-3);
    lua.pop(2);
    lua.push_json(&schema, 0);

    call(plugin, 1, 0, "settings schema")
}

const READ_WORKERS: usize = 4;

struct ReadPackage {
    package: plugin_package::Package,
    signed: bool,
}

fn read(directory: &str, languages: &[String]) -> Option<ReadPackage> {
    let _span = trace::span_with("read", directory.rsplit('/').next().unwrap_or(directory));

    let limits = Limits {
        source: SOURCE_LIMIT,
        modules: MODULES_LIMIT,
        ..Limits::default()
    };

    let package = {
        let _span = trace::span("parse package");
        let languages = crate::support::pseudo_locale::with_locale_override(languages);
        plugin_package::load(directory, &languages, limits)?
    };

    let signed = {
        let _span = trace::span("verify signature");
        platform_flag(crate::host::platform_call::Call::VerifySignature {
            directory,
            main: &package.main,
        })
    };

    Some(ReadPackage { package, signed })
}

fn plugin_from(read: ReadPackage) -> Box<Plugin> {
    let permissions = allowed_permissions(&read.package);

    Box::new(Plugin {
        package: read.package,
        permissions,
        signed: read.signed,
        ..Plugin::default()
    })
}

#[cfg(target_family = "wasm")]
pub(crate) fn worker_threads() -> usize {
    1
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn worker_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, READ_WORKERS)
}

fn read_all(directories: &[String], languages: &[String]) -> Vec<Option<ReadPackage>> {
    let workers = worker_threads();

    if workers == 1 {
        return directories
            .iter()
            .map(|directory| read(directory, languages))
            .collect();
    }

    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<ReadPackage>>> =
        directories.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);

                    let Some(directory) = directories.get(index) else {
                        break;
                    };

                    let read = read(directory, languages);
                    *slots[index]
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = read;
                }
            });
        }
    });

    slots
        .into_iter()
        .map(|slot| {
            slot.into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        })
        .collect()
}

fn sorted_entries(root: &str) -> Vec<String> {
    let mut entries: Vec<String> = std::fs::read_dir(root)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    entries.sort();

    entries
}

fn load_internal(added: &mut Vec<*mut Plugin>) {
    let Some(root) = host()
        .directories
        .first()
        .and_then(|plugins| crate::plugins::internal::root_beside(plugins))
    else {
        return;
    };

    let languages = host().config.preferred_languages.clone();
    let packages = while_unlocked(|| {
        let directories = crate::plugins::internal::extract(
            &root,
            &crate::support::pseudo_locale::with_locale_override(&languages),
        );

        read_all(&directories, &languages)
    });

    for read in packages.into_iter().flatten() {
        let mut plugin = plugin_from(read);

        if find(plugin.identifier()).is_some() {
            continue;
        }

        plugin.internal = true;
        plugin.signed = true;
        plugin.enabled = true;
        let plugin = Box::into_raw(plugin);
        host().plugins.push(plugin);
        added.push(plugin);
    }
}

fn identifiers(plugins: &[*mut Plugin]) -> Vec<String> {
    plugins
        .iter()
        .map(|plugin| unsafe { (**plugin).identifier().to_owned() })
        .collect()
}

static BATCHES: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn starting_plugins() -> bool {
    BATCHES.load(Ordering::Acquire) > 0
}

/// Starts plugins one by one, letting other threads at the lock in between.
fn start_each(plugins: &[*mut Plugin]) -> usize {
    BATCHES.fetch_add(1, Ordering::AcqRel);
    let mut started = 0;

    for identifier in identifiers(plugins) {
        if !host().start_enabled {
            break;
        }

        let Some(plugin) = find(&identifier) else {
            continue;
        };

        if unsafe { (*plugin).enabled && !(*plugin).running() } && start_plugin(plugin) {
            started += 1;
        }

        give_way();
    }

    BATCHES.fetch_sub(1, Ordering::AcqRel);
    permission_prompt::open_waiting();
    started
}

pub fn scan() {
    let _span = trace::span("scan plugins");
    let directories = host().directories.clone();
    let mut added = Vec::new();

    if host().config.internal_plugins {
        load_internal(&mut added);
    }

    let folders: Vec<String> = directories
        .iter()
        .flat_map(|root| {
            sorted_entries(root)
                .into_iter()
                .filter(|entry| !entry.starts_with('.'))
                .map(move |entry| format!("{root}/{entry}"))
        })
        .collect();

    let languages = host().config.preferred_languages.clone();
    let packages = while_unlocked(|| read_all(&folders, &languages));

    for read in packages.into_iter().flatten() {
        let plugin = plugin_from(read);

        if find(plugin.identifier()).is_some() {
            continue;
        }

        let enabled_key = format!("{}.enabled", plugin.identifier());
        let plugin = Box::into_raw(plugin);
        host().plugins.push(plugin);

        unsafe {
            (*plugin).enabled =
                (*plugin).package.library || (*plugin).internal || stored_bool(&enabled_key, true);
        }

        added.push(plugin);
    }

    while_unlocked(crate::plugins::package_cache::save);

    let (idle, eager): (Vec<_>, Vec<_>) = added
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).enabled && !(**plugin).activates_on_event() })
        .filter(|plugin| host().start_enabled && may_run(unsafe { &**plugin }))
        .partition(|plugin| unsafe { (**plugin).package.idle_start });

    let jobs = prepare::jobs(&eager);
    while_unlocked(|| prepare::prepare_all(&jobs));
    start_each(&eager);
    prepare::discard_unused();
    start_when_idle(&idle);
}

fn dormant_on(prefix: &str, value: &str) -> Vec<*mut Plugin> {
    plugins()
        .into_iter()
        .filter(|plugin| {
            let plugin = unsafe { &**plugin };
            plugin.dormant() && plugin.package.activates_on(prefix, value)
        })
        .collect()
}

fn activate(prefix: &str, value: &str) -> usize {
    if !host().start_enabled {
        return 0;
    }

    dormant_on(prefix, value)
        .into_iter()
        .filter(|plugin| start_plugin(*plugin))
        .count()
}

pub fn wants_activation(kind: &str) -> bool {
    !dormant_on(EVENT_ACTIVATION, kind).is_empty()
}

pub fn activate_for_event(kind: &str) -> usize {
    activate(EVENT_ACTIVATION, kind)
}

pub fn activate_for_command(name: &str) -> usize {
    activate(COMMAND_ACTIVATION, name)
}

pub fn activate_for_screen(identifier: &str, screen: &str) -> bool {
    let held = lock();

    let Some(plugin) = find(identifier) else {
        return false;
    };

    let waiting =
        unsafe { (*plugin).dormant() && (*plugin).package.activates_on(SCREEN_ACTIVATION, screen) };

    let started = waiting && host().start_enabled && start_plugin(plugin);
    drop(held);

    if started {
        refresh_decorations();
    }

    started
}

pub fn dormant_commands() -> Vec<(String, String, String)> {
    plugins()
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).dormant() })
        .flat_map(|plugin| {
            let plugin = unsafe { &*plugin };
            plugin
                .package
                .activation_values(COMMAND_ACTIVATION)
                .map(|name| {
                    (
                        name.to_owned(),
                        plugin.package.description.clone(),
                        plugin.identifier().to_owned(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

const IDLE_START_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

fn start_when_idle(plugins: &[*mut Plugin]) {
    if plugins.is_empty() {
        return;
    }

    let identifiers = identifiers(plugins);

    crate::support::executor::after(IDLE_START_DELAY, move || {
        for identifier in identifiers {
            let _held = lock();

            let Some(plugin) = find(&identifier) else {
                continue;
            };

            if unsafe { (*plugin).enabled && !(*plugin).running() && !(*plugin).failed } {
                start_plugin(plugin);
            }
        }
    });
}

/// Lends the settings to what has to be stored before the addons start, such as turning off one that crashed.
pub fn use_settings(settings: *const AstralSettingsHandle) {
    let _held = lock();
    host().store = settings as usize;
}

pub fn start(
    directories: Vec<String>,
    settings: *const AstralSettingsHandle,
    start_enabled: bool,
    config: Config,
) {
    let held = lock();

    if host().started {
        return;
    }

    let host = host();
    host.started = true;
    host.store = settings as usize;
    host.directories = directories;
    host.start_enabled = start_enabled;
    host.config = config;

    if !host.config.discord_directory.is_empty() {
        crate::discord::cache::set_data_directory(&host.config.discord_directory);
    }

    theme::set_resource_directory(&host.config.resource_directory);

    crate::host::api::set_storage_path(&host.config.storage_path);
    drawn_messages::load(&host.config.storage_path);
    scopes::forget_cache();
    scopes::install();
    give_way();
    scan();
    exceptions::look_again();
    drop(held);
    let _span = trace::span("refresh decorations");
    refresh_decorations();
}

pub fn resume() -> usize {
    let _held = lock();

    if !host().started {
        return 0;
    }

    host().start_enabled = true;
    let waiting: Vec<*mut Plugin> = plugins()
        .into_iter()
        .filter(|plugin| unsafe { !(**plugin).activates_on_event() })
        .collect();
    let started = start_each(&waiting);

    drop(_held);
    refresh_decorations();

    started
}

pub fn pause() -> usize {
    let _held = lock();
    host().start_enabled = false;
    let mut stopped = 0;

    for plugin in plugins() {
        if unsafe { (*plugin).running() } {
            stop_plugin(plugin);
            stopped += 1;
        }
    }

    drop(_held);
    refresh_decorations();

    stopped
}

pub fn rescan() {
    let _held = lock();

    if host().started {
        scan();
    }
}

pub fn stop() {
    let _held = lock();

    for plugin in plugins() {
        stop_plugin(plugin);
    }

    for plugin in core::mem::take(&mut host().plugins) {
        drop(unsafe { Box::from_raw(plugin) });
    }

    let host = host();
    permission_prompt::reset();
    required_hooks::reset();
    authorize::reset();
    rooms::reset();
    history_pages::reset();
    message_layers::reset();
    crate::support::settings_store::flush();
    host.started = false;
    host.store = 0;
    host.directories.clear();
    host.config = Config::default();
    host.start_enabled = false;
    set_platform(None);
}

fn conflicts_json(plugin: &Plugin, all: &[*mut Plugin]) -> Vec<Value> {
    if !plugin.running() {
        return Vec::new();
    }

    conflicts::of(plugin.identifier())
        .into_iter()
        .filter_map(|(other, targets)| {
            let other = all
                .iter()
                .map(|other| unsafe { &**other })
                .find(|candidate| candidate.identifier() == other)?;
            other.running().then(
                || json!({"id": other.identifier(), "name": other.package.name, "on": targets}),
            )
        })
        .collect()
}

pub fn plugins_json() -> Value {
    let _held = lock();
    let mut list = Vec::new();
    let all = plugins();

    for plugin in all.iter().copied() {
        let plugin = unsafe { &*plugin };
        let mut switches: Vec<Value> = plugin
            .switches
            .iter()
            .map(|entry| {
                let options: Vec<Value> = entry
                    .options
                    .iter()
                    .map(|option| json!({"value": option.value, "title": option.title, "subtitle": option.subtitle}))
                    .collect();
                let key = setting_key(plugin, &entry.key);

                let value = if entry.number {
                    json!(stepped_number(entry, stored_number(&key, entry.fallback_number)))
                } else {
                    json!(stored_string(&key, &entry.fallback_choice))
                };

                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "on": stored_bool(&key, entry.fallback), "options": options, "value": value, "number": entry.number,
                    "min": entry.minimum, "max": entry.maximum, "step": entry.step, "icon": entry.icon, "order": entry.order,
                    "searchable": entry.searchable, "segmented": entry.segmented,
                })
            })
            .collect();
        let mut text_settings: Vec<Value> = plugin
            .text_settings
            .iter()
            .map(|entry| {
                let mut value = stored_string(&setting_key(plugin, &entry.key), &entry.fallback);

                if value.len() > entry.maximum_length {
                    value = entry.fallback.clone();
                }

                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section, "value": value,
                    "maxLength": entry.maximum_length, "color": entry.color, "entities": entry.entities, "icon": entry.icon,
                    "order": entry.order,
                })
            })
            .collect();
        let exceptions: Vec<Value> = switches
            .iter_mut()
            .chain(&mut text_settings)
            .flat_map(|entry| exceptions::listed(plugin.identifier(), entry))
            .collect();
        let buttons: Vec<Value> = plugin
            .settings_buttons
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "icon": entry.icon, "detail": entry.detail, "button": true, "order": entry.order,
                })
            })
            .collect();
        let notices: Vec<Value> = plugin
            .settings_notices
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "title": entry.title, "subtitle": entry.subtitle, "section": entry.section,
                    "notice": entry.tone.value(), "order": entry.order,
                })
            })
            .collect();
        let composer_buttons: Vec<Value> = plugin
            .composer_buttons
            .iter()
            .map(|entry| {
                json!({
                    "key": entry.key, "label": entry.label, "icon": entry.icon,
                    "pill": composer_in_pill(plugin.identifier(), &entry.key),
                })
            })
            .collect();
        let authors: Vec<Value> = plugin
            .package
            .authors
            .iter()
            .map(|(name, id)| json!({"name": name, "id": id}))
            .collect();
        list.push(json!({
            "permissions": plugin.package.permissions.iter().filter(|permission| crate::plugins::capability::is_known(permission)).collect::<Vec<_>>(),
            "revokedPermissions": revoked_permissions(plugin.identifier()),
            "undecidedPermissions": permission_prompt::undecided_names(plugin),
            "id": plugin.identifier(),
            "name": plugin.package.name,
            "version": plugin.package.version,
            "minApiVersion": plugin.package.min_api_version.to_string(),
            "apiVersion": older::api_version().to_string(),
            "enabled": plugin.enabled,
            "running": plugin.state.is_some(),
            "failed": plugin.failed,
            "error": plugin.last_error,
            "lostSecrets": kept_secrets::is_lost(plugin.identifier()),
            "switches": switches,
            "textSettings": text_settings,
            "exceptions": exceptions,
            "settingsButtons": buttons,
            "settingsNotices": notices,
            "composerButtons": composer_buttons,
            "description": plugin.package.description,
            "icon": plugin.package.icon,
            "iconSvg": plugin.package.icon_svg,
            "authors": authors,
            "directory": plugin.package.directory,
            "signed": plugin.signed,
            "internal": plugin.internal,
            "library": plugin.package.library,
            "conflicts": conflicts_json(plugin, &all),
        }));
    }

    Value::Array(list)
}

pub struct SyncedStorage {
    pub identifier: String,
    pub name: String,
    pub keys: Vec<String>,
}

/// The plugins whose manifest marks saved data as synced, with the keys it marks.
pub fn synced_storage() -> Vec<SyncedStorage> {
    let _held = lock();

    plugins()
        .iter()
        .map(|plugin| unsafe { &**plugin })
        .filter(|plugin| !plugin.package.synced_storage.is_empty())
        .filter(|plugin| {
            plugin
                .package
                .permissions
                .iter()
                .any(|permission| permission == "storage")
        })
        .map(|plugin| SyncedStorage {
            identifier: plugin.identifier().to_owned(),
            name: plugin.package.name.clone(),
            keys: plugin.package.synced_storage.clone(),
        })
        .collect()
}

pub fn plugin_list() -> Value {
    let _held = lock();
    let all = plugins();
    let list: Vec<Value> = all
        .iter()
        .map(|plugin| {
            let plugin = unsafe { &**plugin };
            json!({
                "id": plugin.identifier(), "name": plugin.package.name, "version": plugin.package.version,
                "enabled": plugin.enabled, "running": plugin.running(), "failed": plugin.failed,
                "conflicts": conflicts_json(plugin, &all),
            })
        })
        .collect();

    Value::Array(list)
}

fn schema_keys(schema: Option<&Value>) -> Vec<String> {
    schema
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("key").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

fn schema_rank(keys: &[String], key: &str, order: usize) -> usize {
    keys.iter()
        .position(|known| known == key)
        .unwrap_or(keys.len() + order)
}

fn rank_setting_rows(plugin: &mut Plugin, keys: &[String]) {
    for row in &mut plugin.switches {
        row.order = schema_rank(keys, &row.key, row.order);
    }

    for row in &mut plugin.text_settings {
        row.order = schema_rank(keys, &row.key, row.order);
    }

    for row in &mut plugin.settings_notices {
        row.order = schema_rank(keys, &row.key, row.order);
    }

    for row in &mut plugin.settings_buttons {
        row.order += keys.len();
    }

    plugin.setting_count = keys.len()
        + plugin.switches.len()
        + plugin.text_settings.len()
        + plugin.settings_notices.len()
        + plugin.settings_buttons.len();
}

pub fn reapply_settings_schema(identifier: &str, text: &str) -> Result<(), String> {
    let schema = plugin_package::parse_settings_schema(text)
        .ok_or("settings.toml has no [[setting]] tables")?;
    let _held = lock();
    let plugin = find(identifier).ok_or("no such plugin")?;
    let plugin_ref = unsafe { &mut *plugin };

    if !plugin_ref.running() {
        return Err("the plugin is not running".to_owned());
    }

    let mut dropped = schema_keys(plugin_ref.package.settings_schema.as_ref());
    dropped.extend(schema_keys(Some(&schema)));
    plugin_ref
        .switches
        .retain(|row| !dropped.contains(&row.key));
    plugin_ref
        .text_settings
        .retain(|row| !dropped.contains(&row.key));
    plugin_ref
        .settings_notices
        .retain(|row| !dropped.contains(&row.key));
    plugin_ref.package.settings_schema = Some(schema);

    if !apply_settings_schema(plugin) {
        return Err(plugin_ref.last_error.clone());
    }

    let keys = schema_keys(plugin_ref.package.settings_schema.as_ref());
    rank_setting_rows(plugin_ref, &keys);

    Ok(())
}

/// Starts a plugin again once the user answered the permission question it asked.
pub(crate) fn start_after_answer(plugin: *mut Plugin) {
    if unsafe { (*plugin).enabled } {
        start_plugin(plugin);
        refresh_decorations();
    }
}

pub fn set_enabled(identifier: &str, enabled: bool) {
    let _held = lock();
    switch(identifier, enabled);
    refresh_decorations();
}

pub fn turn_off_after_crash(identifier: &str) -> bool {
    let _held = lock();

    match find(identifier) {
        Some(plugin) if unsafe { (*plugin).internal || (*plugin).package.library } => false,
        Some(plugin) if unsafe { !(*plugin).enabled } => false,
        Some(_) => {
            switch(identifier, false);
            true
        }
        None => {
            store_now([(format!("{identifier}.enabled"), json!(false))]);
            true
        }
    }
}

fn switch(identifier: &str, enabled: bool) {
    let Some(plugin) = find(identifier) else {
        return;
    };

    if unsafe { (*plugin).internal || (*plugin).package.library } && !enabled {
        return;
    }

    unsafe { (*plugin).enabled = enabled };
    store_now([(format!("{identifier}.enabled"), json!(enabled))]);

    if enabled && unsafe { !(*plugin).activates_on_event() } {
        start_plugin(plugin);
    } else if !enabled {
        stop_plugin(plugin);
    }
}

pub fn copy_plugin_state(from: &str, to: &str) {
    let _held = lock();

    with_store((), |store| {
        if store.get("plugins", to).is_some() {
            return;
        }

        if let Some(state) = store.get("plugins", from) {
            store.set("plugins", to, state);
            store.save();
        }
    });

    api::storage().copy(from, to);
}

pub fn forget_plugin_state(identifier: &str) {
    let _held = lock();

    kept_secrets::forget(identifier);
    with_store((), |store| {
        store.remove("plugins", identifier);
        store.remove("plugins", &rooms::joined_key(identifier));
        store.save();
    });
}

pub fn reset_settings(identifier: &str) {
    let _held = lock();

    let Some(plugin) = find(identifier) else {
        return;
    };

    let keys: Vec<String> = unsafe {
        let plugin = &*plugin;
        plugin
            .switches
            .iter()
            .map(|entry| setting_key(plugin, &entry.key))
            .chain(
                plugin
                    .text_settings
                    .iter()
                    .map(|entry| setting_key(plugin, &entry.key)),
            )
            .collect()
    };

    with_store((), |store| {
        for key in &keys {
            store.remove("plugins", key);
        }

        store.save();
    });
    exceptions::forget(identifier);

    if unsafe { (*plugin).state.is_some() } {
        start_plugin(plugin);
    }
}

pub fn take_callback(
    select: impl Fn(&mut Plugin) -> Option<Callback>,
) -> Option<(*mut Plugin, Callback)> {
    for plugin in plugins() {
        if let Some(callback) = select(unsafe { &mut *plugin }) {
            return Some((plugin, callback));
        }
    }

    None
}

fn push_reference(lua: &mut Lua, reference: c_int, release: bool) {
    lua.push_reference(reference);

    if release {
        lua.release(reference);
    }
}

pub unsafe fn push_callback(plugin: *mut Plugin, reference: c_int, release: bool) -> Option<Lua> {
    let mut lua = unsafe { &*plugin }.lua()?;
    push_reference(&mut lua, reference, release);

    Some(lua)
}

/// The running plugin's state with the callback at `reference` pushed, released from the registry
/// when `release` is set; `None`, touching nothing, when the plugin is not running.
pub(crate) fn running_callback(
    plugin: *mut Plugin,
    reference: c_int,
    release: bool,
) -> Option<Lua> {
    let plugin = unsafe { &*plugin };

    if !plugin.running() {
        return None;
    }

    let mut lua = plugin.lua()?;
    push_reference(&mut lua, reference, release);

    Some(lua)
}

fn header_name_safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

fn header_value_safe(value: &str) -> bool {
    value.len() <= 8192 && value.bytes().all(|byte| !byte.is_ascii_control())
}

pub fn safe_header_name(name: &str) -> bool {
    header_name_safe(name)
}

pub fn safe_header_value(value: &str) -> bool {
    header_value_safe(value)
}

fn truncated(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_owned();
    }

    let mut end = limit;

    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }

    text[..end].to_owned()
}

pub fn require_network_host(lua: &Lua, url: &str, call: &str) -> Result<(), String> {
    let host = crate::support::address::host_of(url);
    let allowed = unsafe { plugin_of(lua).as_ref() }
        .is_none_or(|plugin| plugin.package.allows_network_host(&host));

    if allowed {
        Ok(())
    } else {
        Err(format!("{call}: {host} is not listed in network_hosts"))
    }
}

pub fn identifier_of(lua: &Lua) -> String {
    unsafe { (*plugin_of(lua)).identifier().to_owned() }
}

pub fn start_callback(lua: &mut Lua, index: c_int) -> u64 {
    let request = next_request();
    let plugin = unsafe { &mut *plugin_of(lua) };
    let callback = Callback::at(lua, plugin, index);
    plugin.network_requests.insert(request, callback);

    request
}

pub fn release_callback(lua: &mut Lua, request: u64) {
    let plugin = unsafe { &mut *plugin_of(lua) };

    if let Some(callback) = plugin.network_requests.remove(&request) {
        lua.release(callback.reference);
    }
}

pub fn socket_event(request: u64, event: &Value, finished: bool) -> bool {
    let _held = lock();

    let found = if finished {
        take_callback(|plugin| plugin.network_requests.remove(&request))
    } else {
        take_callback(|plugin| plugin.network_requests.get(&request).cloned())
    };

    let Some((plugin, callback)) = found else {
        return false;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, finished) else {
        return false;
    };

    if !lua.push_json_protected(event, 0) {
        lua.pop(1);
        return false;
    }

    callback.call_or_stop(plugin, 1, 0, "socket callback")
}

pub fn network_stream_event(request: u64, event: &Value) {
    let _held = lock();

    let Some((plugin, callback)) =
        take_callback(|plugin| plugin.network_requests.get(&request).cloned())
    else {
        return;
    };

    let text = |name: &str| {
        event
            .get(name)
            .and_then(Value::as_str)
            .map(|text| truncated(text, 1 << 20))
            .unwrap_or_default()
    };

    let delivered = json!({ "event": text("event"), "data": text("data"), "id": text("id") });

    let Some(mut lua) = running_callback(plugin, callback.reference, false) else {
        return;
    };

    if !lua.push_json_protected(&delivered, 0) {
        lua.pop(1);
        return;
    }

    callback.call_or_stop(plugin, 1, 0, "network stream callback");
}

pub fn complete_network_request(request: u64, result: &Value) {
    if authorize::complete_lookup(request, result) {
        return;
    }

    let (revalidated, recipients) = shared_gets::finish(request, result);
    let result = revalidated.as_ref().unwrap_or(result);

    for recipient in recipients {
        deliver_network_response(recipient, result);
    }
}

/// A request that waits for another addon's answer still ends at its own time limit.
fn expire_shared_request(request: u64, options: &Value) {
    let timeout = std::time::Duration::from_millis(shared_gets::timeout_of(options));
    let url = options["url"].clone();

    crate::support::executor::after(timeout, move || {
        if shared_gets::expire(request) {
            deliver_network_response(
                request,
                &json!({ "status": 0, "ok": false, "url": url, "error": "timeout" }),
            );
        }
    });
}

fn deliver_network_response(request: u64, result: &Value) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.network_requests.remove(&request))
    else {
        return;
    };

    if !unsafe { (*plugin).running() } {
        return;
    }

    let object = result.as_object();
    let field = |name: &str| object.and_then(|object| object.get(name));

    let status = match field("status") {
        Some(value) if value.is_u64() => value.as_u64().unwrap_or(0).min(999) as i64,
        Some(value) if value.is_i64() => value.as_i64().unwrap_or(0).clamp(0, 999),
        _ => 0,
    };

    let mut response = json!({
        "status": status,
        "ok": field("ok").and_then(Value::as_bool).unwrap_or(false),
        "url": field("url").and_then(Value::as_str).map(|url| truncated(url, 4096)).unwrap_or_default(),
        "body": field("body").and_then(Value::as_str).map(|body| truncated(body, (1 << 20) + 1)).unwrap_or_default(),
    });

    if let Some(encoded) = field("body_base64")
        .filter(|value| value.as_str().is_some_and(|text| text.len() <= 1400 << 10))
    {
        response["body_base64"] = encoded.clone();
    }

    let mut headers = serde_json::Map::new();

    if let Some(entries) = field("headers").and_then(Value::as_object) {
        for (name, value) in entries {
            if headers.len() >= 64 {
                break;
            }

            if let Some(text) = value
                .as_str()
                .filter(|text| header_name_safe(name) && header_value_safe(text))
            {
                headers.insert(name.clone(), json!(truncated(text, 8192)));
            }
        }
    }

    response["headers"] = Value::Object(headers);

    let mut body = match response.get_mut("body").map(Value::take) {
        Some(Value::String(body)) => body,
        _ => String::new(),
    };

    if let Some(error) = field("error").and_then(Value::as_str) {
        response["error"] = json!(truncated(error, 512));
    }

    if body.len() > 1 << 20 {
        body.clear();
        response["ok"] = json!(false);
        response["error"] = json!("response body exceeds 1 MiB");
    }

    let failure = field("failure")
        .and_then(Value::as_str)
        .and_then(Failure::parse)
        .or_else(|| {
            failures::of_response(status, response["ok"] == true, response["error"].as_str())
        });

    if let Some(failure) = failure {
        response["failure"] = json!(failure.value());
    }

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    let from_discord = unsafe { &mut *plugin }.discord_requests.remove(&request);
    let _marks = marks::Scope::with(if from_discord {
        Marks::MESSAGE | Marks::ACCOUNT
    } else {
        Marks::NONE
    });

    if lua.push_json_protected(&response, 0) {
        lua.push_str(&body);
        lua.set_field(-2, "body");
        lua.get_field(lua::REGISTRYINDEX, crate::json::RESPONSE_METATABLE);
        lua.set_metatable(-2);
    } else {
        let refused = json!({ "ok": false, "status": 0, "error": "response does not fit in the plugin's memory", "failure": Failure::Limit.value() });
        lua.push_json(&refused, 0);
    }

    text_origins::is_answered(request);
    callback.call_or_stop(plugin, 1, 0, "network callback");
}

pub fn sheet_event(sheet: u64, action: &str, value: &str, closed: bool) {
    if permission_prompt::sheet_event(sheet, action, closed)
        || required_hooks::sheet_event(sheet, action, closed)
        || authorize::sheet_event(sheet, action, closed)
        || rooms::sheet_event(sheet, action, closed)
    {
        return;
    }

    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| {
        let table = if plugin.sheets.contains_key(&sheet) {
            &mut plugin.sheets
        } else {
            &mut plugin.toasts
        };

        if closed {
            table.remove(&sheet)
        } else {
            table.get(&sheet).cloned()
        }
    }) else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, closed) else {
        return;
    };

    lua.push_str(if closed { "closed" } else { action });
    lua.push_str(value);

    callback.call_or_stop(plugin, 2, 0, "sheet");
}

pub fn complete_confirm(request: u64, accepted: bool) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.confirm_requests.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_bool(accepted);
    callback.call_or_stop(plugin, 1, 0, "confirm");
}

pub fn complete_phoenix_call(request: u64, answer: Result<Value, String>) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.phoenix_calls.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    match answer {
        Ok(value) => {
            if !lua.push_json_protected(&value, 0) {
                lua.push_nil();
            }

            lua.push_nil();
        }
        Err(error) => {
            lua.push_nil();
            lua.push_str(&error);
        }
    }

    callback.call_or_stop(plugin, 2, 0, "Phoenix call");
}

pub fn complete_date(request: u64, picked: Option<i64>) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.date_requests.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    match picked {
        Some(milliseconds) => lua.push_integer(milliseconds),
        None => lua.push_nil(),
    }

    callback.call_or_stop(plugin, 1, 0, "date picker");
}

pub fn complete_media_edit(request: u64, saved: bool) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.edit_requests.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_bool(saved);
    callback.call_or_stop(plugin, 1, 0, "media edit");
}

pub fn complete_web_auth(
    request: u64,
    url: Option<String>,
    cookies: Option<String>,
    error: Option<String>,
) {
    let _held = lock();
    let (mut url, mut cookies, mut error) = (url, cookies, error);

    if url.as_ref().is_some_and(|url| url.len() > 4096) {
        url = None;
        cookies = None;
        error = Some("authorization callback URL exceeds 4096 bytes".into());
    }

    if cookies.as_ref().is_some_and(|cookies| cookies.len() > 8192) {
        cookies = None;
        error = Some("authorization cookies exceed 8192 bytes".into());
    }

    let error = error.map(|error| truncated(&error, 512));

    let Some((plugin, callback)) =
        take_callback(|plugin| plugin.web_auth_requests.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_optional(url.as_deref());
    lua.push_optional(cookies.as_deref());
    lua.push_optional(error.as_deref());

    callback.call_or_stop(plugin, 3, 0, "web authorization callback");
}

pub fn complete_file_share(request: u64, shared: bool) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.file_shares.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    lua.push_bool(shared);
    callback.call_or_stop(plugin, 1, 0, "file share");
}

pub fn complete_image_conversion(
    request: u64,
    converted: Option<crate::render::convert::Converted>,
) {
    let _held = lock();

    let Some((plugin, callback)) =
        take_callback(|plugin| plugin.image_conversions.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    match converted {
        Some(converted) => {
            lua.create_table(0, 3);
            lua.push_bytes(&converted.data);
            lua.set_field(-2, "data");
            lua.push_integer(i64::from(converted.width));
            lua.set_field(-2, "width");
            lua.push_integer(i64::from(converted.height));
            lua.set_field(-2, "height");
        }
        None => lua.push_nil(),
    }

    callback.call_or_stop(plugin, 1, 0, "image conversion");
}

pub fn complete_upload_read(request: u64, read: Result<Vec<u8>, String>) {
    let _held = lock();

    let Some((plugin, callback)) = take_callback(|plugin| plugin.upload_reads.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    match read {
        Ok(bytes) => {
            lua.push_bytes(&bytes);
            lua.push_nil();
        }
        Err(error) => {
            lua.push_nil();
            lua.push_str(&error);
        }
    }

    callback.call_or_stop(plugin, 2, 0, "outgoing file");
}

pub fn complete_kept_file_pick(request: u64, name: &[u8], kept: &picked_files::Kept) {
    let _held = lock();
    picked_files::unwant(request);

    let Some((plugin, callback)) = take_callback(|plugin| plugin.file_picks.remove(&request))
    else {
        picked_files::discard(&kept.handle);
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        picked_files::discard(&kept.handle);
        return;
    };

    picked_files::claim(unsafe { (*plugin).identifier() }, &kept.handle);
    lua.create_table(0, 3);
    lua.push_bytes(name);
    lua.set_field(-2, "name");
    lua.push_integer(kept.size as i64);
    lua.set_field(-2, "size");
    lua.set_text("handle", &kept.handle);

    callback.call_or_stop(plugin, 1, 0, "file picker callback");
}

pub fn complete_file_pick(
    request: u64,
    name: Option<&[u8]>,
    data: Option<&[u8]>,
    error: Option<&str>,
) {
    let _held = lock();
    picked_files::unwant(request);

    let Some((plugin, callback)) = take_callback(|plugin| plugin.file_picks.remove(&request))
    else {
        return;
    };

    let Some(mut lua) = running_callback(plugin, callback.reference, true) else {
        return;
    };

    let picked = matches!((&name, &data), (Some(_), Some(data)) if data.len() <= 1 << 20);

    if picked {
        lua.create_table(0, 2);
        lua.push_bytes(name.unwrap_or_default());
        lua.set_field(-2, "name");
        lua.push_bytes(data.unwrap_or_default());
        lua.set_field(-2, "data");
    } else {
        let too_large = data.as_ref().is_some_and(|data| data.len() > 1 << 20);

        let fallback = if too_large {
            "file exceeds 1 MiB"
        } else {
            "cancelled"
        };

        let reason = error.unwrap_or(fallback);

        lua.push_nil();
        lua.push_bytes(&reason.as_bytes()[..reason.len().min(256)]);
    }

    call_or_stop(
        plugin,
        if picked { 1 } else { 2 },
        0,
        "file picker callback",
    );
}

fn heaviest_first() -> Vec<String> {
    let mut weighed: Vec<(usize, String)> = plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter_map(|plugin| Some((plugin.lua()?.memory(), plugin.identifier().to_owned())))
        .collect();
    weighed.sort_by_key(|(bytes, _)| core::cmp::Reverse(*bytes));

    weighed
        .into_iter()
        .map(|(_, identifier)| identifier)
        .collect()
}

fn collect_all_garbage() {
    let _held = lock();

    for identifier in heaviest_first() {
        if let Some(mut lua) = find(&identifier).and_then(|plugin| unsafe { (*plugin).lua() }) {
            lua.collect_garbage();
        }

        give_way();
    }
}

pub fn emit_event(name: &str) {
    let Some(
        event @ (Event::AppForeground
        | Event::AppBackground
        | Event::AppInactive
        | Event::AppearanceChange
        | Event::FontScaleChange
        | Event::AppMemoryWarning
        | Event::AppScreenshot
        | Event::ScreenChange
        | Event::NetworkOnline
        | Event::NetworkOffline
        | Event::AddonsChange
        | Event::PictureInPictureStart
        | Event::PictureInPictureStop
        | Event::BackgroundRefresh),
    ) = Event::parse(name)
    else {
        return;
    };

    if event == Event::AddonsChange
        && let Some(runtime) = crate::runtime::runtime()
    {
        crate::support::executor::spawn(move || runtime.addons_changed());
    }

    match event {
        Event::AppBackground => {
            worker::set_paused(true);
            motion::set_away(true);
        }
        Event::AppForeground => {
            worker::set_paused(false);
            motion::set_away(false);
        }
        _ => {}
    }

    if listening(event) {
        tell_listeners(event);
    }

    if event == Event::AppMemoryWarning {
        crate::support::executor::spawn(collect_all_garbage);
    }
}

fn tell_listeners(event: Event) {
    let _held = lock();

    for plugin in listening_plugins(event) {
        if !unsafe { (*plugin).running() } {
            continue;
        }

        let subscriptions: Vec<u64> = unsafe { &*plugin }
            .event_callbacks
            .iter()
            .filter(|(_, callback)| callback.event == event)
            .map(|(id, _)| *id)
            .collect();

        for subscription in subscriptions {
            let Some(reference) = (unsafe { &*plugin })
                .event_callbacks
                .get(&subscription)
                .map(|callback| callback.reference)
            else {
                continue;
            };

            let Some(mut lua) = running_callback(plugin, reference, false) else {
                continue;
            };

            lua.push_str(event.value());

            if !call_or_stop(plugin, 1, 0, event.value()) {
                break;
            }
        }
    }
}

pub fn eval(identifier: &str, code: &str) -> String {
    evaluate(identifier, code, |lua, first, last| {
        (first..=last)
            .map(|index| lua.display(index))
            .collect::<Vec<_>>()
            .join("\t")
    })
}

/// Runs `code` like `eval` and answers JSON with the shape of each value it returns, for the studio's notebook.
pub fn eval_shapes(identifier: &str, code: &str) -> String {
    evaluate(identifier, code, |lua, first, last| {
        let values: Vec<Value> = (first..=last)
            .map(|index| shapes::shape(lua, index, 0))
            .collect();

        Value::Array(values).to_string()
    })
}

/// Runs `code` like `eval` and answers JSON with each value it returns as Lua code, for a pinned call.
pub fn eval_code(identifier: &str, code: &str) -> String {
    evaluate(identifier, code, |lua, first, last| {
        let values: Vec<_> = (first..=last)
            .map(|index| crate::pins::returned(lua, index))
            .collect();

        serde_json::to_string(&values).unwrap_or_default()
    })
}

fn evaluate(
    identifier: &str,
    code: &str,
    collect: impl FnOnce(&mut crate::handle::Lua, c_int, c_int) -> String,
) -> String {
    let _held = lock();

    let Some(plugin) = find(identifier) else {
        return "error: no such plugin".into();
    };

    let Some(sandbox) = (unsafe { (*plugin).sandbox }) else {
        return "error: the plugin is not running".into();
    };

    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return "error: the plugin is not running".into();
    };

    let top = lua.top();
    let expression = [b"return ".as_slice(), code.as_bytes()].concat();

    if unsafe { (*sandbox.as_ptr()).load(&expression, b"eval", Mode::Text) }.is_some()
        && let Some(error) =
            unsafe { (*sandbox.as_ptr()).load(code.as_bytes(), b"eval", Mode::Text) }
    {
        lua.set_top(top);
        return format!("error: {}", String::from_utf8_lossy(&error));
    }

    trace_enter(identifier);
    let evaluated = unsafe { (*sandbox.as_ptr()).call(0, -1) };
    trace_leave();

    if let Some(error) = evaluated {
        lua.set_top(top);
        return format!("error: {}", String::from_utf8_lossy(&error));
    }

    let last = lua.top();
    let collected = collect(&mut lua, top + 1, last);
    lua.set_top(top);

    collected
}

fn kept_state(plugin: Option<*mut Plugin>) -> Option<Value> {
    let plugin = plugin?;
    let mut lua = unsafe { (*plugin).lua() }?;
    let top = lua.top();
    lua.get_global("astral");

    if lua.is_table(-1) {
        lua.get_field(-1, "state");
    }

    let kept = if lua.is_table(-1) {
        lua.to_json(-1, 0)
    } else {
        None
    };

    lua.set_top(top);

    if kept.is_none() {
        developer_log(&format!(
            "{}: astral.state holds values that cannot be kept; reloading without it",
            unsafe { (*plugin).identifier() }
        ));
    }

    kept
}

fn restore_state(plugin: *mut Plugin, kept: &Value) {
    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return;
    };

    let top = lua.top();
    lua.get_global("astral");

    if !lua.is_table(-1) {
        lua.set_top(top);
        return;
    }

    lua.push_json(kept, 0);
    lua.set_field(-2, "state");
    lua.get_field(-1, "on_reload");

    if lua.is_function(-1) {
        lua.get_field(-2, "state");
        call(plugin, 1, 0, "on_reload");
    }

    lua.set_top(top);
}

pub fn remove(identifier: &str) {
    let _held = lock();
    discard(identifier);
    refresh_decorations();
}

fn discard(identifier: &str) {
    let Some(existing) = find(identifier) else {
        return;
    };

    if unsafe { (*existing).internal } {
        return;
    }

    stop_plugin(existing);
    host().plugins.retain(|plugin| *plugin != existing);
    drop(unsafe { Box::from_raw(existing) });
}

/// Replaces the files of an addon. Until it is reloaded, it keeps to the code it was loaded with.
pub fn while_files_change<T>(identifier: &str, replace: impl FnOnce() -> T) -> T {
    let _held = lock();

    if let Some(plugin) = find(identifier) {
        unsafe { &*plugin }.package.read_modules();
    }

    replace()
}

pub fn reload(identifier: &str) {
    reload_all(&[identifier.to_owned()]);
}

pub fn reload_all(identifiers: &[String]) {
    let _held = lock();
    let kept: Vec<Option<Value>> = identifiers
        .iter()
        .map(|identifier| kept_state(find(identifier)))
        .collect();

    for identifier in identifiers {
        discard(identifier);
    }

    rescan();

    for (identifier, kept) in identifiers.iter().zip(kept) {
        let started_by_scan = find(identifier).is_some_and(|plugin| unsafe { (*plugin).running() });

        if !started_by_scan {
            switch(identifier, true);
        }

        if let (Some(plugin), Some(kept)) = (find(identifier), kept) {
            restore_state(plugin, &kept);
        }
    }

    refresh_decorations();
}

pub(crate) fn plugin_of(lua: &Lua) -> *mut Plugin {
    lua.address_at(lua::upvalue_index(1)).cast()
}

pub fn no_reference() -> c_int {
    NOREF
}

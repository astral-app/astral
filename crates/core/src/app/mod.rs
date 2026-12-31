pub mod addon_removal;
pub mod background;
mod backup_restore;
pub mod bridge_compare;
pub mod bridge_discovery;
pub mod bundles;
pub mod cause_search;
pub mod changelog;
pub mod classic_client;
pub mod cloud;
pub mod daylight;
pub mod debug;
pub mod decoration_retry;
mod dev;
pub mod dev_mirror;
pub mod dev_relay;
pub mod dev_rtc;
pub mod dev_server;
pub mod discord;
pub mod drive;
pub mod exchange;
pub mod expected_listeners;
mod ffi;
pub mod file_offer;
pub mod fonts;
pub mod forwarded_notifications;
mod gateway_watchdog;
pub mod glass;
pub mod guest_event;
pub mod guest_source;
pub mod held_replies;
pub mod home_icon;
pub mod hook_cache;
pub mod host;
pub mod ipa_patches;
pub mod ipa_pieces;
pub mod ipa_recipe;
pub mod kept_requests;
pub mod launch;
pub mod links;
pub mod living;
pub mod name_fonts;
pub mod network;
pub mod node_pick;
pub mod notices;
pub mod notification_log;
pub mod overlays;
pub mod own_themes;
pub mod pack_sounds;
mod pages;
mod passed_requests;
pub mod phoenix_names;
pub mod phoenix_nodes;
pub mod phoenix_preview;
pub mod phoenix_sheets;
pub mod picked_media;
pub mod platform;
pub mod press_outcome;
pub mod pressable;
pub mod questions;
pub mod recovery;
pub mod removed_features;
pub mod reply_jump;
pub(crate) mod reports;
pub mod runtime;
pub mod scheduled_notifications;
pub mod screen_steps;
pub mod session_environment;
pub mod shares;
pub mod shown_screen;
pub mod signer_news;
pub mod stand_aside;
pub mod star_prompt;
pub mod state;
pub mod theme;
pub mod theme_card;
pub mod theme_editor;
mod theme_import;
pub mod theme_picture;
pub mod theme_prompt;
pub mod theme_schedule;
pub mod toast_style;
pub mod toasts;
pub mod token_tables;
pub mod touch_area;
pub mod tweak_words;
pub mod tweaks;
pub mod ui_audit;
pub mod usage_hours;
pub mod visibility;
pub mod visible_messages;
pub mod web_auth;
mod wire_runtime;
pub mod worn_draft;
pub mod zone_coordinates;

use crate::support::question::Question;
use core::ffi::c_char;
use std::ffi::CString;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use self::ffi::{collect, raw};
use self::host::Request;

use self::state::{
    App, BLOCKED_REQUESTS, PackKind, Platform, REFRESH_DECORATIONS, Setup, app, wire,
};

use crate::lua::enums::Event;
use crate::lua::host::http::{HttpDecision, HttpRequest, HttpResponse};
use crate::lua::host::{self as lua_host, Config};
use crate::support::trace;
use crate::wire::pages::AstralRowSpec;

pub use self::host::{Bridge, set_bridge};
pub use self::platform::{picked_media_fetched, picked_video_found};
pub use crate::lua::host::{debug_alt, inspector, sheet_text};
pub use crate::plugins::marketplace::DiscordBuild;

const IDENTIFIER_CAPACITY: usize = 128;
const COMPOSER_EVENT_LIMIT: usize = 65_536;
const SLIDE_PAYLOAD_LIMIT: usize = 4096;
const ROW_LINK: core::ffi::c_int = 0;

static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Launch {
    pub platform: Platform,
    pub version: String,
    pub commit: String,
    pub property_names: Vec<String>,
    pub state_directory: String,
    pub discord_directory: String,
    pub resource_directory: String,
    pub languages: Vec<String>,
    pub discord_version: String,
    pub environment: Value,
}

pub(crate) fn now_seconds() -> i64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |elapsed| {
        i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
    })
}

fn resolve_properties(names: &[String]) -> usize {
    let _span = trace::span("resolve properties");
    guest_event::remember(names);

    if names.is_empty() {
        return 0;
    }

    let owned: Vec<CString> = names
        .iter()
        .filter_map(|name| CString::new(name.as_str()).ok())
        .collect();
    let pointers: Vec<*const c_char> = owned.iter().map(|name| name.as_ptr()).collect();

    let resolution = unsafe {
        crate::wire::properties::astral_wire_resolve_properties(pointers.as_ptr(), pointers.len())
    };

    log_absent_properties(&resolution);

    resolution.found
}

pub fn log_absent_properties(resolution: &crate::wire::properties::Resolution) {
    if resolution.absent.is_empty() {
        return;
    }

    host::log(&format!(
        "Phoenix has no property {}; astral leaves it out",
        resolution.absent.join(", ")
    ));

    if let Some(name) = resolution.refusal() {
        host::log(&format!(
            "astral leaves Discord's screens alone, because it cannot work without the property {name}"
        ));
    }
}

static CATEGORY_STRINGS: std::sync::Mutex<Vec<CString>> = std::sync::Mutex::new(Vec::new());

fn install_category() {
    let category = crate::settings::pages::category();
    let rows = category
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let field = |row: &Value, key: &str| {
        CString::new(row.get(key).and_then(Value::as_str).unwrap_or_default()).unwrap_or_default()
    };

    let mut strings = CATEGORY_STRINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    strings.clear();
    let mut specs = Vec::with_capacity(rows.len());

    for row in &rows {
        let key = field(row, "key");
        let title = field(row, "title");
        let icon = field(row, "icon");
        specs.push(AstralRowSpec {
            key: key.as_ptr(),
            title: title.as_ptr(),
            subtitle: core::ptr::null(),
            detail: core::ptr::null(),
            icon: icon.as_ptr(),
            kind: ROW_LINK,
            on: 0,
            steps: 0,
            position: 0,
            button_key: core::ptr::null(),
            button_title: core::ptr::null(),
            button_destructive: 0,
        });
        strings.extend([key, title, icon]);
    }

    let title = CString::new(
        category
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("astral"),
    )
    .unwrap_or_default();

    unsafe {
        crate::wire::pages::astral_wire_set_category(title.as_ptr(), specs.as_ptr(), specs.len())
    };

    strings.push(title);
}

unsafe fn open_link(url: *const u8, length: usize) -> core::ffi::c_int {
    if url.is_null() || length == 0 {
        return 0;
    }

    let url =
        String::from_utf8_lossy(unsafe { core::slice::from_raw_parts(url, length) }).into_owned();

    core::ffi::c_int::from(crate::lua::host::events::open_link(&url))
}

unsafe fn silence_discord_sound(name: *const u8, length: usize) -> core::ffi::c_int {
    if name.is_null() || length == 0 {
        return 0;
    }

    let name =
        String::from_utf8_lossy(unsafe { core::slice::from_raw_parts(name, length) }).into_owned();

    core::ffi::c_int::from(discord_sound_silenced(&name))
}

unsafe fn prefetch_authors(users: *const u64, count: usize) {
    if users.is_null() || count == 0 {
        return;
    }

    let users: Vec<String> = unsafe { core::slice::from_raw_parts(users, count) }
        .iter()
        .map(u64::to_string)
        .collect();
    let channel = crate::wire::ids::current_channel();
    let guild = (channel != 0)
        .then(|| crate::discord::cache::channel_guild(&channel.to_string()))
        .flatten();
    crate::discord::cache::prefetch_authors(guild.as_deref(), &users);
}

fn predecorate_ahead(channel: u64, anchor: u64, older: bool, count: u32) {
    if !crate::lua::host::nodes::has_author_decorators() {
        return;
    }

    let rows: Vec<(u64, u64)> = crate::discord::cache::authors_beside(
        &channel.to_string(),
        &anchor.to_string(),
        older,
        count as usize,
    )
    .iter()
    .filter_map(|(message, author)| Some((message.parse().ok()?, author.parse().ok()?)))
    .collect();

    crate::lua::host::nodes::predecorate(channel, &rows);
}

unsafe fn messages_ahead(channel: u64, anchor: u64, older: bool, count: u32) {
    use crate::lua::host::events;

    crate::support::executor::spawn(move || predecorate_ahead(channel, anchor, older, count));

    if !events::subscribed(Event::MessagesAhead) {
        return;
    }

    crate::support::executor::spawn(move || {
        let channel = channel.to_string();
        let messages = crate::discord::cache::messages_beside(
            &channel,
            &anchor.to_string(),
            older,
            count as usize,
        );

        if !messages.is_empty() {
            events::emit_messages_ahead(&channel, older, &messages);
        }
    });
}

fn sheet_changed(change: crate::wire::sheets::SheetChange) {
    use crate::lua::host::events;

    if overlays::owns(change.node) || !events::subscribed(Event::SheetChange) {
        return;
    }

    let state = if change.opened { "open" } else { "close" };
    let mut payload = json!({ "state": state, "node": change.node });
    payload["id"] = serde_json::Value::from(change.identifier);

    crate::support::executor::spawn(move || {
        events::emit_payload(Event::SheetChange, &payload);
    });
}

unsafe fn composer_changed(channel: u64, text: *const u8, length: usize) {
    use crate::lua::host::events;

    if text.is_null() || !events::subscribed(Event::ComposerChange) {
        return;
    }

    let text =
        String::from_utf8_lossy(unsafe { core::slice::from_raw_parts(text, length) }).into_owned();

    crate::support::executor::spawn(move || {
        events::emit_composer_change(&channel.to_string(), &text);
    });
}

pub fn install_decorators() {
    use crate::{lua::host::hooks, lua::host::nodes, lua::host::spans, wire};
    wire::decorate::astral_wire_set_decorator(Some(nodes::astral_lua_decorate));
    wire::decorate::astral_wire_set_author_prefetch(Some(prefetch_authors));
    wire::message_flow::astral_wire_set_messages_ahead(Some(messages_ahead));
    wire::ids::on_channel_open(visible_messages::channel_opened);
    wire::composer::astral_wire_set_composer_changed(Some(composer_changed));
    wire::decorate::astral_wire_set_message_background_decorator(Some(
        nodes::astral_lua_message_background,
    ));
    wire::code_blocks::astral_wire_set_code_block_decorator(Some(nodes::astral_lua_code_block));
    wire::patch::astral_wire_set_node_patcher(Some(nodes::astral_lua_patch_node));
    wire::image_rewrite::astral_wire_set_image_rewriter(Some(nodes::astral_lua_image_rewrite));
    wire::host_calls::astral_host_calls_set_image_rewriter(Some(nodes::astral_lua_image_rewrite));
    wire::host_calls::astral_host_calls_set_link_handler(Some(open_link));
    wire::host_taps::set_library_handler(|listing| picked_media::listed(&listing));
    wire::sheets::on_sheet_change(sheet_changed);
    wire::client_switch::on_refused(classic_client::refused);
    wire::discord_sounds::astral_discord_sounds_set_filter(Some(silence_discord_sound));
    wire::discord_sounds::on_stop(Some(pack_sounds::stop));
    wire::message_text::astral_wire_set_span_transformer(Some(spans::astral_lua_span_transform));
    wire::insert::astral_wire_set_node_inserter(Some(nodes::astral_lua_insert_nodes));
    wire::message_menu::astral_wire_set_message_menu_provider(Some(nodes::astral_lua_message_menu));
    wire::message_menu::astral_wire_set_popover_menu_provider(Some(nodes::astral_lua_popover_menu));
    wire::message_text::astral_wire_set_message_text_provider(Some(nodes::astral_lua_message_text));
    wire::composer::astral_wire_set_send_transform(Some(nodes::astral_lua_send_transform));
    wire::labels::astral_wire_set_relabeler(Some(hooks::astral_lua_relabel));
    wire::mentions::astral_wire_set_mention_decorator(Some(hooks::astral_lua_mention));
    wire::mentions::astral_wire_set_message_text_colorizer(Some(
        hooks::astral_lua_message_text_color,
    ));
    wire::names::astral_wire_set_name_colorizer(Some(nodes::astral_lua_name_color));
    wire::names::astral_wire_set_typing_decorator(Some(nodes::astral_lua_typing));
}

pub fn prepare_wire_tracking() {
    crate::wire::labels::set_tracking(true);
    crate::wire::decorate::set_tracking(true);
}

unsafe fn resolve_emoji(
    codepoints: *const c_char,
    url: *mut c_char,
    capacity: usize,
) -> core::ffi::c_int {
    let Some(current) = app() else { return 0 };

    if codepoints.is_null() || url.is_null() {
        return 0;
    }

    let codepoints = unsafe { core::ffi::CStr::from_ptr(codepoints) }.to_string_lossy();
    let resolved = current.emoji_url(&codepoints);

    if resolved.is_empty() || resolved.len() >= capacity {
        return 0;
    }

    unsafe {
        core::ptr::copy_nonoverlapping(resolved.as_ptr(), url.cast::<u8>(), resolved.len());
        *url.add(resolved.len()) = 0;
    }

    1
}

pub fn astral_build(version: &str, commit: &str) -> String {
    format!("{version} {commit}")
}

fn launch_environment(launch: &Launch) -> Value {
    let mut environment = if launch.environment.is_object() {
        launch.environment.clone()
    } else {
        json!({})
    };

    environment["astral"] = json!(launch.version);
    environment["discord"] = json!(launch.discord_version);
    environment.as_object_mut().map(|fields| {
        fields
            .entry("phoenix")
            .or_insert(json!(launch.discord_version))
    });
    environment["engine"] = json!("Phoenix");

    environment
}

pub fn prepare(launch: Launch) -> &'static App {
    runtime::install();

    if let Some(current) = app() {
        return current;
    }

    let _span = trace::span("prepare");
    expected_listeners::launching(std::path::Path::new(&launch.state_directory));
    install_hooks();
    install_category();
    let state = launch.state_directory.clone();
    let environment = launch_environment(&launch);
    let (directory, length) = raw(&state);
    unsafe { crate::diagnostics::reports::astral_reports_configure(directory, length) };
    let _ = std::fs::create_dir_all(format!("{state}/plugins"));
    crate::support::image_cache::configure(&std::path::Path::new(&state).join("image-cache"));
    crate::discord::identity::configure(std::path::Path::new(&state));
    crate::plugins::signature_cache::configure(std::path::Path::new(&state));
    crate::plugins::signers::configure(std::path::Path::new(&state));
    crate::lua::plugins::package_cache::configure(std::path::Path::new(&state));
    crate::lua::host::kept_answers::configure(std::path::Path::new(&state));
    crate::lua::plugins::bytecode_cache::configure(std::path::Path::new(&state));

    let build = crate::diagnostics::launch_guard::Build {
        astral: astral_build(&launch.version, &launch.commit),
        discord: launch.discord_version.clone(),
    };

    let crate::diagnostics::launch_guard::Opening { previous, verdict } =
        stand_aside::opening(std::path::Path::new(&state), &build);
    let previous_exit = previous.kind;
    #[cfg(unix)]
    crate::diagnostics::crash_capture::install(std::path::Path::new(&state));
    let previous_session = reports::open_trace(&state, now_seconds());

    let plugins = std::path::Path::new(&state).join("plugins");
    crate::plugins::rollback::finish_replacements(&plugins);

    let searched = cause_search::open(std::path::Path::new(&state), verdict.failed);

    let rolled_back = if verdict.roll_back != 0 && searched == cause_search::Launch::Ordinary {
        crate::plugins::rollback::roll_back(&plugins)
    } else {
        crate::plugins::rollback::finish_roll_backs(&plugins)
    };

    if !launch.discord_directory.is_empty() {
        crate::discord::cache::set_data_directory(&launch.discord_directory);
        crate::discord::cache::warm_guild_index();
    }

    crate::support::discord_locale::restore(std::path::Path::new(&state));
    screen_steps::restore(
        std::path::Path::new(&state),
        &launch.discord_version,
        &launch.commit,
    );

    if let Some(locale) = crate::discord::cache::account_locale() {
        crate::support::discord_locale::remember(&locale);
    }

    let languages =
        crate::support::pseudo_locale::restore_locale_override(std::path::Path::new(&state))
            .into_iter()
            .chain(crate::support::discord_locale::restore(
                std::path::Path::new(&state),
            ))
            .chain(launch.languages.iter().cloned())
            .collect::<Vec<_>>();
    crate::support::translations::choose(&languages);
    let current = state::install(Setup {
        platform: launch.platform,
        version: launch.version,
        commit: launch.commit,
        state,
        resources: launch.resource_directory,
        discord_directory: launch.discord_directory,
        discord_version: launch.discord_version,
        languages: launch.languages,
        recovering: match searched {
            cause_search::Launch::Ordinary => verdict.enter_recovery != 0,
            cause_search::Launch::WithoutAddons => true,
            cause_search::Launch::Trial => false,
        },
        failed_launches: verdict.failures,
        environment,
    });

    lua_host::use_settings(current.settings_handle());
    crate::lua::host::api::set_storage_path(&storage_path(current));
    let on_older_data = crate::plugins::data_rollback::before_start_here(&plugins);
    reports::save_environment();

    if current.platform == Platform::Ios
        && previous_exit == crate::diagnostics::exit_record::EXIT_UNKNOWN
    {
        reports::record_unexpected_exit(previous_session);
    }

    if let Some(crash) = previous.crash {
        reports::record_process_exit(
            "crash",
            crash.time,
            crash.signal,
            &crash.description,
            &crash.trace,
        );
    }

    if current.flag("astral", shown_screen::SETTING, false) {
        shown_screen::keep();
    }

    if !rolled_back.is_empty() {
        recovery::announce_roll_back(verdict.failures, &rolled_back);
    }

    if !on_older_data.is_empty() {
        recovery::offer_newer_data(on_older_data);
    }

    theme::configure_marketplace(current);

    if verdict.failures > 0 {
        crate::plugins::marketplace::save_newest_catalog();
    }

    let startup_theme =
        theme_schedule::scheduled(current).unwrap_or_else(|| theme::active(current));
    theme::apply(current, &startup_theme);
    tweaks::apply(current);
    crate::wire::emoji::astral_wire_set_emoji_resolver(Some(resolve_emoji));

    current
}

fn storage_path(current: &App) -> String {
    format!("{}/plugin-storage.sqlite", current.state)
}

pub fn started() -> bool {
    STARTED.load(Ordering::Acquire)
}

pub fn signed_in() -> bool {
    started() && crate::network::session_credentials::known()
}

fn in_studio(current: &App) -> bool {
    current
        .environment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)["install_mode"]
        == "studio"
}

pub fn start() -> usize {
    let Some(current) = app() else { return 0 };

    if !STARTED.swap(true, Ordering::AcqRel) {
        let _span = trace::span("start");
        let safe_mode = current.flag("astral", "safe-mode", false);
        let safe_start = recovery::safe_starting();

        if safe_mode || safe_start {
            cause_search::give_up();
        }

        lua_host::set_platform(Some(platform::platform_call));
        lua_host::start(
            vec![format!("{}/plugins", current.state)],
            current.settings_handle(),
            !safe_mode && !current.recovering() && !safe_start,
            Config {
                preferred_languages: crate::support::discord_locale::ahead_of(&current.languages),
                storage_path: storage_path(current),
                discord_directory: current.discord_directory.clone(),
                resource_directory: current.resources.clone(),
                internal_plugins: true,
                ask_permissions: !in_studio(current),
            },
        );
        expected_listeners::addons_started();

        {
            let _span = trace::span("configure pages");
            install_decorators();
            pages::configure(current);
        }

        dev::start(current);
        crate::settings::store::on_change(cloud::settings_changed);
        crate::lua::host::api::on_synced_change(cloud::storage_changed);
        crate::lua::host::gateway_events::set_known(phoenix_names::holds);
        cloud::foreground();
        theme_schedule::await_change(current);

        let explained = !safe_mode && !safe_start && cause_search::explain_launch();

        if current.recovering() && !safe_mode && !explained {
            recovery::prompt_recovery(current.failed_launches());
        } else if safe_start && !safe_mode {
            recovery::prompt_safe_start();
        }

        links::open_early();
        shares::open_early();
        held_replies::deliver_when_signed_in();
        crate::settings::pages::everywhere::publish_shortcuts();
        crate::wire::client_switch::keep_phoenix();

        reports::save_environment();

        if !safe_mode && !safe_start && !current.recovering() && !cause_search::searching() {
            expected_listeners::remember();
        }
    }

    lua_host::plugins().len()
}

pub fn initialize(launch: Launch) -> usize {
    trace::begin();
    let resolved = resolve_properties(&launch.property_names);
    let current = prepare(launch);
    let plugins = start();
    log_start(&current.version, resolved, plugins);

    resolved
}

pub fn initialize_in_background(launch: Launch) -> usize {
    trace::begin();
    let resolved = resolve_properties(&launch.property_names);
    let version = prepare(launch).version.clone();
    install_decorators();
    let spawned = std::thread::Builder::new()
        .name("astral-start".into())
        .spawn(move || {
            let plugins = start();
            log_start(&version, resolved, plugins);
            lua_host::refresh_decorations();
        });

    if let Err(error) = spawned {
        host::log(&format!(
            "Failed to start plugins in the background: {error}"
        ));
    }

    resolved
}

fn log_start(version: &str, resolved: usize, plugins: usize) {
    host::log(&format!(
        "astral {version} resolved {resolved} Phoenix properties; {plugins} plugins"
    ));
}

/// A background launch may be ended by the phone at any time, so it says nothing about astral.
pub fn opened_unseen() {
    guard_file(crate::diagnostics::launch_guard::astral_launch_guard_mark_hidden);
}

/// The phone shows Discord, so what happens from here on counts again.
pub fn opened_seen() {
    guard_file(crate::diagnostics::launch_guard::astral_launch_guard_mark_shown);
}

fn guard_file(update: unsafe fn(*const c_char, usize) -> core::ffi::c_int) {
    if let Some(current) = app() {
        let (directory, length) = raw(&current.state);
        unsafe { update(directory, length) };
    }
}

pub fn discord_sound_silenced(sound: &str) -> bool {
    crate::lua::host::events::silence_sound(sound) || pack_sounds::play(sound)
}

const FIRST_FRAME_MARK: &str = "first frame";

pub fn mark_visible() {
    visibility::set(true);
    crate::lua::host::timers::woke();
    crate::settings::store::set_away(false);
    crate::support::trace::mark(FIRST_FRAME_MARK);
    gateway_watchdog::set_hidden(false);
    usage_hours::shown();
    guard_file(crate::diagnostics::launch_guard::astral_launch_guard_mark_shown);

    if STARTED.load(Ordering::Acquire) {
        guard_file(crate::diagnostics::exit_record::astral_exit_record_clear);
        cloud::foreground();
        gateway_watchdog::foreground();
        held_replies::deliver_when_signed_in();
        crate::settings::pages::returned_from_link_settings();

        crate::lua::host::exceptions::situation_changed();

        if let Some(current) = app() {
            theme_schedule::follow(current);
        }
    }
}

pub fn mark_hidden() {
    visibility::set(false);
    gateway_watchdog::set_hidden(true);
    crate::settings::pages::self_update::discord_left();
    theme_schedule::stop_awaiting();
    usage_hours::hidden();
    notification_log::save();
    crate::settings::store::set_away(true);
    expected_listeners::remember();
    guard_file(crate::diagnostics::launch_guard::astral_launch_guard_mark_hidden);
    guard_file(crate::diagnostics::exit_record::astral_exit_record_mark_ended);
}

pub fn mark_ready() {
    if crate::settings::pages::stored_value("fps-overlay").and_then(|value| value.as_bool())
        == Some(true)
    {
        pages::show_fps_overlay(true);
    }

    guard_file(crate::diagnostics::launch_guard::astral_launch_guard_succeed);

    let undecided = cause_search::note_healthy();

    if let Some(current) = app().filter(|_| !undecided) {
        crate::plugins::rollback::settle(&std::path::Path::new(&current.state).join("plugins"));
    }

    guard_file(crate::diagnostics::exit_record::astral_exit_record_clear);
}

pub fn rewrite(ops: &[u8]) -> Option<Vec<u8>> {
    if crate::wire::properties::refused() {
        return None;
    }

    let _held = wire();
    let mut buffer = ffi::WireBuffer::new();
    let started = std::time::Instant::now();
    let changed = lua_host::while_drawing(|| unsafe {
        crate::wire::rewrite::astral_settings_rewrite(ops.as_ptr(), ops.len(), buffer.pointer())
    }) != 0;
    crate::diagnostics::frame_blame::record_run(
        "astral wire",
        "view batch",
        started,
        std::time::Instant::now(),
    );

    if !changed {
        unsafe { crate::wire::identifiers::astral_wire_note_identifiers(ops.as_ptr(), ops.len()) };
        return None;
    }

    let bytes = buffer.bytes().to_vec();
    unsafe { crate::wire::identifiers::astral_wire_note_identifiers(bytes.as_ptr(), bytes.len()) };

    Some(bytes)
}

pub fn plugins() -> String {
    host::json_text(&lua_host::plugins_json())
}

pub fn set_enabled(identifier: &str, enabled: bool) {
    lua_host::set_enabled(identifier, enabled);
}

pub fn eval(identifier: &str, code: &str) -> String {
    lua_host::eval(identifier, code)
}

fn identifier_of(node: i32) -> Option<String> {
    let mut buffer = [0u8; IDENTIFIER_CAPACITY];
    let _held = wire();

    let found = unsafe {
        crate::wire::identifiers::astral_wire_identifier(
            node,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
        )
    };

    if found == 0 {
        return None;
    }

    let end = buffer
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(buffer.len());

    Some(String::from_utf8_lossy(&buffer[..end]).into_owned())
}

pub use crate::wire::ids::{last_press, log_press, presses_after, remember_press};

pub fn press(node: i32) -> Option<pressable::Pressable> {
    let identifier = identifier_of(node)?;

    if crate::lua::host::events::pick_expression(&identifier) {
        return Some(pressable::Pressable::Inserted);
    }

    pressable::press(&identifier).then(|| pressable::pressable(&identifier))
}

pub fn pressable_node(node: i32) -> bool {
    identifier_of(node).is_some_and(|identifier| {
        !matches!(
            pressable::pressable(&identifier),
            pressable::Pressable::Ignored
        )
    })
}

pub fn long_press(node: i32) -> bool {
    identifier_of(node).is_some_and(|identifier| pressable::long_press(&identifier))
}

pub fn composer_event(event: &[u8]) -> Option<Vec<u8>> {
    if event.is_empty() || event.len() > COMPOSER_EVENT_LIMIT {
        return None;
    }

    let mut before = ffi::WireBuffer::new();

    (unsafe {
        crate::wire::composer::astral_wire_composer_event(
            event.as_ptr(),
            event.len(),
            before.pointer(),
        )
    } != 0)
        .then(|| before.bytes().to_vec())
}

/// Notes the pictures that are held, for the menu that opens next.
pub fn hold_media(node: i32) {
    let held = {
        let _held = wire();
        crate::wire::media::posted_under(node)
    };

    if !held.is_empty() {
        crate::lua::host::nodes::set_menu_media(held);
    }
}

pub fn touch_message(node: i32, row: i64) {
    let (message, channel) = {
        let _held = wire();

        let message = if row >= 0 {
            crate::wire::message_menu::astral_wire_message_for_row(node, row)
        } else {
            crate::wire::message_menu::astral_wire_message_for_node(node)
        };

        (message, crate::wire::ids::astral_wire_current_channel())
    };

    if message != 0 {
        crate::lua::host::nodes::set_menu_message(
            channel_of_message(message).unwrap_or(channel),
            message,
        );
    }
}

pub fn press_message(event: crate::lua::enums::Event, message: u64) -> bool {
    if message == 0 || !crate::lua::host::events::subscribed(event) {
        return false;
    }

    let channel =
        channel_of_message(message).unwrap_or_else(crate::wire::ids::astral_wire_current_channel);

    crate::lua::host::events::press_message(event, channel, message)
}

pub fn press_row(event: crate::lua::enums::Event, list: i32, row: i64) -> bool {
    if row < 0 || !crate::lua::host::events::subscribed(event) {
        return false;
    }

    let message = {
        let _held = wire();
        crate::wire::message_menu::astral_wire_message_for_row(list, row)
    };

    press_message(event, message)
}

fn channel_of_message(message: u64) -> Option<u64> {
    crate::discord::cache::message_channel(&message.to_string())?
        .parse()
        .ok()
}

pub fn pending_updates() -> Vec<u8> {
    use crate::wire;
    let _held = self::wire();
    let mut merged = Vec::new();
    collect(&mut merged, |buffer| unsafe {
        wire::commands::astral_wire_take_commands(buffer)
    });
    collect(&mut merged, |buffer| unsafe {
        wire::mentions::astral_wire_retry_mentions(buffer)
    });
    collect(&mut merged, |buffer| unsafe {
        wire::profile_tabs::astral_wire_refresh_profile_tabs(buffer)
    });
    collect(&mut merged, |buffer| unsafe {
        wire::regions::astral_wire_refresh_regions(buffer)
    });
    collect(&mut merged, |buffer| unsafe {
        wire::springs::astral_wire_take_springs(buffer)
    });
    let authors_learned = wire::decorate::take_authors_learned();

    if wire::backdrop::take_gradient_changed() {
        wire::patch::refresh_all_node_patches();
        wire::refresh_scope::widen();
        refresh_parts();
    }

    let refresh = REFRESH_DECORATIONS.swap(false, Ordering::AcqRel);
    let busy = wire::patch::astral_wire_take_refresh_busy() != 0;

    if refresh || busy {
        let _scope = wire::refresh_scope::Refreshing::begin(busy);
        collect(&mut merged, |buffer| unsafe {
            wire::message_text::astral_wire_refresh_message_texts(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::decorate::astral_wire_refresh_author_tags(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::labels::astral_wire_refresh_labels(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::decorate::astral_wire_refresh_message_backgrounds(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::code_blocks::astral_wire_refresh_code_blocks(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::patch::astral_wire_refresh_node_patches(buffer)
        });
        collect(&mut merged, |buffer| unsafe {
            wire::insert::astral_wire_refresh_node_inserts(buffer)
        });

        if wire::patch::astral_wire_take_refresh_busy() != 0 {
            wire::refresh_scope::widen();
            REFRESH_DECORATIONS.store(true, Ordering::Release);
        }
    } else if authors_learned {
        collect(&mut merged, |buffer| unsafe {
            wire::decorate::astral_wire_refresh_author_tags(buffer)
        });
    }

    unsafe { wire::identifiers::astral_wire_note_identifiers(merged.as_ptr(), merged.len()) };
    merged
}

pub fn tweens_active() -> bool {
    let _held = wire();

    crate::wire::tween::astral_wire_tweens_active() != 0
}

/// Stops endless motion, such as pulsing dots, while the phone asks for less of it, and tells addons to look again.
pub fn set_reduced_motion(reduced: bool) {
    if crate::wire::loops::set_reduced(reduced) {
        host::wake_tweens();
        emit_event(Event::ScreenChange.value());
    }
}

/// Holds living backgrounds still while the phone is in Low Power Mode or warm.
pub fn set_power_saving(saving: bool) {
    if crate::wire::loops::saving() != saving {
        crate::wire::loops::set_saving(saving);
        host::wake_tweens();
        crate::lua::host::exceptions::situation_changed();
    }
}

/// Lets living backgrounds drift on when someone uses the phone again.
pub fn note_touch() {
    if crate::wire::loops::note_touch() {
        host::wake_tweens();
    }
}

/// The milliseconds until an animation has something to send, or `None` while nothing moves.
pub fn tween_wait(now_ms: f64) -> Option<f64> {
    crate::wire::tween::wait_ms(now_ms)
}

pub fn tween_frame(now_ms: f64) -> Vec<u8> {
    let _held = wire();
    let mut bytes = Vec::new();
    collect(&mut bytes, |buffer| unsafe {
        crate::wire::tween::astral_wire_tween_frame(buffer, now_ms)
    });
    collect(&mut bytes, |buffer| unsafe {
        crate::wire::springs::astral_wire_take_springs(buffer)
    });

    bytes
}

/// Sends one picture change of a running score to Discord; phones call it at the frame the change belongs to.
pub fn show_score_picture(score: u64, position: usize) {
    let mut bytes = Vec::new();

    {
        let _held = wire();

        if crate::lua::host::score::show(score, position) {
            collect(&mut bytes, |buffer| unsafe {
                crate::wire::springs::astral_wire_take_springs(buffer)
            });
        }
    }

    host::deliver(&bytes);
}

pub fn slide(node: i32, payload: &[u8]) -> bool {
    if payload.is_empty() || payload.len() > SLIDE_PAYLOAD_LIMIT {
        return false;
    }

    let Some(identifier) = identifier_of(node) else {
        return false;
    };

    let mut position = 0.0;

    let decoded = {
        let _held = wire();

        unsafe {
            crate::wire::events::astral_wire_event_value(
                payload.as_ptr(),
                payload.len(),
                &raw mut position,
            )
        }
    };

    if decoded == 0 {
        return false;
    }

    if identifier.starts_with(pressable::INSERTED_SLIDER_PREFIX) {
        let fraction = {
            let _held = wire();
            crate::wire::insert::slider_fraction(node, position)
        };

        return fraction.is_some_and(|fraction| {
            crate::lua::host::nodes::slide_inserted_node(&identifier, fraction)
        });
    }

    if pressable::pressable(&identifier) != pressable::Pressable::Slider {
        return false;
    }

    crate::settings::navigator::slide_position(&identifier, position);

    true
}

pub fn back() -> bool {
    crate::settings::navigator::back()
}

pub fn page_open() -> bool {
    crate::settings::navigator::open()
}

pub fn request_decoration_refresh() {
    platform::request_decoration_refresh();
}

fn resources_directory() -> Option<&'static str> {
    app().map(|current| current.resources.as_str())
}

pub(crate) fn install_hooks() {
    crate::support::log::set_host_writer(host::log);
    crate::discord::cache::on_retry(redraw_missing);
    crate::render::image_assets::set_resources_directory(resources_directory);
}

fn redraw_missing(missing: &crate::discord::missing::Missing) {
    let scope = crate::wire::refresh_scope::Scope {
        messages: missing.messages.clone(),
        users: missing.users.clone(),
        channels: missing.channels.clone(),
        elements: missing
            .elements
            .iter()
            .map(|element| element.clone().into_bytes())
            .collect(),
    };

    if missing.is_everything || scope == Default::default() {
        request_decoration_refresh();
    } else {
        lua_host::redraw_parts(scope);
    }
}

pub fn refresh_decorations() {
    crate::lua::host::nodes::forget_decorations();
    crate::wire::patch::refresh_all_node_patches();
    crate::wire::refresh_scope::widen();
    REFRESH_DECORATIONS.store(true, Ordering::Release);
}

/// Draws the parts the waiting scope names again.
pub fn refresh_parts() {
    REFRESH_DECORATIONS.store(true, Ordering::Release);
}

pub struct CompletedRequest {
    pub request: u64,
    pub status: i64,
    pub ok: bool,
    pub url: String,
    pub headers: String,
    pub body: String,
    pub body_base64: Option<String>,
    pub error: Option<String>,
}

const MAX_STATUS: i64 = 999;
const HEADER_LIMIT: usize = 512 << 10;

pub fn complete_request(completed: CompletedRequest) {
    if completed.request == 0 {
        return;
    }

    let mut response = json!({
        "status": completed.status.clamp(0, MAX_STATUS),
        "ok": completed.ok,
        "url": completed.url,
        "body": completed.body,
    });

    if let Some(encoded) = completed.body_base64 {
        response["body_base64"] = json!(encoded);
    }

    if completed.headers.len() <= HEADER_LIMIT
        && let Ok(headers @ Value::Object(_)) = serde_json::from_str::<Value>(&completed.headers)
    {
        response["headers"] = headers;
    }

    if let Some(error) = completed.error {
        response["error"] = json!(error);
    }

    complete_network_value(completed.request, &response);
}

pub fn sheet_event(sheet: u64, action: String, value: String, closed: bool) {
    if sheet == 0 {
        return;
    }

    crate::support::executor::spawn(move || lua_host::sheet_event(sheet, &action, &value, closed));
}

pub fn complete_confirm(request: u64, accepted: bool) {
    if request != 0 && !questions::answered(request, accepted) {
        lua_host::complete_confirm(request, accepted);
    }
}

pub fn complete_media_edit(request: u64, saved: bool) {
    if request != 0 {
        lua_host::complete_media_edit(request, saved);
    }
}

pub fn background_work_started(request: u64, kind: crate::support::enums::BackgroundWork) {
    if crate::settings::pages::rebuild::work_started(request, kind) {
        return;
    }

    lua_host::background_work::started(request, kind);
}

pub fn background_work_stopped(request: u64) {
    if crate::settings::pages::rebuild::work_stopped(request) {
        return;
    }

    lua_host::background_work::stopped(request);
}

pub fn complete_date(request: u64, picked: Option<i64>) {
    if request != 0 {
        lua_host::complete_date(request, picked);
    }
}

pub fn complete_web_auth(
    request: u64,
    url: Option<String>,
    cookies: Option<String>,
    error: Option<String>,
) {
    web_auth::end(request);

    if request != 0 {
        lua_host::complete_web_auth(request, url, cookies, error);
    }
}

pub const FILE_PICK_LIMIT: usize = 1 << 20;
pub const FILE_TOO_LARGE: &str = "file exceeds 1 MiB";
pub const FILE_UNREADABLE: &str = "file could not be read";

pub fn read_picked_file(file: impl std::io::Read) -> Result<Vec<u8>, &'static str> {
    let mut contents = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, FILE_PICK_LIMIT as u64 + 1),
        &mut contents,
    )
    .map_err(|_| FILE_UNREADABLE)?;

    if contents.len() > FILE_PICK_LIMIT {
        return Err(FILE_TOO_LARGE);
    }

    Ok(contents)
}

pub fn complete_file_pick_from(request: u64, name: &str, file: impl std::io::Read) {
    if lua_host::picked_files::wants(request) {
        match lua_host::picked_files::keep(file) {
            Ok(kept) => lua_host::complete_kept_file_pick(request, name.as_bytes(), &kept),
            Err(reason) => complete_file_pick(request, None, None, Some(reason)),
        }

        return;
    }

    match read_picked_file(file) {
        Ok(contents) => complete_file_pick(request, Some(name.as_bytes()), Some(&contents), None),
        Err(reason) => complete_file_pick(request, None, None, Some(reason)),
    }
}

pub fn complete_file_pick_at(request: u64, name: &str, path: &str) {
    match std::fs::File::open(path) {
        Ok(file) => complete_file_pick_from(request, name, file),
        Err(_) => complete_file_pick(request, None, None, Some(FILE_UNREADABLE)),
    }
}

pub fn complete_file_pick(
    request: u64,
    name: Option<&[u8]>,
    data: Option<&[u8]>,
    error: Option<&str>,
) {
    if theme_import::finish(request, data, error)
        || theme_picture::finish(request, data.ok_or(error.unwrap_or_default()))
        || home_icon::finish(request, data.ok_or(error.unwrap_or_default()))
        || crate::settings::pages::addon_install::finish_pick(request, data, error)
    {
        return;
    }

    if request != 0 {
        lua_host::complete_file_pick(request, name, data, error);
    }
}

pub fn complete_text_edit(request: u64, value: Option<String>) {
    pages::complete_text_edit(request, value);
}

pub fn rewrite_push(
    title: &str,
    body: &str,
    channel: &str,
) -> crate::lua::host::events::PushRewrite {
    crate::lua::host::events::rewrite_push(&crate::lua::host::events::Push {
        title: title.to_owned(),
        body: body.to_owned(),
        channel_id: channel.to_owned(),
    })
}

pub fn notification_reply(plugin: String, channel: String, message: String, text: String) {
    held_replies::receive(
        plugin,
        channel,
        message,
        text,
        held_replies::LONGEST_WAIT,
        || {},
    );
}

pub fn emit_event(name: &str) {
    let event = Event::parse(name);

    if let Some(event @ (Event::AppForeground | Event::AppBackground)) = event {
        crate::plugins::trace::set_away(event == Event::AppBackground);
    }

    lua_host::emit_event(name);

    if event == Some(Event::AppInactive) {
        crate::settings::store::flush();
        touch_area::let_go();
    }

    if event == Some(Event::AppMemoryWarning) {
        crate::render::swatch::forget_swatches();
    }

    if event == Some(Event::AppForeground) {
        pages::refresh_catalog_if_due(false);
        changelog::open_if_new();
        star_prompt::show_when_free();
    }
}

pub fn record_exit_report(kind: &str, timestamp: i64, reason: i64, description: &str, trace: &str) {
    reports::record_process_exit(kind, timestamp, reason, description, trace);
}

pub fn export_backup() -> String {
    let Some(current) = app() else {
        return String::new();
    };

    theme::export_backup(current)
}

pub fn apply_backup(contents: &str) -> Option<String> {
    let Some(current) = app() else {
        return Some("astral is not ready".to_owned());
    };

    theme::apply_backup(current, contents)
}

pub fn wants_http(method: &str, host_name: &str, path: &str) -> bool {
    crate::lua::host::http::wants_http(method, host_name, path)
}

pub fn intercept_http_request(request: &mut HttpRequest) -> HttpDecision {
    crate::lua::host::http::intercept_request(request)
}

pub fn intercept_http_response(request: &HttpRequest, response: &mut HttpResponse) -> bool {
    crate::lua::host::http::intercept_response(request, response)
}

fn parsed_host_request(frame: &[u8]) -> Option<HttpRequest> {
    let parsed = crate::network::host_requests::parse(frame)?;

    Some(HttpRequest {
        method: parsed.method,
        url: parsed.url,
        path: parsed.path,
        headers: parsed.headers,
        body: parsed.body,
        ..HttpRequest::default()
    })
}

fn rebuilt_host_request(frame: &[u8], request: &HttpRequest) -> Vec<u8> {
    crate::network::host_requests::rebuild(
        frame,
        &crate::network::host_requests::Request {
            method: request.method.clone(),
            url: request.url.clone(),
            path: request.path.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        },
    )
}

pub fn host_request_wanted(frame: &[u8]) -> bool {
    parsed_host_request(frame).is_some_and(|request| {
        crate::lua::host::http::wants_http(
            &request.method,
            &crate::support::address::host_of(&request.url),
            &request.path,
        )
    })
}

const SINK_DROPPED_HEADERS: [&str; 3] = ["authorization", "cookie", "content-type"];

fn sink_answer(response: &HttpResponse) -> Option<String> {
    let headers: Vec<(Vec<u8>, Vec<u8>)> = response
        .headers
        .iter()
        .map(|(name, value)| (name.clone().into_bytes(), value.clone().into_bytes()))
        .collect();
    let sink = String::from_utf8_lossy(&crate::network::sink::respond_with(
        i32::try_from(response.status).unwrap_or_default(),
        &headers,
        &response.body,
    ))
    .into_owned();

    (!sink.is_empty()).then_some(sink)
}

pub fn answered_get_url(url: &str) -> Option<String> {
    let host = crate::support::address::host_of(url);
    let path = crate::support::address::path_of(url);

    if !crate::lua::host::http::wants_http("GET", &host, &path) {
        return None;
    }

    let mut request = HttpRequest {
        method: "GET".to_owned(),
        url: url.to_owned(),
        path,
        headers: Vec::new(),
        body: Vec::new(),
        ..HttpRequest::default()
    };

    let decision = crate::lua::host::http::intercept_request(&mut request);

    match decision.response {
        Some(response) => sink_answer(&response),
        None => decision.changed.then_some(request.url),
    }
}

pub fn intercept_host_request(frame: &[u8]) -> Option<Vec<u8>> {
    let parsed = parsed_host_request(frame)?;
    let mut request = parsed.clone();
    let decision = crate::lua::host::http::intercept_request(&mut request);

    if let Some(response) = decision.response {
        let sink = sink_answer(&response)?;

        let answered = HttpRequest {
            method: "GET".to_owned(),
            path: crate::support::address::path_of(&sink),
            url: sink,
            body: Vec::new(),
            headers: parsed
                .headers
                .into_iter()
                .filter(|(name, _)| !SINK_DROPPED_HEADERS.contains(&name.as_str()))
                .collect(),
            ..HttpRequest::default()
        };

        return Some(rebuilt_host_request(frame, &answered));
    }

    passed_requests::remember(&request);

    decision
        .changed
        .then(|| rebuilt_host_request(frame, &request))
}

pub fn rewrite_host_call(frame: &[u8]) -> Option<Vec<u8>> {
    let mut buffer = ffi::WireBuffer::new();

    (unsafe {
        crate::wire::host_calls::astral_host_call_rewrite(
            frame.as_ptr(),
            frame.len(),
            buffer.pointer(),
        )
    } != 0)
        .then(|| buffer.bytes().to_vec())
}

pub fn needs_gateway_events() -> bool {
    crate::lua::host::events::needs_gateway_events() || bridge_compare::is_on()
}

pub fn process_outgoing_gateway(message: &str) -> Option<String> {
    bridge_compare::hook_gateway(bridge_compare::Kind::GatewayOut);
    gateway_watchdog::outbound(message);
    crate::lua::host::outgoing::process_outgoing_gateway(message.as_bytes())
}

pub fn process_outgoing_voice_gateway(message: &str) -> Option<String> {
    crate::lua::host::voice_gateway::process_outgoing(message.as_bytes())
}

pub fn process_voice_gateway_message(message: &str) -> Option<String> {
    crate::lua::host::voice_gateway::process_incoming(message.as_bytes())
}

pub fn request_new_gateway_session() {
    gateway_watchdog::request_new_session();
}

pub fn take_invalid_gateway_session() -> bool {
    gateway_watchdog::take_invalid_session()
}

pub fn process_gateway_message(message: &str) -> Option<String> {
    bridge_compare::hook_gateway(bridge_compare::Kind::GatewayIn);
    gateway_watchdog::inbound(message);
    crate::lua::host::events::process_gateway_message(message.as_bytes())
}

pub fn is_current_user(host_name: &str, path: &str) -> bool {
    crate::network::policy::is_current_user_request(host_name, path)
}

pub fn staff_dev_tools_enabled() -> bool {
    app().is_some_and(|current| current.flag("astral", "staff-devtools", false))
}

pub fn with_staff_user(body: &str) -> Option<String> {
    staff_dev_tools_enabled()
        .then(|| crate::network::policy::with_staff_user(body.as_bytes()))
        .flatten()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn with_staff_ready(message: &str) -> Option<String> {
    staff_dev_tools_enabled()
        .then(|| crate::network::policy::with_staff_ready(message.as_bytes()))
        .flatten()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn note_blocked_request() {
    BLOCKED_REQUESTS.fetch_add(1, Ordering::Relaxed);
}

pub fn sink_url() -> String {
    crate::network::sink::url()
}

pub fn icon_path(name: &str) -> String {
    let path = theme::plugin_icon_path(name);

    if !path.is_empty() {
        return path;
    }

    let generated = theme::generated_image_path(name);

    if !generated.is_empty() {
        return generated;
    }

    app()
        .map(|current| current.icon_path(name))
        .unwrap_or_default()
}

pub fn font_faces() -> String {
    app().map_or_else(
        || "{\"ready\":false}".to_owned(),
        |current| {
            let mut faces = current.font_faces();
            faces["ready"] = serde_json::json!(true);
            faces.to_string()
        },
    )
}

pub fn emoji_url(codepoints: &str) -> String {
    app()
        .map(|current| current.emoji_url(codepoints))
        .unwrap_or_default()
}

pub fn composer_styles(value: &str) -> String {
    host::json_text(&crate::lua::host::events::composer_styles(value.as_bytes()))
}

fn refresh_emoji() {
    let bytes = {
        let _held = wire();
        let mut bytes = Vec::new();
        collect(&mut bytes, |buffer| unsafe {
            crate::wire::emoji::astral_wire_refresh_emoji(buffer)
        });
        bytes
    };

    host::deliver(&bytes);
    host::request(Request::RefreshEmoji);
}

fn wears_pack(current: &App, kind: PackKind) -> bool {
    crate::plugins::worn_draft::wears(kind.setting())
        || current.active_pack(kind) != state::DEFAULT_PACK
}

fn refresh_images(current: &App) {
    let pack_shown = wears_pack(current, PackKind::Icons);
    state::PACK_ICONS_SHOWN.store(pack_shown, Ordering::Release);
    state::PACKED_SIMPLE_LOGO.store(
        pack_shown && !current.icon_path("astral_logo-simple").is_empty(),
        Ordering::Release,
    );
    let next = state::IMAGE_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let generation = if pack_shown { next } else { 0 };

    let bytes = {
        let _held = wire();
        let mut bytes = Vec::new();
        collect(&mut bytes, |buffer| unsafe {
            crate::wire::images::astral_wire_refresh_images(buffer, generation)
        });
        bytes
    };

    host::deliver(&bytes);
}

pub(crate) fn soft_restart_without_reload(current: &App) {
    current.invalidate_packs();
    refresh_images(current);
    theme::apply(current, &theme::active(current));
    tweaks::apply(current);
    refresh_emoji();
    refresh_settings();
}

pub(crate) fn soft_restart(current: &App) -> usize {
    let plugins = reload_enabled_plugins();
    soft_restart_without_reload(current);

    plugins
}

fn reload_enabled_plugins() -> usize {
    let plugins = lua_host::plugins_json();
    let enabled: Vec<String> = plugins
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| plugin.get("enabled").and_then(Value::as_bool) == Some(true))
        .filter_map(|plugin| plugin.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    lua_host::reload_all(&enabled);

    enabled.len()
}

fn select_pack(current: &App, kind: PackKind, identifier: &str) -> bool {
    if !current.select_pack(kind, identifier) {
        return false;
    }

    show_pack(current, kind);

    true
}

fn show_pack(current: &App, kind: PackKind) {
    match kind {
        PackKind::Icons => {
            refresh_images(current);
            crate::settings::navigator::refresh();
        }
        PackKind::Emoji => refresh_emoji(),
        PackKind::Fonts => {
            host::request(Request::RefreshSettings);
        }
        PackKind::Sounds => {}
        PackKind::Shaders => living::redraw(),
    }
}

fn pack_installed(current: &App, kind: PackKind, identifier: &str) {
    current.invalidate_packs();

    if current.active_pack(kind) == identifier {
        show_pack(current, kind);
    }
}

pub fn refresh_settings() {
    crate::settings::navigator::refresh();
    host::request(Request::RefreshSettings);
}

pub fn restart_softly() -> usize {
    app().map_or(0, soft_restart)
}

pub fn page_action(route: &str, key: &str) -> Option<String> {
    crate::settings::pages::action(route, key, std::sync::Arc::new(refresh_settings))
}

pub fn refresh_catalog(force: bool) {
    pages::refresh_catalog_if_due(force);
}

pub fn stop_list_reason(build: DiscordBuild) -> Option<String> {
    crate::plugins::marketplace::stop_list_reason(build)
}

pub fn ai_tool_call(request: u64, name: &str, arguments: &str) -> String {
    let arguments: Value = serde_json::from_str(arguments).unwrap_or(Value::Null);

    lua_host::ai::call_tool(request, name, &arguments)
}

pub fn complete_ai_generation(request: u64, result: &Value) {
    if tweak_words::answered(request, result) {
        return;
    }

    lua_host::ai::forget_tools(request);
    complete_platform_callback(request, result);
}

pub fn complete_platform_callback(request: u64, result: &Value) {
    if request != 0 {
        lua_host::socket_event(request, result, true);
    }
}

pub fn complete_capture(request: u64, outcome: Result<lua_host::capture::Captured, &str>) {
    if !theme_picture::finish_capture(request, &outcome)
        && !home_icon::finish_capture(request, &outcome)
    {
        lua_host::capture::complete(request, outcome);
    }
}

pub fn motion_sample(sample: lua_host::motion::Sample) {
    lua_host::motion::sample(sample);
}

pub fn complete_network_request(request: u64, response: &str) {
    if request == 0 {
        return;
    }

    let parsed: Value = serde_json::from_str(response)
        .unwrap_or_else(|_| json!({ "error": "unreadable response" }));
    complete_network_value(request, &parsed);
}

pub fn complete_network_value(request: u64, response: &Value) {
    if request == 0 {
        return;
    }

    if request == cloud::account::AUTHORIZE {
        return cloud::account::authorized(response);
    }

    lua_host::complete_network_request(request, response);
}

pub fn set_menu_message(channel: u64, message: u64) {
    if message != 0 {
        crate::lua::host::nodes::set_menu_message(
            channel_of_message(message).unwrap_or(channel),
            message,
        );
    }
}

pub fn emoji_animated() -> bool {
    app().is_some_and(App::emoji_animated)
}

pub fn developer_log(line: &str) {
    dev_server::append_log(line);
}

pub fn decorations_pending() -> bool {
    REFRESH_DECORATIONS.load(Ordering::Acquire)
        || crate::wire::decorate::authors_learned()
        || crate::wire::backdrop::gradient_changed()
        || crate::lua::host::nodes::decorations_queued()
        || crate::wire::profile_tabs::dirty()
        || crate::wire::regions::dirty()
}

pub fn custom_emoji_pack() -> bool {
    app().is_some_and(|current| wears_pack(current, PackKind::Emoji))
}

/// Records the crashes and hangs MetricKit describes, which ended by `until`, in seconds since 1970.
pub fn record_diagnostics(payload: &str, images: &str, until: i64) -> usize {
    let images: Value = serde_json::from_str(images).unwrap_or(Value::Null);

    let text = |key: &str| {
        images
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };

    crate::diagnostics::metrickit::set_app_images(crate::diagnostics::metrickit::AppImages {
        loaded: images
            .get("loaded")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        executable: text("executable"),
        frameworks: text("frameworks"),
    });

    reports::record_diagnostics(&serde_json::from_str(payload).unwrap_or(Value::Null), until)
}

pub fn record_https_check(check: &str) {
    crate::diagnostics::env_report::record_https_check(
        serde_json::from_str(check).unwrap_or(Value::Null),
    );
}

pub fn overlay_view_gone(identifier: &str) {
    if identifier.starts_with(overlays::IDENTIFIER_PREFIX) {
        let identifier = identifier.to_owned();
        crate::support::executor::spawn(move || overlays::dismissed_identifier(&identifier));
    }
}

pub fn sheet_input_changed(identifier: &str, text: &str) {
    if !phoenix_sheets::input_changed(identifier, text) {
        crate::settings::navigator::search(identifier, text);
    }
}

/// Whether Discord's screen is up, so sheets can open over it.
pub fn sheets_ready() -> bool {
    overlays::ready()
}

/// Opens a plugin's sheet in Discord's own sheet view, when core can draw every item in it.
pub fn open_plugin_sheet(sheet: u64, spec: &serde_json::Value) -> bool {
    if !phoenix_sheets::supports(spec) {
        return false;
    }

    let events: phoenix_sheets::EventHandler =
        std::sync::Arc::new(move |action: &str, value: &str, closed: bool| {
            crate::lua::host::sheet_event(sheet, action, value, closed);
        });

    phoenix_sheets::open(sheet, spec, events)
}

pub fn confirm(request: u64, question: &Question) -> bool {
    let answered: std::sync::Arc<dyn Fn(u64, bool) + Send + Sync> =
        std::sync::Arc::new(|request, accepted| {
            crate::support::executor::spawn(move || complete_confirm(request, accepted));
        });

    if phoenix_sheets::confirm(request, question, answered) {
        return true;
    }

    host::request(host::Request::Confirm { request, question }).flag()
}

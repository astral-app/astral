use crate::plugins::capability::Capability;
use crate::support::question::{Detail, Question};
use core::ffi::c_char;
use core::sync::atomic::{AtomicBool, Ordering};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde_json::{Value, json};

use crate::app::forwarded_notifications;
use crate::app::notices::{Notice, announce};
use crate::lua::host::rooms;
use crate::plugins::bundles::is_part;
use crate::plugins::listing_details;
use crate::plugins::listing_texts;
use crate::plugins::marketplace::InstallStatus;
use crate::plugins::package::reaches_any_host;
use crate::plugins::search_rank;
use crate::render::swatch::{color_text, parse_color, swatch_uri};
use crate::settings::layout;
use crate::settings::model::{Card, Chip, Empty, Page, Row, Search, Section, ToolButton, Toolbar};
use crate::settings::store::{AstralSettingsHandle, store};
use crate::support::bridge::AstralRustString;
use crate::support::host_callback::{AstralCallback, Changed, Reply};
use crate::support::translations::{tr, tr_with};

const PLUGIN_ROUTE: &str = "plugin:";
const PLUGIN_SETTINGS_ROUTE: &str = "plugin-settings:";
const BUILT_IN_ROW: &str = "built-in:";
const PLUGIN_COLOR_ROUTE: &str = "plugin-color:";
const PLUGIN_CHOICE_ROUTE: &str = "plugin-choice:";

const TARGETED_ROUTES: [&str; 14] = [
    PLUGIN_ROUTE,
    PLUGIN_SETTINGS_ROUTE,
    PLUGIN_COLOR_ROUTE,
    PLUGIN_CHOICE_ROUTE,
    bundles::ROUTE,
    super::entity_picker_page::ROUTE,
    super::plugin_scope_page::ROUTE,
    super::exceptions_page::ROUTE,
    super::exceptions_page::EDIT_ROUTE,
    super::reviews_page::ROUTE,
    super::review_page::ROUTE,
    super::tweaks_page::PART_ROUTE,
    super::local_addons_page::ONE_ROUTE,
    super::listing_page::ROUTE,
];

const LEAVE_ROOM: &str = "leave-room.";
const CATALOG_REFRESH_SECONDS: i64 = 6 * 60 * 60;

pub mod addon_install;
mod bundles;
mod catalog_checks;
mod changes;
pub mod commands;
pub mod console;
pub mod crash_fixes;
pub mod earlier_versions;
mod empty;
pub mod everywhere;
pub mod following;
mod messages;
mod options;
mod permissions;
mod plugin_states;
mod reading;
pub mod rebuild;
pub mod repository_removal;
pub mod self_update;
mod setup_share;
mod sideload;
pub mod smoothness;
pub mod space;
pub mod startup_timings;
pub mod sync_lock;
pub mod update_route;
pub mod update_track;
mod updates;

pub use catalog_checks::{catalog_refresh_due, catalog_retry_delay, refresh_catalog_if_due};
pub use setup_share::{link as setup_link, parse as parse_setup, share_theme};
pub use sideload::{Installed, Variant, installs_with_side_store, release_ipa, sideloader_links};

pub(super) const ROW_LINK: i64 = 0;
pub(super) const ROW_SWITCH: i64 = 1;
pub(super) const ROW_INFO: i64 = 2;
pub(super) const ROW_SELECTED: i64 = 4;
pub(super) const ROW_CHOICE: i64 = 5;
pub(super) const ROW_NUMBER: i64 = 6;
pub(super) const ROW_ACTION: i64 = 7;
pub(super) const ROW_SEGMENTED: i64 = 9;
pub(super) const ROW_SEGMENT: i64 = 10;
pub(super) const ROW_TIMELINE: i64 = 11;
const MAX_SEGMENTS: usize = 4;

/// An action row drawn red, like Discord's `TableRow` danger variant, for something that cannot be undone.
pub(super) const ROW_DANGER: i64 = 8;

pub type HostCall = unsafe fn(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
    callback: AstralCallback,
) -> AstralRustString;

struct Platform {
    host: Option<HostCall>,
    settings: usize,
    version: String,
}

static PLATFORM: RwLock<Platform> = RwLock::new(Platform {
    host: None,
    settings: 0,
    version: String::new(),
});

static FILTER: Mutex<String> = Mutex::new(String::new());
static PLUGIN_SORT: Mutex<String> = Mutex::new(String::new());
static MARKET_SORT: Mutex<String> = Mutex::new(String::new());
static MARKET_FILTER: Mutex<String> = Mutex::new(String::new());
static QUERIES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
pub(crate) const GENERAL: &str = "general";
const OPTIONS_ICON: &str = "res://ic_mana_filters_horizontal";
static MARKET_KIND: Mutex<String> = Mutex::new(String::new());
static DESIGN_KIND: Mutex<String> = Mutex::new(String::new());

struct DesignKind {
    tab: &'static str,
    title: &'static str,
    list: &'static str,
    pack: &'static str,
    market: &'static str,
    icon: &'static str,
}

const DESIGN_KINDS: [DesignKind; 7] = [
    DesignKind {
        tab: "themes",
        title: "ASTRAL_MARKET_THEMES",
        list: "themes",
        pack: "theme",
        market: "theme",
        icon: "res://ic_mana_paint_palette",
    },
    DesignKind {
        tab: "icons",
        title: "ASTRAL_MARKET_ICON_PACKS",
        list: "icon_packs",
        pack: "icon_pack",
        market: "icon-pack",
        icon: "res://ic_mana_image",
    },
    DesignKind {
        tab: "emoji",
        title: "ASTRAL_MARKET_EMOJI_PACKS",
        list: "emoji_packs",
        pack: "emoji_pack",
        market: "emoji-pack",
        icon: "res://ic_mana_reaction",
    },
    DesignKind {
        tab: "fonts",
        title: "ASTRAL_MARKET_FONT_PACKS",
        list: "font_packs",
        pack: "font_pack",
        market: "font-pack",
        icon: "res://ic_mana_letters",
    },
    DesignKind {
        tab: "sounds",
        title: "ASTRAL_MARKET_SOUND_PACKS",
        list: "sound_packs",
        pack: "sound_pack",
        market: "sound-pack",
        icon: "res://ic_mana_soundboard",
    },
    DesignKind {
        tab: "shaders",
        title: "ASTRAL_SHADERS",
        list: "shaders",
        pack: "shader",
        market: "shader",
        icon: "res://ic_mana_sparkles",
    },
    DesignKind {
        tab: "bundles",
        title: "ASTRAL_MARKET_BUNDLES",
        list: "bundles",
        pack: bundles::PACK,
        market: "bundle",
        icon: bundles::ICON,
    },
];

const CHOSEN_BY_EYE: [&str; 6] = [
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "shader",
    "bundle",
];

const MARKET_KINDS: [(&str, &str); 8] = [
    ("plugin", "ASTRAL_MARKET_PLUGINS"),
    ("theme", "ASTRAL_MARKET_THEMES"),
    ("icon-pack", "ASTRAL_MARKET_ICON_PACKS"),
    ("emoji-pack", "ASTRAL_MARKET_EMOJI_PACKS"),
    ("font-pack", "ASTRAL_MARKET_FONT_PACKS"),
    ("sound-pack", "ASTRAL_MARKET_SOUND_PACKS"),
    ("shader", "ASTRAL_SHADERS"),
    ("bundle", "ASTRAL_MARKET_BUNDLES"),
];

#[optimize(size)]
fn platform<T>(read: impl FnOnce(&Platform) -> T) -> T {
    read(
        &PLATFORM
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

#[optimize(size)]
fn version() -> String {
    platform(|platform| platform.version.clone())
}

#[optimize(size)]
fn version_with_commit() -> String {
    let commit = crate::app::state::app()
        .map(|app| app.commit.clone())
        .unwrap_or_default();

    match commit.as_str() {
        "" | "unknown" => version(),
        commit => format!("{} · {commit}", version()),
    }
}

#[optimize(size)]
fn call_host(method: &str, arguments: &Value, callback: AstralCallback) -> Value {
    let Some(host) = platform(|platform| platform.host) else {
        drop(crate::support::host_callback::adopt_reply(callback));
        return Value::Null;
    };

    let arguments = arguments.to_string();

    let result = unsafe {
        host(
            method.as_ptr().cast(),
            method.len(),
            arguments.as_ptr().cast(),
            arguments.len(),
            callback,
        )
    };

    if result.bytes.is_null() {
        return Value::Null;
    }

    let text = crate::support::bridge::take(result);
    serde_json::from_slice(&text).unwrap_or(Value::Null)
}

#[optimize(size)]
pub(crate) fn host(method: &str, arguments: &Value) -> Value {
    reading::list(method, || {
        changes::around(method, arguments, || {
            call_host(method, arguments, AstralCallback::none())
        })
    })
}

#[optimize(size)]
fn host_with(method: &str, arguments: &Value, changed: Changed) -> Value {
    call_host(method, arguments, AstralCallback::from_changed(changed))
}

#[optimize(size)]
pub(super) fn host_reply(method: &str, arguments: &Value, reply: Reply) -> Value {
    call_host(method, arguments, AstralCallback::from_reply(reply))
}

#[optimize(size)]
pub(super) fn capable(name: &str) -> bool {
    host("capabilities", &json!([]))[name]
        .as_bool()
        .unwrap_or(false)
}

#[optimize(size)]
pub(crate) fn host_text(method: &str) -> String {
    host(method, &json!([]))
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[optimize(size)]
pub(crate) fn host_list(method: &str) -> Vec<Value> {
    match host(method, &json!([])) {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

#[optimize(size)]
fn settings_handle() -> *const AstralSettingsHandle {
    match platform(|platform| platform.settings) {
        0 => crate::app::state::app().map_or(core::ptr::null(), |app| app.settings_handle()),
        handle => handle as *const AstralSettingsHandle,
    }
}

#[optimize(size)]
fn with_settings<T>(fallback: T, work: impl FnOnce(&mut crate::settings::store::Store) -> T) -> T {
    match unsafe { store(settings_handle()) } {
        Some(mut guard) => work(&mut guard),
        None => fallback,
    }
}

#[optimize(size)]
fn has_settings() -> bool {
    platform(|platform| platform.settings != 0)
}

#[optimize(size)]
fn setting(key: &str) -> bool {
    with_settings(false, |settings| settings.get_boolean("astral", key, false))
}

#[optimize(size)]
pub fn stored_value(key: &str) -> Option<Value> {
    with_settings(None, |settings| settings.get("astral", key))
}

#[optimize(size)]
pub fn store_value(key: &str, value: Value) {
    store_setting(key, value);
}

#[optimize(size)]
fn store_setting(key: &str, value: Value) {
    if with_settings(false, |settings| settings.set("astral", key, value)) {
        save_settings_soon();
    }
}

#[optimize(size)]
fn save_settings_soon() {
    unsafe { crate::settings::store::save_soon(settings_handle()) };
}

#[optimize(size)]
fn toggle(key: &str) {
    if has_settings() {
        store_setting(key, json!(!setting(key)));
    }
}

/// Plugins the user installed. Internal plugins are part of astral: their settings sit on the General page.
#[optimize(size)]
fn user_plugins() -> Vec<Value> {
    plugins()
        .into_iter()
        .filter(|plugin| !flag(plugin, "internal"))
        .collect()
}

#[optimize(size)]
fn plugins() -> Vec<Value> {
    match host("plugins", &json!([])) {
        Value::Array(list) => by_name(list),
        _ => Vec::new(),
    }
}

#[optimize(size)]
fn by_name(mut list: Vec<Value>) -> Vec<Value> {
    list.sort_by_cached_key(|entry| listing_texts::name(entry).to_lowercase());
    list
}

#[optimize(size)]
pub(super) fn string(object: &Value, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[optimize(size)]
fn string_or(object: &Value, key: &str, fallback: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_owned()
}

#[optimize(size)]
fn flag(object: &Value, key: &str) -> bool {
    object.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[optimize(size)]
fn number(object: &Value, key: &str) -> f64 {
    object.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

#[optimize(size)]
pub(super) fn array(object: &Value, key: &str) -> Vec<Value> {
    object
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

#[optimize(size)]
pub(super) fn row(key: &str, title: &str, icon: &str, kind: i64) -> Row {
    Row::new(key, title, icon, kind)
}

#[optimize(size)]
pub(super) fn section(title: &str, rows: Vec<Row>) -> Section {
    Section::new(title, rows)
}

#[optimize(size)]
pub(super) fn page(title: &str, sections: Vec<Section>) -> Page {
    Page::new(title, sections)
}

#[optimize(size)]
pub(super) fn plugin_with_id(identifier: &str) -> Option<Value> {
    match host("plugin", &json!([identifier])) {
        Value::Null => plugins()
            .into_iter()
            .find(|plugin| string(plugin, "id") == identifier),
        found => found.is_object().then_some(found),
    }
}

#[optimize(size)]
pub(super) fn local_time(seconds: i64) -> String {
    let Some((parts, _)) = crate::support::local_clock::local_time(seconds) else {
        return String::new();
    };

    let mut buffer = [0u8; 64];

    let written = unsafe {
        libc::strftime(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            c"%Y-%m-%d %H:%M".as_ptr(),
            &parts,
        )
    };

    String::from_utf8_lossy(&buffer[..written]).into_owned()
}

#[optimize(size)]
fn report_time(report: &Value) -> String {
    let when = string(report, "when");

    if !when.is_empty() {
        return when;
    }

    local_time(number(report, "time") as i64)
}

#[optimize(size)]
fn crashes_row() -> Row {
    let count = host_list("crashReports").len();
    let crashes = row(
        "crashes",
        tr("ASTRAL_RECENT_CRASHES"),
        "res://ic_mana_clock",
        ROW_LINK,
    );

    if count == 0 {
        crashes
    } else {
        crashes.detail(count.to_string())
    }
}

#[optimize(size)]
fn blamed_plugin(report: &Value, installed: &[Value]) -> Option<Value> {
    let identifier = string(report, "plugin");
    installed
        .iter()
        .find(|plugin| !identifier.is_empty() && string(plugin, "id") == identifier)
        .cloned()
}

#[optimize(size)]
fn crash_status(report: &Value, fix: Option<&crash_fixes::Known>) -> String {
    if let Some(fix) = fix {
        return fix.status.clone();
    }

    if let Some(number) = report
        .get("issue")
        .and_then(|issue| issue.get("number"))
        .and_then(Value::as_u64)
    {
        return tr_with("ASTRAL_CRASH_ISSUE", &[("number", number.to_string())]);
    }

    if flag(report, "sent") {
        return tr("ASTRAL_CRASH_REPORT_SENT").to_owned();
    }

    tr("ASTRAL_CRASH_TAP_TO_REPORT").to_owned()
}

#[optimize(size)]
fn crash_row(index: usize, report: &Value, installed: &[Value]) -> Row {
    let icon = if string(report, "kind") == "plugin" {
        "res://ic_mana_puzzle_piece"
    } else {
        "res://ic_mana_bug"
    };

    let plugin = blamed_plugin(report, installed);
    let mut details = vec![report_time(report)];

    if let Some(plugin) = &plugin {
        details.push(string(plugin, "name"));

        if !plugin_enabled(plugin) && crate::plugins::crash_holds::is_held(&string(plugin, "id")) {
            details.push(tr("ASTRAL_CRASH_TURNED_OFF").to_owned());
        }
    }

    let fix = crash_fixes::of(report, installed);
    details.push(crash_status(report, fix.as_ref()));
    let mut result = row(
        &format!("report.{index}"),
        &string(report, "title"),
        icon,
        ROW_LINK,
    )
    .subtitle(details.join(" · "));

    if let Some(update) = fix.and_then(|fix| fix.update) {
        result = result.button(format!("{}{index}", crash_fixes::UPDATE), update, false);
    } else if plugin.as_ref().is_some_and(plugin_enabled) {
        result = result.button(
            format!("crash-disable.{index}"),
            tr("ASTRAL_CRASH_DISABLE_PLUGIN"),
            true,
        );
    }

    result
}

const NOTIFICATION_LOG_ROUTE: &str = "notification-log";

#[optimize(size)]
fn notification_log_row() -> Row {
    let count = crate::app::notification_log::newest_first().len();
    let log = row(
        NOTIFICATION_LOG_ROUTE,
        tr("ASTRAL_NOTIFICATION_LOG"),
        "res://ic_mana_bell",
        ROW_LINK,
    );

    if count == 0 {
        log
    } else {
        log.detail(count.to_string())
    }
}

#[optimize(size)]
fn notification_entry_row(index: usize, entry: &crate::app::notification_log::Entry) -> Row {
    let kind = match entry.kind {
        crate::app::notification_log::Kind::Toast => tr("ASTRAL_NOTIFICATION_LOG_TOAST"),
        crate::app::notification_log::Kind::Notification => {
            tr("ASTRAL_NOTIFICATION_LOG_NOTIFICATION")
        }
    };

    let title = if entry.title.is_empty() {
        kind
    } else {
        entry.title.as_str()
    };

    let subtitle = [
        entry.body.as_str(),
        &format!("{kind} · {}", local_time(entry.seconds)),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n");

    row(
        &format!("notification.{index}"),
        title,
        "res://ic_mana_bell",
        ROW_INFO,
    )
    .subtitle(subtitle)
}

#[optimize(size)]
fn notification_log_page() -> Page {
    let entries = crate::app::notification_log::newest_first();
    let mut rows: Vec<Row> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| notification_entry_row(index, entry))
        .collect();

    if rows.is_empty() {
        rows.push(row(
            "no-notifications",
            tr("ASTRAL_NOTIFICATION_LOG_EMPTY"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }

    let mut sections = vec![section("", rows)];

    if !entries.is_empty() {
        sections.push(section(
            "",
            vec![row(
                "notification-log-clear",
                tr("ASTRAL_NOTIFICATION_LOG_CLEAR"),
                "res://ic_mana_trash",
                ROW_ACTION,
            )],
        ));
    }

    page(tr("ASTRAL_NOTIFICATION_LOG"), sections)
}

#[optimize(size)]
fn crashes_page() -> Page {
    let reports = host_list("crashReports");
    let installed = plugins();
    let mut rows: Vec<Row> = reports
        .iter()
        .enumerate()
        .map(|(index, report)| crash_row(index, report, &installed))
        .collect();

    if rows.is_empty() {
        rows.push(row(
            "no-reports",
            tr("ASTRAL_NO_CRASHES_OR_PLUGIN_FAILURES"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }

    let automatic = row(
        "crash-reports",
        tr("ASTRAL_CRASH_AUTO_REPORT"),
        "res://ic_mana_bug",
        ROW_SWITCH,
    )
    .subtitle(tr("ASTRAL_CRASH_AUTO_REPORT_SUBTITLE"))
    .on(setting("crash-reports"));
    let mut sections = vec![section("", vec![automatic]), section("", rows)];

    if !reports.is_empty() {
        sections.push(section(
            "",
            vec![row(
                "crash-clear",
                tr("ASTRAL_CRASH_CLEAR"),
                "res://ic_mana_trash",
                ROW_ACTION,
            )],
        ));
    }

    page(tr("ASTRAL_RECENT_CRASHES"), sections)
}

#[optimize(size)]
fn disable_blamed_plugin(index: usize) {
    let reports = host_list("crashReports");

    let Some(plugin) = reports
        .get(index)
        .and_then(|report| blamed_plugin(report, &plugins()))
    else {
        return;
    };

    let identifier = string(&plugin, "id");
    set_enabled(&identifier, false);
    crate::plugins::crash_holds::hold(&identifier);
}

struct Context {
    discord_version: String,
    compatibility: String,
}

#[optimize(size)]
fn context() -> Context {
    let value = host("context", &json!([]));

    Context {
        discord_version: string(&value, "discordVersion"),
        compatibility: string(&value, "compatibility"),
    }
}

const LINK_OPENING_ROW: &str = "link-opening";
static IN_LINK_SETTINGS: AtomicBool = AtomicBool::new(false);

#[optimize(size)]
fn link_opening_row() -> Option<Row> {
    crate::app::host::request(crate::app::host::Request::LinksOpenElsewhere)
        .flag()
        .then(|| {
            row(
                LINK_OPENING_ROW,
                tr("ASTRAL_OPEN_LINKS_HERE"),
                "res://ic_mana_link",
                ROW_LINK,
            )
            .subtitle(tr("ASTRAL_OPEN_LINKS_HERE_SUBTITLE"))
        })
}

pub fn returned_from_link_settings() {
    if IN_LINK_SETTINGS.swap(false, Ordering::AcqRel) {
        crate::settings::navigator::refresh();
    }
}

#[optimize(size)]
fn forwarded_notifications_row() -> Option<Row> {
    let install = crate::app::reports::install();

    if flag(&install, "android") || !string(&install, "jailbreak").is_empty() {
        return None;
    }

    Some(
        row(
            forwarded_notifications::SETTING,
            tr("ASTRAL_FORWARD_NOTIFICATIONS"),
            "res://ic_mana_bell",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_FORWARD_NOTIFICATIONS_SUBTITLE"))
        .on(setting(forwarded_notifications::SETTING)),
    )
}

const DEV_BRIDGES_ROW: &str = "dev-bridges";
const DEV_BRIDGE_PREFIX: &str = "dev-bridge.";
const PAIRING_CODE_LIMIT: usize = 24;

#[optimize(size)]
fn dev_bridge_rows() -> Vec<Row> {
    if !setting("developer-mode") {
        return Vec::new();
    }

    crate::app::bridge_discovery::browse();

    crate::app::bridge_discovery::found()
        .iter()
        .enumerate()
        .map(|(index, found)| {
            row(
                &format!("{DEV_BRIDGE_PREFIX}{index}"),
                &found.name,
                "res://ic_mana_link",
                ROW_LINK,
            )
            .subtitle(tr("ASTRAL_DEV_BRIDGE_SUBTITLE"))
        })
        .collect()
}

#[optimize(size)]
fn pair_with_bridge(index: &str) {
    let Some(found) = index
        .parse::<usize>()
        .ok()
        .and_then(|index| crate::app::bridge_discovery::found().into_iter().nth(index))
    else {
        return;
    };

    host_reply(
        "editText",
        &json!([tr("ASTRAL_DEV_BRIDGE_CODE_TITLE"), "", PAIRING_CODE_LIMIT]),
        Arc::new(move |code: Option<String>| {
            let Some(code) = code else { return };

            match crate::app::bridge_discovery::pair_with(&found, &code) {
                Some(address) => crate::app::host::toast(
                    &tr_with("ASTRAL_LINK_DEV_PAIRED", &[("address", address)]),
                    "",
                ),
                None => crate::app::host::toast(tr("ASTRAL_DEV_BRIDGE_WRONG_CODE"), ""),
            }
        }),
    );
}

#[optimize(size)]
fn developer_subtitle() -> String {
    if setting("developer-mode") {
        tr_with("ASTRAL_PAIRING_CODE", &[("code", host_text("pairingCode"))])
    } else {
        tr("ASTRAL_RUN_PLUGINS_THAT_ASTRAL_HAS_NOT").to_owned()
    }
}

#[optimize(size)]
fn staff_subtitle() -> &'static str {
    if capable("restartGatewaySession") {
        tr("ASTRAL_UNLOCK_DISCORDS_STAFF_DEVTOOLS")
    } else {
        tr("ASTRAL_UNLOCK_DISCORDS_STAFF_DEVTOOLS_RELAUNCH_DISCORD")
    }
}

pub const LAYOUT_VALUES: [&str; 12] = [
    "version",
    "astral-version",
    "discord-version",
    "developer-subtitle",
    "staff-subtitle",
    "discord-support",
    "auto-update",
    "update-notifications",
    updates::TITLE,
    updates::CAPTION,
    updates::ICON,
    updates::TONE,
];

pub const LAYOUT_ROWS: [&str; 19] = [
    "sync",
    LINK_OPENING_ROW,
    permissions::ROUTE,
    DEV_BRIDGES_ROW,
    "crashes",
    "notification-log",
    forwarded_notifications::SETTING,
    messages::ROUTE,
    changes::ROUTE,
    startup_timings::ROUTE,
    smoothness::ROUTE,
    space::ROUTE,
    console::ROUTE,
    "addon-updates",
    update_track::SETTING,
    "built-in:astral.app-icons",
    "built-in:astral.cutout",
    "built-in:astral.arrange",
    "built-in:astral.network-inspector",
];

pub const LAYOUT_SECTIONS: [&str; 1] = ["built-in"];

struct PageSource {
    context: Context,
}

impl layout::Source for PageSource {
    #[optimize(size)]
    fn value(&self, name: &str) -> Value {
        match name {
            "version" => json!(format!("v{}", version_with_commit())),
            "astral-version" => json!(format!("v{}", version())),
            "discord-version" => json!(self.context.discord_version),
            "developer-subtitle" => json!(developer_subtitle()),
            "staff-subtitle" => json!(staff_subtitle()),
            "discord-support" => json!(if self.context.compatibility == "ready" {
                tr("ASTRAL_SUPPORTED")
            } else {
                tr("ASTRAL_UNSUPPORTED")
            }),
            "auto-update" => json!(auto_updates()),
            "update-notifications" => json!(update_notifications()),
            _ => updates::value(name),
        }
    }

    #[optimize(size)]
    fn rows(&self, name: &str) -> Vec<Row> {
        match name {
            "sync" => vec![super::sync_page::general_row()],
            "crashes" => vec![crashes_row()],
            LINK_OPENING_ROW => link_opening_row().into_iter().collect(),
            permissions::ROUTE => vec![permissions::link_row()],
            NOTIFICATION_LOG_ROUTE => vec![notification_log_row()],
            forwarded_notifications::SETTING => forwarded_notifications_row().into_iter().collect(),
            messages::ROUTE => vec![messages::link_row()],
            changes::ROUTE => vec![changes::link_row()],
            startup_timings::ROUTE => vec![startup_timings::link_row()],
            smoothness::ROUTE => vec![smoothness::link_row()],
            space::ROUTE => vec![space::link_row()],
            console::ROUTE => console::link_row(),
            "addon-updates" => updates::addon_rows(),
            update_track::SETTING => [update_track::rows(), self_update::rows()].concat(),
            DEV_BRIDGES_ROW => dev_bridge_rows(),
            _ => name
                .strip_prefix(BUILT_IN_ROW)
                .and_then(plugin_with_id)
                .filter(|plugin| flag(plugin, "internal") && plugin_enabled(plugin))
                .map(|plugin| built_in_rows(&plugin))
                .unwrap_or_default(),
        }
    }

    #[optimize(size)]
    fn section(&self, name: &str) -> Option<Section> {
        match name {
            "built-in" => built_in_section(),
            _ => None,
        }
    }

    #[optimize(size)]
    fn setting(&self, key: &str) -> bool {
        setting(key)
    }
}

#[optimize(size)]
fn declared_page(route: &str, context: Context) -> Page {
    layout::render(route, &PageSource { context }).unwrap_or_else(|| page("astral", Vec::new()))
}

#[optimize(size)]
fn plugin_enabled(plugin: &Value) -> bool {
    flag(plugin, "enabled") && !flag(plugin, "failed")
}

#[optimize(size)]
fn option_lock(setting: &str) -> Option<&'static Mutex<String>> {
    match setting {
        "plugins.filter" => Some(&FILTER),
        "plugins.sort" => Some(&PLUGIN_SORT),
        "market.sort" => Some(&MARKET_SORT),
        "market.filter" => Some(&MARKET_FILTER),
        _ => None,
    }
}

#[optimize(size)]
fn selected_option(setting: &str, fallback: &str) -> String {
    let current = option_lock(setting)
        .map(|lock| {
            lock.lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        })
        .unwrap_or_default();

    if current.is_empty() {
        fallback.into()
    } else {
        current
    }
}

#[optimize(size)]
fn filter() -> String {
    selected_option("plugins.filter", "all")
}

#[optimize(size)]
pub fn search(key: &str, text: &str) -> bool {
    let mut queries = QUERIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    match queries.iter_mut().find(|(current, _)| current == key) {
        Some((_, query)) if query == text => false,
        Some((_, query)) => {
            if query.is_empty() || text.is_empty() {
                everywhere::forget();
            }

            text.clone_into(query);
            true
        }
        None => {
            queries.push((key.to_owned(), text.to_owned()));
            true
        }
    }
}

#[optimize(size)]
fn query(key: &str) -> String {
    QUERIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .find(|(current, _)| current == key)
        .map(|(_, query)| query.clone())
        .unwrap_or_default()
}

#[optimize(size)]
fn matches_query(entry: &Value, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || [
            string(entry, "name"),
            string(entry, "description"),
            listing_texts::name(entry),
            listing_texts::description(entry),
            author_names(entry),
            string(entry, "id"),
        ]
        .iter()
        .any(|field| field.to_lowercase().contains(&needle))
}

#[optimize(size)]
fn tool_button(key: &str, icon: &str) -> ToolButton {
    ToolButton {
        key: key.to_owned(),
        icon: icon.to_owned(),
    }
}

#[optimize(size)]
fn chip(key: String, title: &str, selected: bool) -> Chip {
    Chip {
        key,
        title: title.to_owned(),
        selected,
    }
}

#[optimize(size)]
fn search_toolbar(key: &str, placeholder: &'static str, buttons: Vec<ToolButton>) -> Toolbar {
    Toolbar {
        search: Some(Search {
            key: key.to_owned(),
            placeholder: tr(placeholder).to_owned(),
            value: query(key),
        }),
        buttons,
        chips: Vec::new(),
    }
}

#[optimize(size)]
fn matches_filter(plugin: &Value, current: &str) -> bool {
    match current {
        "enabled" => plugin_enabled(plugin),
        "disabled" => !plugin_enabled(plugin),
        plugin_states::ATTENTION => plugin_states::needs_attention(plugin),
        _ => true,
    }
}

pub use crate::lua::host::ui::mana_asset;

#[optimize(size)]
fn plugin_icon(plugin: &Value) -> String {
    if !string(plugin, "iconSvg").is_empty()
        && let Some(registered) = host("pluginIconSVG", &json!([plugin])).as_str()
    {
        return registered.to_owned();
    }

    mana_asset(&string(plugin, "icon"))
}

#[optimize(size)]
pub(super) fn permission_description(permission: &str) -> (String, &'static str) {
    if let Some(module) = crate::lua::host::phoenix::module_of_permission(permission) {
        return (
            tr_with(
                "ASTRAL_PERMISSION_PHOENIX_MODULE",
                &[("module", module.to_owned())],
            ),
            "res://ic_mana_shield",
        );
    }

    match Capability::parse(permission) {
        Some(capability) => (capability.description().to_owned(), capability.icon()),
        None => (
            tr_with(
                "ASTRAL_UNKNOWN_PERMISSION",
                &[("permission", permission.to_owned())],
            ),
            "res://ic_mana_circle_information",
        ),
    }
}

#[optimize(size)]
fn author_names(plugin: &Value) -> String {
    array(plugin, "authors")
        .iter()
        .map(|author| string(author, "name"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[optimize(size)]
fn author_avatars(plugin: &Value) -> Vec<String> {
    if flag(plugin, "internal") {
        return vec![crate::app::network::ASTRAL_ICON_URL.to_owned()];
    }

    array(plugin, "authors")
        .iter()
        .take(3)
        .enumerate()
        .map(
            |(index, author)| match host("authorAvatar", &json!([string(author, "id"), index])) {
                Value::String(avatar) => avatar,
                _ => format!("https://cdn.discordapp.com/embed/avatars/{}.png", index % 6),
            },
        )
        .collect()
}

#[optimize(size)]
fn has_plugin_settings(plugin: &Value) -> bool {
    !flag(plugin, "internal")
        && [
            "switches",
            "textSettings",
            "settingsButtons",
            "settingsNotices",
        ]
        .iter()
        .any(|kind| !array(plugin, kind).is_empty())
}

#[optimize(size)]
fn setting_entries(plugin: &Value) -> Vec<(Value, bool)> {
    let mut entries: Vec<(Value, bool)> = Vec::new();
    entries.extend(
        array(plugin, "switches")
            .into_iter()
            .map(|entry| (entry, false)),
    );
    entries.extend(
        array(plugin, "textSettings")
            .into_iter()
            .map(|entry| (entry, true)),
    );
    entries.extend(
        array(plugin, "settingsButtons")
            .into_iter()
            .map(|entry| (entry, false)),
    );
    entries.extend(
        array(plugin, "settingsNotices")
            .into_iter()
            .map(|entry| (entry, false)),
    );
    entries.sort_by(|left, right| {
        number(&left.0, "order")
            .partial_cmp(&number(&right.0, "order"))
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    entries
}

#[optimize(size)]
fn built_in_rows(plugin: &Value) -> Vec<Row> {
    let identifier = string(plugin, "id");
    setting_entries(plugin)
        .iter()
        .map(|(entry, text_setting)| placed_row(&identifier, entry, *text_setting))
        .collect()
}

#[optimize(size)]
fn placed_row(identifier: &str, entry: &Value, text_setting: bool) -> Row {
    let mut result = if !text_setting && !array(entry, "options").is_empty() {
        searchable_choice_row(entry)
    } else {
        setting_row(entry, text_setting)
    };

    result.key = format!("{BUILT_IN_ROW}{identifier}/{}", result.key);
    result
}

/// Internal plugins a page in pages.toml already places with a `built-in:<id>` row insert.
#[optimize(size)]
fn placed_built_ins() -> Vec<&'static str> {
    layout::pages()
        .values()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.rows)
        .filter_map(|row| row.insert.strip_prefix(BUILT_IN_ROW))
        .collect()
}

#[optimize(size)]
fn built_in_section() -> Option<Section> {
    let placed = placed_built_ins();
    let rows: Vec<Row> = plugins()
        .iter()
        .filter(|plugin| flag(plugin, "internal") && plugin_enabled(plugin))
        .filter(|plugin| !placed.contains(&string(plugin, "id").as_str()))
        .flat_map(built_in_rows)
        .collect();
    (!rows.is_empty()).then(|| section(tr("ASTRAL_BUILT_IN_FEATURES"), rows))
}

#[optimize(size)]
fn built_in_action(key: &str, changed: &Changed) -> Option<Option<String>> {
    let (prefix, rest) = key.split_once(BUILT_IN_ROW)?;
    let (identifier, inner) = rest.split_once('/')?;
    Some(plugin_action(
        identifier,
        &format!("{prefix}{inner}"),
        changed,
    ))
}

#[optimize(size)]
fn plugin_card(plugin: &Value) -> Card {
    let mut card = Card {
        key: format!("plugin.{}", string(plugin, "id")),
        title: listing_texts::name(plugin),
        authors: author_names(plugin),
        avatars: author_avatars(plugin),
        has_settings: has_plugin_settings(plugin),
        description: listing_texts::description(plugin),
        version: format!("v{}", string(plugin, "version")),
        icon: plugin_icon(plugin),
        on: plugin_enabled(plugin),
        failed: flag(plugin, "failed"),
        locked: flag(plugin, "internal") || flag(plugin, "library"),
        ..Card::default()
    };

    if flag(plugin, "internal") {
        card.group = tr("ASTRAL_REQUIRED_PLUGINS").to_owned();
    } else if flag(plugin, "library") {
        card.group = tr("ASTRAL_LIBRARIES").to_owned();
    }

    // An unsigned plugin only runs in developer mode, so it takes Unbound's development-copy tag.
    if !flag(plugin, "signed") {
        card.badge = tr("ASTRAL_UNSIGNED").to_owned();
    }

    card.error = plugin_states::explanation(plugin).unwrap_or_default();

    card
}

#[optimize(size)]
fn conflict_detail(plugin: &Value) -> Option<String> {
    let conflicts = array(plugin, "conflicts");
    let first = conflicts.first()?;
    let names: Vec<String> = conflicts.iter().map(listing_texts::name).collect();
    let target = array(first, "on")
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Some(tr_with(
        "ASTRAL_PLUGIN_CONFLICT",
        &[("plugins", names.join(", ")), ("target", target)],
    ))
}

#[optimize(size)]
fn sort_plugins(plugins: &mut [&Value]) {
    match selected_option("plugins.sort", "name").as_str() {
        "enabled" => plugins.sort_by_key(|plugin| !plugin_enabled(plugin)),
        "author" => plugins.sort_by_cached_key(|plugin| author_names(plugin).to_lowercase()),
        _ => {}
    }
}

#[optimize(size)]
fn plugins_page() -> Page {
    let plugins = user_plugins();
    let current = filter();
    let search = query("plugins");
    let mut installed: Vec<&Value> = plugins
        .iter()
        .filter(|plugin| matches_filter(plugin, &current) && matches_query(plugin, &search))
        .collect();
    sort_plugins(&mut installed);
    let cards: Vec<Card> = installed.into_iter().map(plugin_card).collect();
    let mut result = page(tr("ASTRAL_PLUGINS"), Vec::new());
    result.toolbar = Some(search_toolbar(
        "plugins",
        "ASTRAL_SEARCH_PLUGINS",
        vec![
            tool_button("browse", "res://ic_mana_download"),
            tool_button(addon_install::BUTTON, "res://ic_mana_link_plus"),
            tool_button("options", OPTIONS_ICON),
        ],
    ));

    if cards.is_empty() {
        result.empty = Some(if plugins.is_empty() {
            empty::nothing_installed("plugin")
        } else if !search.trim().is_empty() {
            empty::no_results()
        } else {
            empty::filtered_out(&current, "plugin")
        });
    }

    result.cards = cards;
    result
}

#[optimize(size)]
fn missing_plugin_page() -> Page {
    let mut result = page(tr("ASTRAL_PLUGIN"), Vec::new());
    result.empty = Some(Empty {
        icon: "res://ic_mana_puzzle_piece".to_owned(),
        body: tr("ASTRAL_THIS_PLUGIN_IS_NO_LONGER_INSTALLED").to_owned(),
        ..Empty::default()
    });

    result
}

#[optimize(size)]
fn version_label(plugin: &Value) -> String {
    let version = string(plugin, "version");

    if flag(plugin, "signed") {
        format!("v{version}")
    } else {
        tr_with("ASTRAL_VERSION_UNSIGNED", &[("version", version)])
    }
}

/// The top of a plugin's page, after Unbound's addon page header.
#[optimize(size)]
fn plugin_header(plugin: &Value) -> Card {
    Card {
        key: format!("plugin.{}", string(plugin, "id")),
        title: listing_texts::name(plugin),
        authors: author_names(plugin),
        avatars: author_avatars(plugin),
        description: listing_texts::description(plugin),
        version: version_label(plugin),
        icon: plugin_icon(plugin),
        ..Card::default()
    }
}

#[optimize(size)]
pub(super) fn size_text(bytes: u64) -> String {
    const KILOBYTE: u64 = 1 << 10;
    const MEGABYTE: u64 = 1 << 20;

    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes as f64 / MEGABYTE as f64)
    } else {
        format!("{} KB", bytes.div_ceil(KILOBYTE))
    }
}

#[optimize(size)]
fn plugin_page(identifier: &str) -> Page {
    crate::lua::host::activate_for_screen(identifier, "settings");

    let Some(plugin) = plugin_with_id(identifier) else {
        return missing_plugin_page();
    };

    let listed_hosts = array(&plugin, "networkHosts");
    let network_hosts: Vec<&str> = listed_hosts.iter().filter_map(Value::as_str).collect();

    let network_hosts = if reaches_any_host(&network_hosts) {
        tr("ASTRAL_PERMISSION_ANY_HOST").to_owned()
    } else {
        network_hosts.join(", ")
    };

    let storage_kb = plugin.get("storageKb").and_then(Value::as_u64);
    let revoked_permissions = array(&plugin, "revokedPermissions");
    let undecided = permissions::undecided(&plugin);
    let mut permissions: Vec<Row> = array(&plugin, "permissions")
        .iter()
        .filter_map(Value::as_str)
        .map(|permission| {
            let (description, icon) = permission_description(permission);
            let permission_row = row(
                &format!("permission.{permission}"),
                &description,
                icon,
                ROW_INFO,
            );

            let permission_row = if revoked_permissions
                .iter()
                .any(|revoked| revoked == permission)
            {
                permission_row.detail(tr("ASTRAL_PERMISSION_REVOKED"))
            } else if undecided.iter().any(|known| known == permission) {
                permission_row.detail(tr("ASTRAL_PERMISSION_UNDECIDED"))
            } else {
                permission_row
            };

            if permission == "network" {
                permission_row.subtitle(network_hosts.clone())
            } else if let Some(kilobytes) = storage_kb.filter(|_| permission == "storage") {
                permission_row.subtitle(
                    tr("ASTRAL_PERMISSION_STORAGE_LIMIT").replace("{kb}", &kilobytes.to_string()),
                )
            } else {
                permission_row
            }
        })
        .collect();

    if permissions.is_empty() {
        permissions.push(row(
            "permission.none",
            tr("ASTRAL_NO_ACCESS_TO_DISCORD_DATA"),
            "res://ic_mana_shield",
            ROW_INFO,
        ));
    }

    let mut status = vec![if flag(&plugin, "internal") {
        row(
            "required",
            tr("ASTRAL_REQUIRED"),
            "res://ic_mana_shield",
            ROW_INFO,
        )
        .subtitle(tr("ASTRAL_REQUIRED_SUBTITLE"))
    } else {
        row(
            "enabled",
            tr("ASTRAL_ENABLED"),
            "res://ic_mana_puzzle_piece",
            ROW_SWITCH,
        )
        .on(plugin_enabled(&plugin))
    }];

    if flag(&plugin, "failed") {
        status.push(
            row(
                "error",
                tr("ASTRAL_STOPPED_AFTER_ERRORS"),
                "res://ic_mana_bug",
                ROW_INFO,
            )
            .subtitle(string(&plugin, "error")),
        );
        status.push(row(
            "retry",
            tr("ASTRAL_TRY_AGAIN"),
            "res://ic_mana_refresh",
            ROW_LINK,
        ));
    }

    status.extend(plugin_states::rows(&plugin));

    if !flag(&plugin, "internal") {
        status.push(super::plugin_scope_page::link_row(identifier));
    }

    status.extend(super::sound_volume_row::volume_row(
        identifier,
        &array(&plugin, "permissions"),
    ));

    if has_plugin_settings(&plugin) {
        status.push(row(
            "open-settings",
            tr("ASTRAL_SETTINGS"),
            "res://ic_mana_settings",
            ROW_LINK,
        ));
    }

    let mut manage = Vec::new();
    let (used, quota) = crate::lua::host::api::storage_usage(identifier);

    if used > 0 {
        manage.push(
            row(
                "storage",
                tr("ASTRAL_STORAGE"),
                "res://ic_mana_folder",
                ROW_INFO,
            )
            .detail(tr_with(
                "ASTRAL_STORAGE_USED",
                &[("used", size_text(used)), ("quota", size_text(quota))],
            )),
        );
    }

    if !flag(&plugin, "internal") && catalog_package("plugin", identifier).is_some() {
        status.push(super::reviews_page::open_row(identifier));
        status.push(super::listing_page::copy_link_row());
    }

    if !flag(&plugin, "internal") && capable("editText") && crate::app::dev_server::developer_mode()
    {
        manage.push(
            row(
                "edit-source",
                tr("ASTRAL_EDIT_SOURCE"),
                "res://ic_mana_slash_box",
                ROW_LINK,
            )
            .subtitle(tr("ASTRAL_EDIT_SOURCE_SUBTITLE")),
        );
    }

    if has_newer_data(identifier) {
        manage.push(
            row(
                NEWER_DATA,
                tr("ASTRAL_USE_NEWER_DATA"),
                "res://ic_mana_refresh",
                ROW_ACTION,
            )
            .subtitle(tr("ASTRAL_USE_NEWER_DATA_SUBTITLE")),
        );
    }

    if !flag(&plugin, "internal") {
        manage.push(reset_row());
        manage.push(
            row(
                "clear-data",
                tr("ASTRAL_CLEAR_PLUGIN_DATA"),
                "res://ic_mana_trash",
                ROW_LINK,
            )
            .subtitle(tr("ASTRAL_CLEAR_PLUGIN_DATA_SUBTITLE")),
        );
        manage.push(row(
            "uninstall",
            tr("ASTRAL_UNINSTALL"),
            "res://ic_mana_trash",
            ROW_LINK,
        ));
    }

    let mut sections = vec![
        section("", status),
        section(tr("ASTRAL_PERMISSIONS"), permissions),
    ];

    let rooms = room_rows(identifier);

    if !rooms.is_empty() {
        sections.insert(1, section(tr("ASTRAL_ROOMS"), rooms));
    }

    if !manage.is_empty() {
        sections.push(section(tr("ASTRAL_MANAGE"), manage));
    }

    let mut result = page(&listing_texts::name(&plugin), sections);
    result.header = Some(plugin_header(&plugin));

    result
}

#[optimize(size)]
fn room_rows(identifier: &str) -> Vec<Row> {
    rooms::listed(identifier)
        .into_iter()
        .map(|room| {
            let members = tr_with(
                "ASTRAL_ROOM_MEMBERS",
                &[("count", room.members.to_string())],
            );

            row(
                &format!("room.{}", room.request),
                &room.name,
                "res://ic_mana_group",
                ROW_INFO,
            )
            .subtitle(members)
            .button(
                format!("{LEAVE_ROOM}{}", room.request),
                tr("ASTRAL_ROOM_LEAVE"),
                true,
            )
        })
        .collect()
}

#[optimize(size)]
fn edit_source(identifier: &str, plugin: &Value, changed: &Changed) {
    use crate::plugins::source_edit;

    let directory = std::path::PathBuf::from(string(plugin, "directory"));

    let Some(source) = source_edit::read_main(&directory) else {
        return;
    };

    let title = source_edit::main_path(&directory)
        .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let (identifier, changed) = (identifier.to_owned(), changed.clone());

    host_reply(
        "editText",
        &json!([title, source, source_edit::MAX_SOURCE_BYTES, true]),
        Arc::new(move |edited: Option<String>| {
            let Some(edited) = edited else { return };

            match source_edit::save_main(&directory, &edited) {
                Ok(()) => crate::lua::host::reload(&identifier),
                Err(error) => crate::support::log::log(
                    crate::support::log::ERROR,
                    "plugins",
                    &format!("Failed to save the source of {identifier}: {error}"),
                ),
            }

            changed();
        }),
    );
}

#[optimize(size)]
fn reset_row() -> Row {
    row(
        "reset",
        tr("ASTRAL_RESET_SETTINGS"),
        "res://ic_mana_refresh",
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_RETURN_EVERY_OPTION_TO_ITS_DEFAULT"))
}

#[optimize(size)]
fn setting_icon(entry: &Value) -> String {
    let icon = string(entry, "icon");

    if icon.is_empty() || icon.starts_with("res://") || icon.starts_with("https://") {
        return icon;
    }

    mana_asset(&icon)
}

const COLOR_PRESETS: [(&str, u32); 14] = [
    ("Blurple", 0xFF58_65F2),
    ("ASTRAL_BLUE", 0xFF3B_82F6),
    ("ASTRAL_CYAN", 0xFF06_B6D4),
    ("ASTRAL_TEAL", 0xFF14_B8A6),
    ("ASTRAL_GREEN", 0xFF23_A55A),
    ("ASTRAL_LIME", 0xFF84_CC16),
    ("ASTRAL_YELLOW", 0xFFF0_B232),
    ("ASTRAL_ORANGE", 0xFFF9_7316),
    ("ASTRAL_RED", 0xFFF2_3F43),
    ("ASTRAL_PINK", 0xFFEC_4899),
    ("ASTRAL_PURPLE", 0xFF8B_5CF6),
    ("ASTRAL_GREY", 0xFF80_848E),
    ("ASTRAL_WHITE", 0xFFFF_FFFF),
    ("ASTRAL_BLACK", 0xFF00_0000),
];

#[optimize(size)]
fn swatch(argb: u32) -> String {
    String::from_utf8_lossy(&swatch_uri(argb)).into_owned()
}

#[optimize(size)]
pub(super) fn color_icon(value: &str) -> String {
    parse_color(value.as_bytes()).map_or_else(|| "res://ic_mana_paint_palette".to_owned(), swatch)
}

#[optimize(size)]
fn is_color_text(value: &str) -> bool {
    value.is_empty() || parse_color(value.as_bytes()).is_some()
}

#[optimize(size)]
fn color_row(entry: &Value) -> Row {
    let value = string(entry, "value");

    let detail = if value.is_empty() {
        tr("ASTRAL_AUTOMATIC").to_owned()
    } else {
        value.clone()
    };

    row(
        &format!("color.{}", string(entry, "key")),
        &string(entry, "title"),
        &color_icon(&value),
        ROW_LINK,
    )
    .detail(detail)
}

#[optimize(size)]
pub(super) fn text_setting_for(plugin: &Value, key: &str) -> Option<Value> {
    listed_setting(plugin, "textSettings", key)
}

/// A setting of a plugin, or one of the exceptions to its settings, by the name its rows go under.
#[optimize(size)]
fn listed_setting(plugin: &Value, kind: &str, key: &str) -> Option<Value> {
    array(plugin, kind)
        .into_iter()
        .chain(array(plugin, "exceptions"))
        .find(|entry| string(entry, "key") == key)
}

#[optimize(size)]
fn split_target(target: &str) -> Option<(&str, &str)> {
    target.rsplit_once(':')
}

#[optimize(size)]
fn plugin_color_page(target: &str) -> Page {
    let Some((identifier, key)) = split_target(target) else {
        return plugin_page(target);
    };

    let Some(entry) = plugin_with_id(identifier).and_then(|plugin| text_setting_for(&plugin, key))
    else {
        return plugin_page(identifier);
    };

    let value = string(&entry, "value");
    let current = parse_color(value.as_bytes());
    let mut matched = value.is_empty();
    let mut presets = vec![row(
        "swatch.auto",
        tr("ASTRAL_AUTOMATIC"),
        "res://ic_mana_paint_palette",
        if value.is_empty() {
            ROW_SELECTED
        } else {
            ROW_CHOICE
        },
    )];

    for (name, argb) in COLOR_PRESETS {
        let hex = color_text(argb);
        let selected = current == Some(argb);
        matched = matched || selected;
        presets.push(row(
            &format!("swatch.{}", &hex[1..]),
            tr(name),
            &swatch(argb),
            if selected { ROW_SELECTED } else { ROW_CHOICE },
        ));
    }

    let custom = vec![
        row("hex", tr("ASTRAL_HEX_CODE"), &color_icon(&value), ROW_LINK)
            .subtitle(tr("ASTRAL_HEX_HINT"))
            .detail(if matched {
                tr("ASTRAL_EDIT").to_owned()
            } else {
                value.clone()
            }),
    ];
    page(
        &string(&entry, "title"),
        vec![
            section(tr("ASTRAL_COLORS"), presets),
            section(tr("ASTRAL_CUSTOM"), custom),
        ],
    )
}

#[optimize(size)]
fn plugin_color_action(target: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, setting_key) = split_target(target)?;

    let Some(entry) =
        plugin_with_id(identifier).and_then(|plugin| text_setting_for(&plugin, setting_key))
    else {
        return Some("..".into());
    };

    if key == "swatch.auto" {
        set_text(identifier, setting_key, "");
    } else if let Some(hex) = key.strip_prefix("swatch.") {
        set_text(identifier, setting_key, &format!("#{hex}"));
    } else if key == "hex" && capable("editText") {
        let (identifier, setting_key, changed) = (
            identifier.to_owned(),
            setting_key.to_owned(),
            changed.clone(),
        );
        host_reply(
            "editText",
            &json!([string(&entry, "title"), string(&entry, "value"), 9]),
            Arc::new(move |edited: Option<String>| {
                if let Some(edited) = edited.filter(|edited| is_color_text(edited)) {
                    set_text(&identifier, &setting_key, &edited);
                }

                changed();
            }),
        );
    }

    None
}

#[optimize(size)]
fn set_text(identifier: &str, key: &str, value: &str) {
    host("setText", &json!([identifier, key, value]));
}

#[optimize(size)]
pub(super) fn format_number(value: f64) -> String {
    if value == value.floor() {
        return format!("{value:.0}");
    }

    general(value)
}

#[optimize(size)]
fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

#[optimize(size)]
pub fn general(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }

    if value == 0.0 {
        return "0".to_owned();
    }

    let exponent = value.abs().log10().floor() as i32;

    if !(GENERAL_MIN_EXPONENT..GENERAL_DIGITS).contains(&exponent) {
        let scientific = format!("{:.*e}", (GENERAL_DIGITS - 1) as usize, value);
        let (mantissa, power) = scientific.split_once('e').unwrap_or((&scientific, "0"));
        let power: i32 = power.parse().unwrap_or(0);
        let sign = if power < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim_fraction(mantissa), power.abs());
    }

    let decimals = (GENERAL_DIGITS - 1 - exponent).max(0) as usize;
    trim_fraction(&format!("{value:.decimals$}")).to_owned()
}

const GENERAL_DIGITS: i32 = 6;
const GENERAL_MIN_EXPONENT: i32 = -4;

#[optimize(size)]
fn number_row(entry: &Value) -> Row {
    let (minimum, step, value) = (
        number(entry, "min"),
        number(entry, "step"),
        number(entry, "value"),
    );
    let steps = ((number(entry, "max") - minimum) / step).round() as i32;
    let position = ((value - minimum) / step).round() as i32;
    row(
        &format!("number.{}", string(entry, "key")),
        &string(entry, "title"),
        &setting_icon(entry),
        ROW_NUMBER,
    )
    .detail(format_number(value))
    .stepper(steps, position)
}

#[optimize(size)]
fn setting_row(entry: &Value, text_setting: bool) -> Row {
    let key = string(entry, "key");
    let title = string(entry, "title");
    let notice = string(entry, "notice");

    let mut result = if !notice.is_empty() {
        row(
            &format!("notice.{key}"),
            &title,
            notice_icon(&notice),
            ROW_INFO,
        )
    } else if flag(entry, "button") {
        row(
            &format!("button.{key}"),
            &title,
            &setting_icon(entry),
            ROW_LINK,
        )
        .detail(string(entry, "detail"))
    } else if text_setting && !string(entry, "entities").is_empty() {
        super::entity_picker_page::row_for(entry)
    } else if text_setting && flag(entry, "color") {
        color_row(entry)
    } else if text_setting {
        row(
            &format!("text.{key}"),
            &title,
            &setting_icon(entry),
            ROW_LINK,
        )
        .detail(tr("ASTRAL_EDIT"))
    } else if flag(entry, "number") {
        number_row(entry)
    } else {
        row(
            &format!("setting.{key}"),
            &title,
            &setting_icon(entry),
            ROW_SWITCH,
        )
        .on(flag(entry, "on"))
    };

    let subtitle = string(entry, "subtitle");

    if !subtitle.is_empty() {
        result.subtitle = subtitle;
    }

    result
}

#[optimize(size)]
fn notice_icon(tone: &str) -> &'static str {
    match tone {
        "danger" => "res://ic_mana_warning",
        _ => "res://ic_mana_circle_information",
    }
}

#[optimize(size)]
fn choice_setting_rows(entry: &Value) -> Vec<Row> {
    array(entry, "options")
        .iter()
        .map(|option| {
            let selected = string(option, "value") == string(entry, "value");
            let mut choice = row(
                &format!(
                    "choice.{}.{}",
                    string(entry, "key"),
                    string(option, "value")
                ),
                &string(option, "title"),
                "",
                if selected { ROW_SELECTED } else { ROW_CHOICE },
            );
            let subtitle = string(option, "subtitle");

            if !subtitle.is_empty() {
                choice.subtitle = subtitle;
            }

            choice
        })
        .collect()
}

#[optimize(size)]
fn segmented(entry: &Value) -> bool {
    flag(entry, "segmented") && (2..=MAX_SEGMENTS).contains(&array(entry, "options").len())
}

#[optimize(size)]
fn segmented_setting_rows(entry: &Value) -> Vec<Row> {
    let mut header = row(
        &format!("segmented.{}", string(entry, "key")),
        &string(entry, "title"),
        &setting_icon(entry),
        ROW_SEGMENTED,
    );
    header.subtitle = string(entry, "subtitle");
    let segments = choice_setting_rows(entry).into_iter().map(|mut segment| {
        segment.on = segment.kind == ROW_SELECTED;
        segment.kind = ROW_SEGMENT;
        segment.subtitle.clear();
        segment
    });

    core::iter::once(header).chain(segments).collect()
}

#[optimize(size)]
fn selected_option_title(entry: &Value) -> String {
    let value = string(entry, "value");
    array(entry, "options")
        .iter()
        .find(|option| string(option, "value") == value)
        .map(|option| string(option, "title"))
        .unwrap_or(value)
}

#[optimize(size)]
fn searchable_choice_row(entry: &Value) -> Row {
    let mut result = row(
        &format!("pick.{}", string(entry, "key")),
        &string(entry, "title"),
        &setting_icon(entry),
        ROW_LINK,
    )
    .detail(selected_option_title(entry));
    let subtitle = string(entry, "subtitle");

    if !subtitle.is_empty() {
        result.subtitle = subtitle;
    }

    result
}

#[optimize(size)]
fn choice_query() -> &'static Mutex<String> {
    static QUERY: OnceLock<Mutex<String>> = OnceLock::new();
    QUERY.get_or_init(|| Mutex::new(String::new()))
}

#[optimize(size)]
fn current_choice_query() -> String {
    choice_query()
        .lock()
        .map(|query| query.clone())
        .unwrap_or_default()
}

#[optimize(size)]
fn set_choice_query(text: &str) {
    if let Ok(mut query) = choice_query().lock() {
        *query = text.trim().to_owned();
    }
}

#[optimize(size)]
fn option_matches(option: &Value, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }

    let needle = query.to_lowercase();
    ["title", "subtitle", "value"]
        .iter()
        .any(|field| string(option, field).to_lowercase().contains(&needle))
}

#[optimize(size)]
fn choice_setting_for(identifier: &str, key: &str) -> Option<Value> {
    listed_setting(&plugin_with_id(identifier)?, "switches", key)
}

#[optimize(size)]
fn plugin_choice_page(target: &str) -> Page {
    let Some((identifier, key)) = split_target(target) else {
        return plugin_page(target);
    };

    let Some(entry) = choice_setting_for(identifier, key) else {
        return plugin_settings_page(identifier);
    };

    let query = current_choice_query();
    let search = row(
        "search",
        tr("ASTRAL_SEARCH"),
        &mana_asset("MagnifyingGlassIcon"),
        ROW_LINK,
    )
    .detail(if query.is_empty() {
        tr("ASTRAL_EDIT").to_owned()
    } else {
        query.clone()
    });
    let mut matches: Vec<Row> = choice_setting_rows(&entry)
        .into_iter()
        .zip(array(&entry, "options"))
        .filter(|(_, option)| option_matches(option, &query))
        .map(|(choice, _)| choice)
        .collect();

    if matches.is_empty() {
        matches.push(row("none", tr("ASTRAL_NO_MATCHES"), "", ROW_INFO));
    }

    page(
        &string(&entry, "title"),
        vec![
            section(tr("ASTRAL_SEARCH"), vec![search]),
            section(&string(&entry, "title"), matches),
        ],
    )
}

#[optimize(size)]
fn plugin_choice_action(target: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, setting_key) = split_target(target)?;
    choice_setting_for(identifier, setting_key)?;

    if key == "search" && capable("editText") {
        let changed = changed.clone();
        host_reply(
            "editText",
            &json!([tr("ASTRAL_SEARCH"), current_choice_query(), 64]),
            Arc::new(move |edited: Option<String>| {
                if let Some(edited) = edited {
                    set_choice_query(&edited);
                }

                changed();
            }),
        );
        return None;
    }

    let value = key.strip_prefix(&format!("choice.{setting_key}."))?;
    host("setChoice", &json!([identifier, setting_key, value]));
    set_choice_query("");
    Some("..".into())
}

#[optimize(size)]
fn design_kind() -> &'static DesignKind {
    let current = DESIGN_KIND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    DESIGN_KINDS
        .iter()
        .find(|kind| kind.tab == current)
        .unwrap_or(&DESIGN_KINDS[0])
}

#[optimize(size)]
fn pack_meta(pack: &Value) -> String {
    let version = string(pack, "version");
    let count = number(pack, "count") as u64;
    let parts: Vec<String> = [
        Some(version)
            .filter(|version| !version.is_empty())
            .map(|version| format!("v{version}")),
        Some(count)
            .filter(|count| *count > 0)
            .map(|count| tr_with("ASTRAL_ICON_COUNT", &[("count", count.to_string())])),
    ]
    .into_iter()
    .flatten()
    .collect();
    parts.join(" · ")
}

#[optimize(size)]
fn pack_card(pack: &Value, kind: &DesignKind, active: &str) -> Card {
    let identifier = string(pack, "id");
    let applied = identifier == active;
    let name = listing_texts::name(pack);

    Card {
        key: format!("pack.{}.{identifier}", kind.pack),
        title: if name.is_empty() {
            identifier.clone()
        } else {
            name
        },
        authors: author_names(pack),
        avatars: author_avatars(pack),
        description: listing_texts::description(pack),
        version: pack_meta(pack),
        icon: kind.icon.to_owned(),
        action: tr(if applied {
            "ASTRAL_APPLIED"
        } else {
            "ASTRAL_APPLY"
        })
        .to_owned(),
        action_primary: !applied,
        menu: crate::app::addon_removal::removable(pack),
        tag: bundles::part_label(pack),
        ..Card::default()
    }
}

#[optimize(size)]
fn theme_rows(state: &Value) -> Vec<Row> {
    let mut rows = vec![
        super::theme_editor_page::open_row(),
        row(
            "import-unbound-theme",
            tr("ASTRAL_IMPORT_UNBOUND_THEME"),
            "res://ic_mana_download",
            ROW_ACTION,
        ),
        row(
            "theme-schedule",
            tr("ASTRAL_THEME_SCHEDULE"),
            "res://ic_mana_theme_midnight",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_THEME_SCHEDULE_SUBTITLE"))
        .on(flag(state, "theme_schedule")),
        row(
            "theme-follow-system",
            tr("ASTRAL_THEME_FOLLOW_SYSTEM"),
            "res://ic_mana_mobile_phone",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_THEME_FOLLOW_SYSTEM_SUBTITLE"))
        .on(flag(state, "theme_follow_system")),
        row(
            "theme-follow-sun",
            tr("ASTRAL_THEME_FOLLOW_SUN"),
            "res://ic_mana_theme_light",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_THEME_FOLLOW_SUN_SUBTITLE"))
        .on(flag(state, "theme_follow_sun")),
    ];

    if let Some(on) = state["liquid_glass"].as_bool() {
        rows.push(
            row(
                "liquid-glass",
                tr("ASTRAL_LIQUID_GLASS"),
                "res://ic_mana_paint_palette",
                ROW_SWITCH,
            )
            .subtitle(tr("ASTRAL_LIQUID_GLASS_SUBTITLE"))
            .on(on),
        );
    }

    rows.push(super::tweaks_page::open_row());

    rows
}

#[optimize(size)]
fn design_sections(kind: &DesignKind, state: &Value) -> Vec<Section> {
    match kind.tab {
        "themes" => vec![section("", theme_rows(state))],
        "emoji" => vec![section(
            "",
            vec![
                row(
                    "emoji-animated",
                    tr("ASTRAL_ANIMATED_EMOJI"),
                    "res://ic_mana_gif",
                    ROW_SWITCH,
                )
                .subtitle(tr("ASTRAL_USE_A_PACKS_ANIMATED_EMOJI_WHERE"))
                .on(flag(state, "emoji_animated")),
            ],
        )],
        _ => Vec::new(),
    }
}

#[optimize(size)]
fn design_page() -> Page {
    let state = pack_state();
    let current = design_kind();
    let search = query("design");
    let active = state
        .get("active")
        .map(|active| string(active, current.pack))
        .unwrap_or_default();
    let chips: Vec<Chip> = DESIGN_KINDS
        .iter()
        .map(|kind| {
            chip(
                format!("design.{}", kind.tab),
                tr(kind.title),
                kind.tab == current.tab,
            )
        })
        .collect();
    let cards: Vec<Card> = array(&state, current.list)
        .iter()
        .filter(|pack| matches_query(pack, &search))
        .map(|pack| {
            if current.pack == bundles::PACK {
                bundles::card(pack)
            } else {
                pack_card(pack, current, &active)
            }
        })
        .collect();
    let mut result = page(tr("ASTRAL_DESIGN"), design_sections(current, &state));
    let mut toolbar = search_toolbar(
        "design",
        "ASTRAL_SEARCH_DESIGN",
        vec![tool_button("browse", "res://ic_mana_download")],
    );
    toolbar.chips = chips;
    result.toolbar = Some(toolbar);

    if cards.is_empty() {
        result.empty = Some(if array(&state, current.list).is_empty() {
            empty::nothing_installed(current.market)
        } else {
            empty::no_results()
        });
    }

    result.cards = cards;
    result
}

/// Asks before a theme or pack goes, since getting it back needs another download.
#[optimize(size)]
pub(super) fn ask_to_uninstall(pack: &str, identifier: &str) {
    let Some(kind) = DESIGN_KINDS.iter().find(|kind| kind.pack == pack) else {
        return;
    };

    let name = array(&pack_state(), kind.list)
        .iter()
        .find(|entry| string(entry, "id") == identifier)
        .map(listing_texts::name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| identifier.to_owned());

    let question = Question {
        title: tr_with("ASTRAL_UNINSTALL_TITLE", &[("name", name)]),
        message: tr("ASTRAL_UNINSTALL_LOOK_MESSAGE").into(),
        confirm: tr("ASTRAL_UNINSTALL").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };

    let (folder, identifier) = (format!("{}s", kind.market), identifier.to_owned());
    crate::app::questions::ask_to(&question, move || {
        host("uninstallAddon", &json!([folder, identifier]));
    });
}

#[optimize(size)]
fn design_action(key: &str, changed: Changed) -> Option<String> {
    if let Some(tab) = key.strip_prefix("design.") {
        *DESIGN_KIND
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = tab.to_owned();
        return None;
    }

    if let Some(identifier) = key.strip_prefix(bundles::MORE) {
        return Some(format!("{}{identifier}", bundles::ROUTE));
    }

    if let Some((kind, identifier)) = key
        .strip_prefix("more.pack.")
        .and_then(|rest| rest.split_once('.'))
    {
        let market = kind.replace('_', "-");

        if catalog_package(&market, identifier).is_some() {
            return Some(format!(
                "{}{market}.{identifier}",
                super::listing_page::ROUTE
            ));
        }

        ask_to_uninstall(kind, identifier);
        return None;
    }

    if let Some((kind, identifier)) = key
        .strip_prefix("pack.")
        .and_then(|rest| rest.split_once('.'))
    {
        if kind == bundles::PACK {
            bundles::toggle(identifier);
        } else {
            select_pack(kind, identifier);
        }

        return None;
    }

    match key {
        "browse" => {
            *MARKET_KIND
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = design_kind().market.to_owned();
            Some("marketplace".into())
        }
        "switch.theme-follow-system" => {
            host(
                "setThemeFollowsSystem",
                &json!([!flag(&pack_state(), "theme_follow_system")]),
            );
            None
        }
        "switch.theme-follow-sun" => {
            host(
                "setThemeFollowsSun",
                &json!([!flag(&pack_state(), "theme_follow_sun")]),
            );
            None
        }
        "switch.liquid-glass" => {
            host(
                "setLiquidGlass",
                &json!([!flag(&pack_state(), "liquid_glass")]),
            );
            None
        }
        "switch.theme-schedule" => {
            host(
                "setThemeSchedule",
                &json!([!flag(&pack_state(), "theme_schedule")]),
            );
            None
        }
        "switch.emoji-animated" => {
            set_emoji_animated(!flag(&pack_state(), "emoji_animated"));
            None
        }
        "import-unbound-theme" => {
            host_with("importUnboundTheme", &json!([]), changed);
            None
        }
        super::theme_editor_page::OPEN_KEY => Some(super::theme_editor_page::ROUTE.into()),
        super::tweaks_page::ROUTE => Some(super::tweaks_page::ROUTE.into()),
        _ => None,
    }
}

/// The route of an addon's own settings page.
pub fn settings_route_of(identifier: &str) -> String {
    format!("{PLUGIN_SETTINGS_ROUTE}{identifier}")
}

#[optimize(size)]
fn plugin_settings_page(identifier: &str) -> Page {
    let Some(plugin) = plugin_with_id(identifier).filter(|plugin| !flag(plugin, "internal")) else {
        return plugin_page(identifier);
    };

    let entries = setting_entries(&plugin);

    if entries.is_empty() {
        let mut result = page(&listing_texts::name(&plugin), Vec::new());
        result.empty = Some(Empty {
            icon: "res://ic_mana_settings".to_owned(),
            body: tr("ASTRAL_NO_PLUGIN_SETTINGS").to_owned(),
            ..Empty::default()
        });
        return result;
    }

    let mut order: Vec<String> = Vec::new();
    let mut grouped: HashMap<String, Vec<Row>> = HashMap::new();
    let mut titles: HashMap<String, String> = HashMap::new();

    for (entry, text_setting) in &entries {
        if !text_setting && flag(entry, "searchable") {
            let name = Some(string_or(entry, "section", tr("ASTRAL_SETTINGS")))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| tr("ASTRAL_SETTINGS").into());

            if !grouped.contains_key(&name) {
                grouped.insert(name.clone(), Vec::new());
                order.push(name.clone());
            }

            grouped
                .entry(name)
                .or_default()
                .extend(with_exception(entry, vec![searchable_choice_row(entry)]));
            continue;
        }

        let titled_by_section = string(entry, "section") == string(entry, "title");

        if !text_setting
            && !array(entry, "options").is_empty()
            && !titled_by_section
            && !segmented(entry)
        {
            let choice = format!("choice:{}", string(entry, "key"));
            grouped.insert(
                choice.clone(),
                with_exception(entry, choice_setting_rows(entry)),
            );
            titles.insert(choice.clone(), string(entry, "title"));
            order.push(choice);
            continue;
        }

        let name = Some(string_or(entry, "section", tr("ASTRAL_SETTINGS")))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| tr("ASTRAL_SETTINGS").into());

        if !grouped.contains_key(&name) {
            grouped.insert(name.clone(), Vec::new());
            order.push(name.clone());
        }

        let rows = if !text_setting && segmented(entry) {
            segmented_setting_rows(entry)
        } else if !text_setting && !array(entry, "options").is_empty() {
            choice_setting_rows(entry)
        } else {
            vec![setting_row(entry, *text_setting)]
        };

        grouped
            .entry(name)
            .or_default()
            .extend(with_exception(entry, rows));
    }

    let mut sections: Vec<Section> = order
        .iter()
        .map(|name| {
            section(
                titles.get(name).unwrap_or(name),
                grouped.get(name).cloned().unwrap_or_default(),
            )
        })
        .collect();
    let manage = super::exceptions_page::link_row(&plugin)
        .into_iter()
        .chain([reset_row()])
        .collect();
    sections.push(section(tr("ASTRAL_MANAGE"), manage));
    page(&listing_texts::name(&plugin), sections)
}

/// The rows of a setting, and a row for the exception that applies to it right now.
#[optimize(size)]
fn with_exception(entry: &Value, mut rows: Vec<Row>) -> Vec<Row> {
    rows.extend(super::exceptions_page::applying_row(entry));
    rows
}

/// The rows to choose a setting's value with.
#[optimize(size)]
pub(super) fn value_rows(entry: &Value) -> Vec<Row> {
    if !array(entry, "options").is_empty() {
        choice_setting_rows(entry)
    } else {
        vec![setting_row(entry, !entry["maxLength"].is_null())]
    }
}

/// A setting's value in words.
#[optimize(size)]
pub(super) fn value_text(entry: &Value) -> String {
    if !array(entry, "options").is_empty() {
        selected_option_title(entry)
    } else if flag(entry, "number") {
        format_number(number(entry, "value"))
    } else if entry["maxLength"].is_null() {
        tr(if flag(entry, "on") {
            "ASTRAL_CLOUD_SYNC_ON"
        } else {
            "ASTRAL_CLOUD_SYNC_OFF"
        })
        .to_owned()
    } else if string(entry, "value").is_empty() && flag(entry, "color") {
        tr("ASTRAL_AUTOMATIC").to_owned()
    } else {
        string(entry, "value")
    }
}

#[optimize(size)]
fn pack_state() -> Value {
    json!({
        "themes": host_list("themes"),
        "icon_packs": host_list("iconPacks"),
        "emoji_packs": host_list("emojiPacks"),
        "font_packs": host_list("fontPacks"),
        "sound_packs": host_list("soundPacks"),
        "shaders": host_list("shaders"),
        "bundles": host_list("bundles"),
        "active": {
            "theme": host_text("activeTheme"),
            "icon_pack": host_text("activeIconPack"),
            "emoji_pack": host_text("activeEmojiPack"),
            "font_pack": host_text("activeFontPack"),
            "sound_pack": host_text("activeSoundPack"),
            "shader": host_text("activeShader"),
        },
        "emoji_animated": host("emojiAnimated", &json!([])).as_bool().unwrap_or(false),
        "theme_schedule": host("themeSchedule", &json!([])).as_bool().unwrap_or(false),
        "theme_follow_system": host("themeFollowsSystem", &json!([])).as_bool().unwrap_or(false),
        "theme_follow_sun": host("themeFollowsSun", &json!([])).as_bool().unwrap_or(false),
        "liquid_glass": host("liquidGlass", &json!([])),
    })
}

#[optimize(size)]
fn set_emoji_animated(animated: bool) {
    host("setEmojiAnimated", &json!([animated]));
}

#[optimize(size)]
pub(crate) fn select_pack(kind: &str, id: &str) -> bool {
    let method = match kind {
        "theme" => "applyTheme",
        "icon_pack" => "selectIconPack",
        "emoji_pack" => "selectEmojiPack",
        "font_pack" => "selectFontPack",
        "sound_pack" => "selectSoundPack",
        "shader" => "selectShader",
        _ => return false,
    };

    host(method, &json!([id]));
    true
}

#[optimize(size)]
fn installed_versions(kind: &str) -> Rc<reading::Versions> {
    let listed = match kind {
        "theme" => "themes",
        "icon-pack" => "iconPacks",
        "emoji-pack" => "emojiPacks",
        "font-pack" => "fontPacks",
        "sound-pack" => "soundPacks",
        "shader" => "shaders",
        "bundle" => "bundles",
        _ => "plugins",
    };

    reading::versions(listed, || {
        host_list(listed)
            .iter()
            .filter(|entry| !is_part(entry))
            .map(|entry| (string(entry, "id"), string(entry, "version")))
            .collect()
    })
}

#[optimize(size)]
pub(super) fn installed_version(identifier: &str, kind: &str) -> Option<String> {
    installed_versions(kind).get(identifier).cloned()
}

/// Whether a catalog plugin comes from someone other than whoever signed the installed one.
#[optimize(size)]
fn signed_name(addon: &Value, kind: &str) -> String {
    crate::plugins::signers::addon_name(&format!("{kind}s"), &string(addon, "id"))
}

#[optimize(size)]
fn takes_over(package: &Value, kind: &str) -> bool {
    crate::plugins::marketplace::package_signer(package).is_some_and(|signer| {
        crate::plugins::signers::takes_over(&signed_name(package, kind), &signer)
    })
}

#[optimize(size)]
fn install_status(identifier: &str) -> Option<InstallStatus> {
    serde_json::from_value(host("installStatus", &json!([identifier]))).unwrap_or_default()
}

pub(super) const STOP: &str = "stop.";

#[optimize(size)]
pub fn status_text(status: &InstallStatus) -> String {
    match status {
        InstallStatus::Installing { .. } => tr("ASTRAL_STOP_INSTALLING").to_owned(),
        InstallStatus::Failed { .. } => tr("ASTRAL_INSTALL_FAILED").to_owned(),
    }
}

/// The ring that shows how far an install is, while one runs.
#[optimize(size)]
pub(super) fn progress_picture(status: &InstallStatus) -> Option<String> {
    let InstallStatus::Installing { percent } = status else {
        return None;
    };
    let picture = crate::render::progress_ring::png(*percent).to_vec();

    Some(format!(
        "res://{}",
        crate::support::generated_images::register(picture)
    ))
}

#[optimize(size)]
fn stop_install(key: &str) {
    if let Some((_, identifier)) = key.split_once('.') {
        crate::plugins::marketplace::stop_install(identifier);
    }
}

/// Says why an install did not work, in words that help where the reason is a known one.
#[optimize(size)]
pub fn failure_text(reason: &str) -> String {
    let cause = reason.rsplit(": ").next().unwrap_or(reason);

    if let Some(status) = cause.strip_prefix("HTTP ") {
        return tr_with(
            "ASTRAL_INSTALL_FAILED_SERVER",
            &[("status", status.to_owned())],
        );
    }

    if cause == "request failed" {
        return tr("ASTRAL_INSTALL_FAILED_OFFLINE").to_owned();
    }

    if cause.contains("signature") {
        return tr("ASTRAL_INSTALL_FAILED_SIGNATURE").to_owned();
    }

    if ["could not write", "could not prepare", "could not replace"]
        .iter()
        .any(|start| cause.starts_with(start))
    {
        return tr("ASTRAL_INSTALL_FAILED_STORAGE").to_owned();
    }

    reason.to_owned()
}

#[optimize(size)]
fn package_icon(package: &Value, identifier: &str) -> String {
    if let Some(plugin) = plugin_with_id(identifier) {
        return plugin_icon(&plugin);
    }

    let icon = string(package, "icon");

    if !icon.is_empty() {
        mana_asset(&icon)
    } else {
        "res://ic_mana_puzzle_piece".into()
    }
}

#[optimize(size)]
fn check_row(key: &str, title: &str) -> Row {
    let checked = row(key, title, "res://ic_mana_refresh", ROW_LINK);

    match host_text("catalogState").as_str() {
        "loading" => checked.detail(tr("ASTRAL_LOADING_THE_CATALOG")),
        "failed" => checked
            .detail(tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG"))
            .subtitle(host_text("catalogError")),
        _ => checked,
    }
}

#[optimize(size)]
fn catalog() -> Value {
    let value = host("catalog", &json!([]));
    if value.is_object() { value } else { json!({}) }
}

#[optimize(size)]
pub(super) fn listing_card(package: &Value, kind: &str) -> Card {
    package_card(package, kind, false)
}

/// Every addon on the marketplace this phone can run, by its `kind.identifier`.
#[optimize(size)]
pub(super) fn market_listings() -> Vec<(String, Value)> {
    let packages = catalog();
    let platform = platform_name();
    let discord = discord_version();

    MARKET_KINDS
        .iter()
        .flat_map(|(kind, _)| {
            array(&packages, &format!("{kind}s"))
                .into_iter()
                .map(move |package| (format!("{kind}.{}", string(&package, "id")), package))
        })
        .filter(|(_, package)| crate::plugins::compatible::runs_on(package, platform))
        .filter(|(_, package)| crate::plugins::compatible::runs_on_discord(package, &discord))
        .collect()
}

fn card_preview(package: &Value, kind: &str, identifier: &str) -> String {
    if !CHOSEN_BY_EYE.contains(&kind) || !listing_details::has_page(package) {
        return String::new();
    }

    listing_details::list_picture(kind, identifier, &string(package, "version"))
}

#[optimize(size)]
fn package_card(newest: &Value, kind: &str, is_new: bool) -> Card {
    let shown = compatible(newest.clone());
    let package = shown.as_ref().unwrap_or(newest);
    let identifier = string(package, "id");
    let installed = installed_version(&identifier, kind);
    let newer = installed
        .as_ref()
        .is_some_and(|installed| offers_update(package, installed));
    let status = install_status(&identifier);
    let replaces = installed.is_some() && takes_over(package, kind);
    let action = status
        .as_ref()
        .map(status_text)
        .unwrap_or_else(|| match &installed {
            None => tr("ASTRAL_GET").into(),
            Some(_) if replaces => tr("ASTRAL_REPLACE").into(),
            Some(_) if newer => tr("ASTRAL_UPDATE").into(),
            Some(_) => tr("ASTRAL_INSTALLED").into(),
        });

    let icon = match kind {
        "theme" => "res://ic_mana_paint_palette".to_owned(),
        "icon-pack" => "res://ic_mana_image".to_owned(),
        "emoji-pack" => "res://ic_mana_reaction".to_owned(),
        "font-pack" => "res://ic_mana_letters".to_owned(),
        "sound-pack" => "res://ic_mana_soundboard".to_owned(),
        "shader" => "res://ic_mana_sparkles".to_owned(),
        "bundle" => bundles::ICON.to_owned(),
        _ => package_icon(package, &identifier),
    };
    let action_picture = status
        .as_ref()
        .and_then(progress_picture)
        .unwrap_or_default();

    Card {
        action_key: format!("{STOP}{kind}.{identifier}"),
        action_picture,
        preview: card_preview(package, kind, &identifier),
        key: format!("{kind}.{identifier}"),
        title: listing_texts::name(package),
        authors: author_names(package),
        avatars: author_avatars(package),
        description: warned_description(package, kind),
        version: match &status {
            Some(InstallStatus::Failed { reason }) => failure_text(reason),
            _ => package_meta(package, &identifier),
        },
        icon,
        action,
        action_primary: status.is_none() && (installed.is_none() || newer || replaces),
        badge: if is_new {
            tr("ASTRAL_MARKET_NEW").to_owned()
        } else {
            String::new()
        },
        opens: true,
        ..Card::default()
    }
}

#[optimize(size)]
fn name_warning(package: &Value, kind: &str) -> Option<String> {
    crate::plugins::lookalikes::listing_warning(&format!("{kind}s"), package)
}

#[optimize(size)]
fn warned_description(package: &Value, kind: &str) -> String {
    let description = listing_texts::description(package);

    match name_warning(package, kind) {
        Some(warning) => format!("{warning}\n{description}"),
        None => description,
    }
}

#[optimize(size)]
fn package_meta(package: &Value, identifier: &str) -> String {
    crate::plugins::marketplace::keep_counts_fresh();

    let version = match crate::plugins::reviews::rating(identifier) {
        Some(rating) => format!(
            "v{} · {}",
            string(package, "version"),
            crate::plugins::reviews::summary(rating)
        ),
        None => format!("v{}", string(package, "version")),
    };

    let dated = match package_date(package) {
        date if date.is_empty() => version,
        date => format!("{version} · {date}"),
    };

    match crate::plugins::install_counts::installs(identifier) {
        0 => dated,
        installs => format!(
            "{dated} · {}",
            tr_with(
                "ASTRAL_INSTALL_COUNT",
                &[("count", crate::plugins::install_counts::short(installs))]
            )
        ),
    }
}

#[optimize(size)]
fn market_packages(packages: &Value, kind: &str, new: &BTreeSet<String>) -> Vec<Value> {
    let search = query("marketplace");
    let shown = selected_option("market.filter", "all");
    let platform = platform_name();
    let discord = discord_version();
    let followed = following::followed();
    let mut list: Vec<Value> = array(packages, &format!("{kind}s"))
        .into_iter()
        .filter(|package| crate::plugins::compatible::runs_on(package, platform))
        .filter(|package| crate::plugins::compatible::runs_on_discord(package, &discord))
        .filter(|package| match shown.as_str() {
            "installed" => installed_version(&string(package, "id"), kind).is_some(),
            "available" => installed_version(&string(package, "id"), kind).is_none(),
            "new" => new.contains(&format!("{kind}.{}", string(package, "id"))),
            "following" => following::by_followed(package, &followed),
            _ => true,
        })
        .collect();

    match selected_option("market.sort", "popular").as_str() {
        "newest" => newest_first(&mut list, &following::first_seen(packages, kind), kind),
        "name" => list = by_name(list),
        sort => {
            let by_rating = sort == "rating";
            list = by_name(list);
            list.sort_by_cached_key(|package| {
                let identifier = string(package, "id");
                let rating = by_rating
                    .then(|| crate::plugins::reviews::rating(&identifier))
                    .flatten();

                std::cmp::Reverse((
                    rating.map(crate::plugins::reviews::standing),
                    crate::plugins::install_counts::installs(&identifier),
                ))
            });
        }
    }

    relevant(list, &search)
}

/// Puts the addons that appeared last on top, and those that appeared together in the order of their last update.
#[optimize(size)]
pub fn newest_first(list: &mut [Value], first_seen: &BTreeMap<String, i64>, kind: &str) {
    list.sort_by_key(|package| {
        let added = package["added"].as_i64().or_else(|| {
            first_seen
                .get(&format!("{kind}.{}", string(package, "id")))
                .copied()
        });

        std::cmp::Reverse((
            added.unwrap_or_default(),
            package["updated"].as_i64().unwrap_or_default(),
        ))
    });
}

/// When a listed addon last changed, or appeared if it never did. Empty for sources that give no dates.
#[optimize(size)]
fn package_date(package: &Value) -> String {
    let date = |key: &str| {
        package[key].as_i64().and_then(|seconds| {
            crate::support::locale_format::format_date(
                crate::support::translations::chosen_locale(),
                seconds * 1000,
                crate::support::locale_format::DateLength::Medium,
                false,
                None,
            )
        })
    };

    let (text, shown) = if package["updated"] == package["added"] {
        ("ASTRAL_ADDED_ON", date("added"))
    } else {
        ("ASTRAL_UPDATED_ON", date("updated"))
    };

    shown.map_or_else(String::new, |shown| tr_with(text, &[("date", shown)]))
}

#[optimize(size)]
fn relevant(list: Vec<Value>, search: &str) -> Vec<Value> {
    if search.trim().is_empty() {
        return list;
    }

    let fields: Vec<([String; 4], f32)> = list
        .iter()
        .map(|package| {
            let id = string(package, "id");
            let popularity = search_rank::popularity(
                crate::plugins::install_counts::installs(&id),
                crate::plugins::reviews::rating(&id).map(|rating| (rating.average, rating.count)),
            );
            (
                [
                    listing_texts::name(package),
                    id,
                    listing_texts::searchable(package),
                    author_names(package),
                ],
                popularity,
            )
        })
        .collect();
    let entries: Vec<search_rank::Entry> = fields
        .iter()
        .map(
            |([name, id, description, authors], popularity)| search_rank::Entry {
                name,
                id,
                description,
                authors,
                popularity: *popularity,
            },
        )
        .collect();
    let order = search_rank::rank(search, &entries);
    let mut slots: Vec<Option<Value>> = list.into_iter().map(Some).collect();

    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

#[optimize(size)]
fn market_kind() -> String {
    let current = MARKET_KIND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    if current.is_empty() {
        "plugin".into()
    } else {
        current
    }
}

#[optimize(size)]
fn marketplace_page() -> Page {
    let packages = catalog();
    let current = market_kind();
    let chips: Vec<Chip> = MARKET_KINDS
        .iter()
        .map(|(kind, title)| chip(format!("market.{kind}"), tr(title), current == *kind))
        .collect();
    let new = following::new_listings(&packages);
    let cards: Vec<Card> = market_packages(&packages, &current, &new)
        .iter()
        .map(|package| {
            let is_new = new.contains(&format!("{current}.{}", string(package, "id")));
            package_card(package, &current, is_new)
        })
        .collect();
    let mut result = page(
        tr("ASTRAL_MARKETPLACE"),
        vec![
            section(
                tr("ASTRAL_SOURCE"),
                vec![
                    row(
                        "catalog-url",
                        tr("ASTRAL_CATALOG"),
                        "res://ic_mana_link",
                        ROW_INFO,
                    )
                    .subtitle(host_text("catalogURL")),
                    check_row("refresh", tr("ASTRAL_REFRESH")),
                    following::link_row(),
                    row(
                        "share-setup",
                        tr("ASTRAL_SETUP_SHARE"),
                        "res://ic_mana_share",
                        ROW_ACTION,
                    ),
                ],
            ),
            section(tr("ASTRAL_REPOSITORIES"), repository_rows()),
        ],
    );
    let mut toolbar = search_toolbar(
        "marketplace",
        "ASTRAL_SEARCH_MARKETPLACE",
        vec![tool_button("options", OPTIONS_ICON)],
    );
    toolbar.chips = chips;
    result.toolbar = Some(toolbar);

    if cards.is_empty() {
        let searching = !query("marketplace").trim().is_empty();
        let filtered = selected_option("market.filter", "all") != "all";
        result.empty = Some(empty::marketplace(&current, searching, filtered));
    }

    result.cards = cards;
    result
}

/// Says that a source keeps failing to load, since when, and why. Empty while it works.
#[optimize(size)]
fn source_trouble(repository: &crate::plugins::repositories::Repository) -> String {
    let health = crate::plugins::marketplace::repository_health(repository);

    if !health.stopped_working() {
        return String::new();
    }

    let since = match health.loaded_at {
        0 => tr("ASTRAL_REPOSITORY_NEVER_LOADED").to_owned(),
        seconds => tr_with(
            "ASTRAL_REPOSITORY_LAST_LOADED",
            &[("time", local_time(seconds))],
        ),
    };

    format!("{since} {}", source_failure_text(&health.reason))
}

#[optimize(size)]
fn source_failure_text(reason: &str) -> String {
    if let Some(status) = reason.strip_prefix("HTTP ") {
        return tr_with(
            "ASTRAL_REPOSITORY_FAILED_SERVER",
            &[("status", status.to_owned())],
        );
    }

    if reason == "request failed" {
        return tr("ASTRAL_REPOSITORY_FAILED_UNREACHABLE").to_owned();
    }

    if reason.contains("signature") {
        return tr("ASTRAL_REPOSITORY_FAILED_SIGNATURE").to_owned();
    }

    reason.to_owned()
}

#[optimize(size)]
fn repository_rows() -> Vec<Row> {
    crate::plugins::repositories::trusted()
        .iter()
        .map(|repository| {
            let subtitle = [
                source_trouble(repository),
                crate::plugins::repositories::key_label(&repository.key),
            ]
            .into_iter()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
            row(
                &format!("repository-info.{}", repository.url),
                &repository.name,
                "res://ic_mana_shop",
                ROW_INFO,
            )
            .subtitle(subtitle)
            .button(
                format!("repository.{}", repository.url),
                tr("ASTRAL_REMOVE"),
                true,
            )
        })
        .collect()
}

#[optimize(size)]
fn platform_name() -> &'static str {
    crate::app::state::app().map_or(
        if cfg!(target_os = "android") {
            "android"
        } else {
            "ios"
        },
        |current| current.platform.name(),
    )
}

#[optimize(size)]
fn compatible(package: Value) -> Option<Value> {
    crate::plugins::compatible::version_for(
        package,
        crate::lua::host::older::api_version(),
        platform_name(),
        &discord_version(),
    )
}

#[optimize(size)]
fn discord_version() -> String {
    crate::app::state::app().map_or_else(String::new, |current| current.discord_version.clone())
}

#[optimize(size)]
pub fn reinstall_plugin(identifier: &str) -> bool {
    if !capable("installPackage") {
        return false;
    }

    let Some(package) = catalog_package("plugin", identifier).and_then(compatible) else {
        return false;
    };

    host_with(
        "installPackage",
        &json!([package, "plugin"]),
        std::sync::Arc::new(|| {}),
    );
    true
}

#[optimize(size)]
fn pending_updates() -> Rc<reading::Pending> {
    reading::pending(find_updates)
}

#[optimize(size)]
fn find_updates() -> reading::Pending {
    let packages = catalog();
    let mut pending = Vec::new();

    for (kind, _) in MARKET_KINDS {
        for package in array(&packages, &format!("{kind}s")) {
            let Some(package) = compatible(package) else {
                continue;
            };

            if installed_version(&string(&package, "id"), kind)
                .is_some_and(|installed| offers_update(&package, &installed))
                && !takes_over(&package, kind)
            {
                pending.push((package, kind));
            }
        }
    }

    pending
}

/// Whether an update is the version astral took back after launch crashes, so only the user installs it again.
#[optimize(size)]
fn was_undone(package: &Value, kind: &str) -> bool {
    kind == "plugin"
        && crate::plugins::marketplace::plugins_root()
            .and_then(|root| {
                crate::plugins::rollback::undone_version(&root, &string(package, "id"))
            })
            .is_some_and(|undone| undone == string(package, "version"))
}

#[optimize(size)]
fn auto_updates() -> bool {
    with_settings(true, |settings| {
        settings.get_boolean("astral", "auto-update", true)
    })
}

const HELD_NOTICE: &str = "held-updates-notice";
const UPDATE_NOTIFICATIONS: &str = "update-notifications";
const UPDATES_LINK: &str = "astral://settings/updates";

#[optimize(size)]
fn update_notifications() -> bool {
    with_settings(true, |settings| {
        settings.get_boolean("astral", UPDATE_NOTIFICATIONS, true)
    })
}

#[optimize(size)]
fn post_update_notification(version: &str) {
    if !update_notifications() {
        return;
    }

    announce(&Notice {
        title: tr_with(
            "ASTRAL_UPDATE_AVAILABLE",
            &[("version", version.to_owned())],
        ),
        body: tr("ASTRAL_UPDATE_NOTIFICATION_BODY").to_owned(),
        link: UPDATES_LINK.to_owned(),
        ..Notice::default()
    });
}

#[optimize(size)]
fn latest_astral_version() -> String {
    let catalog = catalog();

    let Some(astral) = catalog.get("astral").filter(|astral| astral.is_object()) else {
        return String::new();
    };

    let released = released_version(&string(astral, "version"), &string(astral, "published"));

    update_track::offered(released, &string(astral, "daily"))
}

#[optimize(size)]
pub fn released_version(listed: &str, published: &str) -> String {
    if published.is_empty() || version_is_newer(published, listed) {
        listed.to_owned()
    } else {
        published.to_owned()
    }
}

#[optimize(size)]
fn astral_update_available(latest: &str) -> bool {
    let installed = version();

    !installed.is_empty() && version_is_newer(latest, &installed) && !earlier_versions::stays()
}

static APP_UPDATES_ANNOUNCED: AtomicBool = AtomicBool::new(true);

pub fn announce_app_updates(announced: bool) {
    APP_UPDATES_ANNOUNCED.store(announced, Ordering::Relaxed);
}

#[optimize(size)]
fn notice_astral_update() {
    let latest = latest_astral_version();

    if !APP_UPDATES_ANNOUNCED.load(Ordering::Relaxed)
        || !astral_update_available(&latest)
        || !has_settings()
    {
        return;
    }

    if with_settings(None, |settings| {
        settings.get_string("astral", "update-notice")
    })
    .as_deref()
        == Some(latest.as_str())
    {
        return;
    }

    store_setting("update-notice", json!(latest));
    post_update_notification(&latest);
    host(
        "notify",
        &json!([
            tr_with(
                "ASTRAL_UPDATE_AVAILABLE",
                &[("version", latest.to_string())]
            ),
            tr("ASTRAL_SEE_SETTINGS_ASTRAL_UPDATES")
        ]),
    );
}

#[optimize(size)]
fn revocation(plugin: &Value) -> Option<String> {
    crate::plugins::revocations::reason(
        &catalog(),
        &string(plugin, "id"),
        &string(plugin, "version"),
    )
}

#[optimize(size)]
fn notify_revoked(plugin: &Value) {
    let reason = revocation(plugin)
        .filter(|reason| !reason.is_empty())
        .unwrap_or_else(|| tr("ASTRAL_PLUGIN_REVOKED_REASON").to_owned());
    host(
        "notify",
        &json!([
            tr_with(
                "ASTRAL_PLUGIN_REVOKED",
                &[("name", listing_texts::name(plugin))]
            ),
            reason
        ]),
    );
}

#[optimize(size)]
fn disable_revoked_plugins() {
    for plugin in plugins() {
        if !flag(&plugin, "enabled") || revocation(&plugin).is_none() {
            continue;
        }

        set_enabled(&string(&plugin, "id"), false);
        notify_revoked(&plugin);
    }
}

#[optimize(size)]
fn install_pending_updates(changed: &Changed) -> Vec<HeldUpdate> {
    if !capable("installPackage") {
        return Vec::new();
    }

    let mut held = Vec::new();

    for (package, kind) in pending_updates().iter() {
        if was_undone(package, kind) {
            continue;
        }

        let added = added_permissions(package, kind);

        if added.is_empty() {
            host_with("installPackage", &json!([package, kind]), changed.clone());
        } else {
            held.push(HeldUpdate {
                package: package.clone(),
                added,
            });
        }
    }

    held
}

/// A plugin update that waits for a yes, since it asks for more than the installed version.
struct HeldUpdate {
    package: Value,
    added: Vec<String>,
}

#[optimize(size)]
fn permission_names(added: &[String]) -> String {
    added
        .iter()
        .map(|permission| permission_description(permission).0)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Asks once for the new permissions of every update that was held back, then installs them all.
#[optimize(size)]
fn ask_for_held_updates(held: Vec<HeldUpdate>, changed: &Changed) {
    if held.is_empty() {
        return;
    }

    let listed: Vec<String> = held
        .iter()
        .map(|update| {
            format!(
                "• {}: {}",
                listing_texts::name(&update.package),
                permission_names(&update.added)
            )
        })
        .collect();
    let count = held.len().to_string();

    let question = Question {
        title: tr_with("ASTRAL_UPDATES_PERMISSIONS_TITLE", &[("count", count)]),
        message: format!(
            "{}\n\n{}",
            tr("ASTRAL_UPDATES_PERMISSIONS_MESSAGE"),
            listed.join("\n")
        ),
        confirm: tr("ASTRAL_UPDATE_PERMISSIONS_ALLOW").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };

    let changed = changed.clone();
    crate::app::questions::ask_to(&question, move || {
        for update in &held {
            host_with(
                "installPackage",
                &json!([update.package, "plugin"]),
                changed.clone(),
            );
        }
    });
}

/// Tells once about the versions automatic updates held back, so they do not stay behind unnoticed.
#[optimize(size)]
fn notice_held_updates(held: &[HeldUpdate]) {
    let versions: Vec<String> = held
        .iter()
        .map(|update| {
            format!(
                "{}@{}",
                string(&update.package, "id"),
                string(&update.package, "version")
            )
        })
        .collect();
    let told = with_settings(Vec::new(), |settings| {
        settings
            .get("astral", HELD_NOTICE)
            .and_then(|told| serde_json::from_value::<Vec<String>>(told).ok())
            .unwrap_or_default()
    });

    if !has_settings() || versions.iter().all(|version| told.contains(version)) {
        return;
    }

    store_setting(HELD_NOTICE, json!(versions));
    host(
        "notify",
        &json!([
            tr_with("ASTRAL_UPDATES_HELD", &[("count", held.len().to_string())]),
            tr("ASTRAL_SEE_SETTINGS_ASTRAL_UPDATES")
        ]),
    );
}

static REPAIRED: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[optimize(size)]
fn damaged(plugin: &Value) -> bool {
    !flag(plugin, "signed")
        && !flag(plugin, "internal")
        && std::path::Path::new(&string(plugin, "directory"))
            .join("signature")
            .is_file()
}

#[optimize(size)]
fn first_repair(identifier: &str) -> bool {
    let mut repaired = REPAIRED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if repaired.iter().any(|done| done == identifier) {
        return false;
    }

    repaired.push(identifier.to_owned());
    true
}

#[optimize(size)]
fn repair_damaged_plugins(changed: &Changed) {
    if !capable("installPackage") || crate::app::dev_server::developer_mode() {
        return;
    }

    for plugin in plugins().iter().filter(|plugin| damaged(plugin)) {
        let identifier = string(plugin, "id");

        let Some(package) = catalog_package("plugin", &identifier).and_then(compatible) else {
            continue;
        };

        if takes_over(&package, "plugin")
            || was_undone(&package, "plugin")
            || !permissions_within(&package, plugin)
            || !first_repair(&identifier)
        {
            continue;
        }

        host_with(
            "installPackage",
            &json!([package, "plugin"]),
            changed.clone(),
        );
    }
}

#[optimize(size)]
fn plugin_renames() -> Vec<(String, Value)> {
    array(&catalog(), "plugins")
        .iter()
        .filter(|package| package.get("repository").is_none())
        .filter_map(|package| {
            let replaced = string(package, "replaces");
            let package = compatible(package.clone())?;
            (!replaced.is_empty() && replaced != string(&package, "id"))
                .then_some((replaced, package))
        })
        .collect()
}

#[optimize(size)]
fn permissions_within(package: &Value, installed: &Value) -> bool {
    let granted = array(installed, "permissions");

    array(package, "permissions")
        .iter()
        .all(|permission| granted.contains(permission))
}

#[optimize(size)]
fn apply_plugin_renames(changed: &Changed) {
    if !capable("installPackage") {
        return;
    }

    for (replaced, package) in plugin_renames() {
        let Some(old) = plugin_with_id(&replaced) else {
            continue;
        };

        let identifier = string(&package, "id");

        if plugin_with_id(&identifier).is_some() {
            uninstall_plugin(&replaced, &old);
            crate::lua::host::forget_plugin_state(&replaced);
            continue;
        }

        if !permissions_within(&package, &old) {
            continue;
        }

        crate::lua::host::copy_plugin_state(&replaced, &identifier);
        host_with(
            "installPackage",
            &json!([package, "plugin"]),
            changed.clone(),
        );
    }
}

#[optimize(size)]
fn added_permissions(package: &Value, kind: &str) -> Vec<String> {
    if kind != "plugin" {
        return Vec::new();
    }

    let Some(installed) = plugin_with_id(&string(package, "id")) else {
        return Vec::new();
    };

    let granted = array(&installed, "permissions");

    array(package, "permissions")
        .iter()
        .filter(|permission| !granted.contains(permission))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

#[optimize(size)]
fn ask_update_consent(
    key: &str,
    package: &Value,
    added: &[String],
    changed: &Changed,
    ended: InstallEnded,
) {
    let listed: Vec<String> = added
        .iter()
        .map(|permission| format!("• {}", permission_description(permission).0))
        .collect();

    let question = Question {
        title: tr_with(
            "ASTRAL_UPDATE_PERMISSIONS_TITLE",
            &[("name", listing_texts::name(package))],
        ),
        message: format!(
            "{}\n\n{}",
            tr("ASTRAL_UPDATE_PERMISSIONS_MESSAGE"),
            listed.join("\n")
        ),
        confirm: tr("ASTRAL_UPDATE_PERMISSIONS_ALLOW").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };

    ask_consent(key, changed, &question, ended);
}

#[optimize(size)]
fn ask_consent(key: &str, changed: &Changed, question: &Question, ended: InstallEnded) {
    let (key, changed) = (key.to_owned(), changed.clone());
    crate::app::questions::ask(question, move |accepted| {
        if accepted {
            install_package_key(&key, &changed, true, ended);
        } else {
            ended(InstallOutcome::Declined);
        }
    });
}

#[optimize(size)]
fn ask_to_take_over(key: &str, package: &Value, changed: &Changed, ended: InstallEnded) {
    let name = listing_texts::name(package);
    let kind = key.split_once('.').map_or("plugin", |(kind, _)| kind);
    let signer = crate::plugins::marketplace::package_signer(package).unwrap_or_default();
    let warning =
        crate::plugins::signers::takeover_warning(&name, &signed_name(package, kind), &signer);

    let question = Question {
        title: tr_with("ASTRAL_REPLACE_TITLE", &[("name", name)]),
        message: warning.unwrap_or_default(),
        details: vec![Detail::new(
            "",
            tr_with(
                "ASTRAL_LINK_SIGNED_BY",
                &[("name", crate::plugins::signers::label(&signer))],
            ),
        )],
        confirm: tr("ASTRAL_REPLACE").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };

    ask_consent(key, changed, &question, ended);
}

#[optimize(size)]
fn ask_to_clear_data(identifier: &str, plugin: &Value) {
    let question = Question {
        title: tr("ASTRAL_CLEAR_PLUGIN_DATA_TITLE").into(),
        message: tr_with(
            "ASTRAL_CLEAR_PLUGIN_DATA_CONFIRM",
            &[("plugin", listing_texts::name(plugin))],
        ),
        confirm: tr("ASTRAL_CLEAR_PLUGIN_DATA_ACTION").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };

    let identifier = identifier.to_owned();
    crate::app::questions::ask_to(&question, move || clear_data(&identifier));
}

fn while_stopped(identifier: &str, work: impl FnOnce()) {
    let was_enabled = plugin_with_id(identifier).is_some_and(|plugin| plugin_enabled(&plugin));

    if was_enabled {
        set_enabled(identifier, false);
    }

    work();

    if was_enabled {
        set_enabled(identifier, true);
    }

    crate::app::refresh_settings();
}

#[optimize(size)]
fn clear_data(identifier: &str) {
    while_stopped(identifier, || {
        host("resetSettings", &json!([identifier]));
        host("removeStorage", &json!([identifier]));
        crate::app::cloud::storage_cleared(identifier);

        if let Some(root) = crate::plugins::marketplace::plugins_root() {
            crate::plugins::data_rollback::forget(&root, identifier);
        }
    });
}

const NEWER_DATA: &str = "newer-data";

#[optimize(size)]
fn has_newer_data(identifier: &str) -> bool {
    crate::plugins::marketplace::plugins_root()
        .is_some_and(|root| crate::plugins::data_rollback::has_newer(&root, identifier))
}

/// Gives an addon back what it saved with a version that was taken back.
#[optimize(size)]
pub fn use_newer_data(identifier: &str) {
    let Some(root) = crate::plugins::marketplace::plugins_root() else {
        return;
    };

    while_stopped(identifier, || {
        crate::plugins::data_rollback::use_newer_here(&root, identifier);
    });
}

#[optimize(size)]
fn catalog_refreshed(changed: &Changed) {
    if host_text("catalogState") == "loading" {
        changed();
        return;
    }

    disable_revoked_plugins();
    apply_plugin_renames(changed);
    repair_damaged_plugins(changed);

    if auto_updates() {
        notice_held_updates(&install_pending_updates(changed));
    }

    notice_astral_update();
    self_update::run_by_itself();
    following::announce_releases(crate::support::bridge::epoch_ms() / 1000);
    changed();
}

#[optimize(size)]
fn last_catalog_refresh() -> i64 {
    with_settings(None, |settings| {
        settings.get("astral", "catalog-refreshed-at")
    })
    .and_then(|value| value.as_i64())
    .unwrap_or(0)
}

#[optimize(size)]
pub(crate) fn catalog_package(kind: &str, identifier: &str) -> Option<Value> {
    array(&catalog(), &format!("{kind}s"))
        .into_iter()
        .find(|package| string(package, "id") == identifier)
}

#[optimize(size)]
fn install_from_key(key: &str, changed: &Changed) {
    install_package_key(key, changed, false, Box::new(|_| {}));
}

#[optimize(size)]
fn install_package_key(key: &str, changed: &Changed, consented: bool, ended: InstallEnded) {
    let found = key.split_once('.').and_then(|(kind, identifier)| {
        let package = catalog_package(kind, identifier).and_then(compatible)?;
        Some((kind, identifier, package))
    });

    let Some((kind, identifier, package)) = found else {
        ended(InstallOutcome::Failed(String::new()));
        return;
    };

    let installed = installed_version(identifier, kind);
    let fresh = installed.is_none();
    let replaces = !fresh && takes_over(&package, kind);

    if replaces || installed.is_none_or(|installed| offers_update(&package, &installed)) {
        let added = added_permissions(&package, kind);

        if replaces && !consented {
            ask_to_take_over(key, &package, changed, ended);
            return;
        }

        if !fresh && !consented && !added.is_empty() {
            ask_update_consent(key, &package, &added, changed, ended);
            return;
        }

        let mut package = package;
        package["fresh"] = json!(fresh);
        package["takes_over"] = json!(replaces);
        start_install(&package, kind, changed.clone(), ended);
    } else {
        ended(InstallOutcome::Installed);
    }
}

/// How an install the user or a sync asked for ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    Installed,
    Failed(String),
    Declined,
}

pub type InstallEnded = Box<dyn FnOnce(InstallOutcome) + Send>;

#[optimize(size)]
fn start_install(package: &Value, kind: &str, changed: Changed, ended: InstallEnded) {
    if !capable("installPackage") {
        ended(InstallOutcome::Failed(String::new()));
        return;
    }

    host_with("installPackage", &json!([package, kind]), changed);
    let (kind, identifier) = (kind.to_owned(), string(package, "id"));
    let wanted = identifier.clone();
    crate::plugins::marketplace::when_installed(
        &wanted,
        Box::new(move |failure| {
            ended(match failure {
                None if linked_installed(&kind, &identifier) => InstallOutcome::Installed,
                failure => InstallOutcome::Failed(failure.unwrap_or_default()),
            });
        }),
    );
}

pub struct LinkedPackage {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub byline: String,
    pub signer: String,
    pub warning: Option<String>,
}

#[optimize(size)]
pub fn link_package(kind: &str, identifier: &str) -> Option<LinkedPackage> {
    let package = catalog_package(kind, identifier)?;
    let authors: Vec<String> = array(&package, "authors")
        .iter()
        .map(|author| string(author, "name"))
        .filter(|name| !name.is_empty())
        .collect();
    let version = string(&package, "version");
    let byline = [
        authors.join(", "),
        if version.is_empty() {
            String::new()
        } else {
            format!("v{version}")
        },
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    Some(LinkedPackage {
        name: listing_texts::name(&package),
        description: listing_texts::description(&package),
        icon: if kind == "plugin" {
            mana_asset(&string(&package, "icon"))
        } else {
            link_kind_icon(kind).to_owned()
        },
        byline,
        signer: match string(&package, "repository_name") {
            name if name.is_empty() => "astral".to_owned(),
            name => name,
        },
        warning: name_warning(&package, kind),
    })
}

#[optimize(size)]
fn link_kind_icon(kind: &str) -> &'static str {
    match kind {
        "theme" => "res://ic_mana_paint_palette",
        "icon-pack" => "res://ic_mana_image",
        "emoji-pack" => "res://ic_mana_reaction",
        "font-pack" => "res://ic_mana_letters",
        "sound-pack" => "res://ic_mana_soundboard",
        "shader" => "res://ic_mana_sparkles",
        "bundle" => bundles::ICON,
        _ => "res://astral_plug",
    }
}

#[optimize(size)]
pub fn install_linked(kind: &str, identifier: &str, ended: InstallEnded) {
    let changed: Changed = Arc::new(crate::settings::navigator::refresh);
    install_package_key(&format!("{kind}.{identifier}"), &changed, false, ended);
}

#[optimize(size)]
pub fn install_package(package: &Value, kind: &str, ended: InstallEnded) {
    start_install(
        package,
        kind,
        Arc::new(crate::settings::navigator::refresh),
        ended,
    );
}

#[optimize(size)]
pub fn linked_installed(kind: &str, identifier: &str) -> bool {
    installed_version(identifier, kind).is_some()
}

#[optimize(size)]
pub(crate) fn uninstall_plugin(identifier: &str, plugin: &Value) {
    crate::plugins::crash_holds::release(identifier);
    crate::app::cloud::addon_uninstalled("plugins", identifier);
    let directory = std::path::PathBuf::from(string(plugin, "directory"));
    let _ = std::fs::remove_dir_all(&directory);

    if let Some(root) = directory.parent() {
        crate::plugins::rollback::forget(root, identifier);
    }

    crate::plugins::signers::uninstalled(identifier);
    crate::support::image_cache::forget_owner(identifier);
    host("removeStorage", &json!([identifier]));
    host("remove", &json!([identifier]));
    host("rescan", &json!([]));
    crate::lua::host::emit_event("addons.change");
}

#[optimize(size)]
pub(crate) fn set_enabled(identifier: &str, enabled: bool) {
    host("setEnabled", &json!([identifier, enabled]));
}

#[optimize(size)]
fn toggle_enabled(identifier: &str, plugin: &Value) {
    if flag(plugin, "internal") && !flag(plugin, "failed") {
        return;
    }

    if !flag(plugin, "enabled") && revocation(plugin).is_some() {
        notify_revoked(plugin);
        return;
    }

    changes::enabling(identifier, || {
        set_enabled(
            identifier,
            flag(plugin, "failed") || !flag(plugin, "enabled"),
        );
    });
}

#[optimize(size)]
fn plugin_action(identifier: &str, key: &str, changed: &Changed) -> Option<String> {
    let Some(plugin) = plugin_with_id(identifier) else {
        return Some("..".into());
    };

    if key == "reviews" {
        return Some(format!("{}{identifier}", super::reviews_page::ROUTE));
    }

    if key == super::listing_page::COPY_LINK {
        crate::app::links::copy_site_link(identifier);
        return None;
    }

    if key == "switch.enabled" || key == "retry" {
        toggle_enabled(identifier, &plugin);
    } else if key == plugin_states::RESUME {
        crate::app::recovery::resume();
    } else if let Some(room) = key.strip_prefix(LEAVE_ROOM) {
        room.parse().map(rooms::leave_for_good).ok();
    } else if let Some(setting_key) = key.strip_prefix("switch.setting.") {
        if let Some(entry) = listed_setting(&plugin, "switches", setting_key) {
            host(
                "setSwitch",
                &json!([identifier, setting_key, !flag(&entry, "on")]),
            );
        }
    } else if let Some(button) = key.strip_prefix("button.") {
        host("pressSettingsButton", &json!([identifier, button]));
        changed();
    } else if let Some(rest) = key.strip_prefix("number.") {
        if let Some((setting_key, position)) = rest.rsplit_once('=') {
            let position = leading_integer(position);

            if let Some(entry) = listed_setting(&plugin, "switches", setting_key)
                .filter(|entry| flag(entry, "number"))
            {
                host(
                    "setNumber",
                    &json!([
                        identifier,
                        setting_key,
                        number(&entry, "min") + position as f64 * number(&entry, "step")
                    ]),
                );
            }
        }
    } else if let Some(setting_key) = key.strip_prefix("text.") {
        if capable("editText")
            && let Some(entry) = text_setting_for(&plugin, setting_key)
        {
            let maximum = number(&entry, "maxLength").max(0.0) as usize;
            let (identifier, setting_key, changed) = (
                identifier.to_owned(),
                setting_key.to_owned(),
                changed.clone(),
            );
            host_reply(
                "editText",
                &json!([string(&entry, "title"), string(&entry, "value"), maximum]),
                Arc::new(move |edited: Option<String>| {
                    if let Some(edited) = edited {
                        set_text(&identifier, &setting_key, &edited);
                    }

                    changed();
                }),
            );
        }
    } else if let Some(setting_key) = key.strip_prefix("entities.") {
        return Some(super::entity_picker_page::open(identifier, setting_key));
    } else if let Some(setting_key) = key.strip_prefix("color.") {
        return Some(format!("{PLUGIN_COLOR_ROUTE}{identifier}:{setting_key}"));
    } else if let Some(setting_key) = key.strip_prefix("pick.") {
        set_choice_query("");
        return Some(format!("{PLUGIN_CHOICE_ROUTE}{identifier}:{setting_key}"));
    } else if let Some(rest) = key.strip_prefix("choice.") {
        if let Some((setting_key, value)) = rest.split_once('.') {
            host("setChoice", &json!([identifier, setting_key, value]));
        }
    } else if key == "edit-source" {
        edit_source(identifier, &plugin, changed);
    } else if key == "open-settings" {
        return Some(settings_route_of(identifier));
    } else if super::sound_volume_row::slid(identifier, key) {
        changed();
    } else if key == super::plugin_scope_page::ROW {
        return Some(format!("{}{identifier}", super::plugin_scope_page::ROUTE));
    } else if let Some(destination) = super::exceptions_page::link(identifier, key) {
        return Some(destination);
    } else if key == "reset" {
        host("resetSettings", &json!([identifier]));
    } else if key == NEWER_DATA {
        use_newer_data(identifier);
    } else if key == "clear-data" && !flag(&plugin, "internal") {
        ask_to_clear_data(identifier, &plugin);
    } else if key == "uninstall" && !flag(&plugin, "internal") {
        uninstall_plugin(identifier, &plugin);
        changed();
        return Some("..".into());
    }

    None
}

#[optimize(size)]
fn leading_integer(text: &str) -> i64 {
    let trimmed = text.trim_start();
    let sign = if trimmed.starts_with('-') { -1 } else { 1 };
    let digits: String = trimmed
        .trim_start_matches(['-', '+'])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<i64>().map_or(0, |value| value * sign)
}

#[optimize(size)]
pub fn refresh_catalog_in_background(now: i64, finished: Changed) -> bool {
    refresh_catalog_if_due(
        now,
        false,
        Arc::new(move || {
            if host_text("catalogState") != "loading" {
                finished();
            }
        }),
    )
}

#[optimize(size)]
fn check_for_updates(changed: Changed) {
    if host_text("catalogState") == "loading" {
        host(
            "notify",
            &json!([
                tr("ASTRAL_CHECK_FOR_UPDATES"),
                tr("ASTRAL_LOADING_THE_CATALOG")
            ]),
        );
        return;
    }

    let completion_shown = std::sync::atomic::AtomicBool::new(false);
    refresh_catalog_if_due(
        crate::support::bridge::epoch_ms() / 1000,
        true,
        Arc::new(move || {
            if host_text("catalogState") != "loading"
                && !completion_shown.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                let message = if !host_text("catalogError").is_empty() {
                    tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG")
                } else if pending_updates().is_empty()
                    && !astral_update_available(&latest_astral_version())
                {
                    tr("ASTRAL_EVERYTHING_IS_UP_TO_DATE")
                } else {
                    tr("ASTRAL_UPDATE_CHECK_COMPLETE")
                };

                host("notify", &json!([tr("ASTRAL_CHECK_FOR_UPDATES"), message]));
            }

            changed();
        }),
    );
}

/// astral's rows in Discord's settings, lowercase like the astral name they sit under.
#[optimize(size)]
pub fn category() -> Value {
    let label = |key: &'static str| tr(key).to_lowercase();

    json!({"title": "astral", "rows": [
        {"key": "general", "title": "astral", "icon": "res://astral_logo-simple"},
        {"key": "plugins", "title": label("ASTRAL_PLUGINS"), "icon": "res://ic_mana_puzzle_piece"},
        {"key": "design", "title": label("ASTRAL_DESIGN"), "icon": "res://ic_mana_paint_palette"},
        {"key": "marketplace", "title": label("ASTRAL_MARKETPLACE"), "icon": "res://ic_mana_shop"},
        {"key": "updates", "title": label("ASTRAL_UPDATES"), "icon": "res://ic_mana_download"},
    ]})
}

#[optimize(size)]
fn offers_update(package: &Value, installed: &str) -> bool {
    crate::plugins::compatible::replaces_installed(package, installed, version_is_newer)
}

pub fn version_is_newer(candidate: &str, installed: &str) -> bool {
    if candidate.is_empty() {
        return false;
    }

    if installed.is_empty() {
        return true;
    }

    match (semantic_version(candidate), semantic_version(installed)) {
        (Some(candidate), Some(installed)) => candidate.cmp_precedence(&installed).is_gt(),
        _ => naturally_newer(candidate, installed),
    }
}

#[optimize(size)]
fn semantic_version(text: &str) -> Option<semver::Version> {
    semver::Version::parse(text.trim().trim_start_matches('v')).ok()
}

#[optimize(size)]
fn naturally_newer(candidate: &str, installed: &str) -> bool {
    let (left, right) = (candidate.as_bytes(), installed.as_bytes());
    let (mut left_index, mut right_index) = (0, 0);

    while left_index < left.len() || right_index < right.len() {
        if left_index < left.len()
            && right_index < right.len()
            && left[left_index].is_ascii_digit()
            && right[right_index].is_ascii_digit()
        {
            let left_end = left_index
                + left[left_index..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_digit())
                    .count();
            let right_end = right_index
                + right[right_index..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_digit())
                    .count();
            let left_value = digits_value(&left[left_index..left_end]);
            let right_value = digits_value(&right[right_index..right_end]);

            if left_value != right_value {
                return left_value > right_value;
            }

            (left_index, right_index) = (left_end, right_end);
            continue;
        }

        if left_index >= left.len() {
            return false;
        }

        if right_index >= right.len() {
            return true;
        }

        if left[left_index] != right[right_index] {
            return left[left_index] > right[right_index];
        }

        left_index += 1;
        right_index += 1;
    }

    false
}

#[optimize(size)]
fn digits_value(digits: &[u8]) -> u64 {
    std::str::from_utf8(digits)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(u64::MAX)
}

#[optimize(size)]
pub fn model(route: &str) -> Page {
    reading::once(|| page_for(route))
}

#[optimize(size)]
fn page_for(route: &str) -> Page {
    let context = context();

    if route == GENERAL {
        return everywhere::searchable(|| declared_page(GENERAL, context));
    }

    if route == "plugins" || route.is_empty() {
        return plugins_page();
    }

    if let Some(target) = route.strip_prefix(PLUGIN_COLOR_ROUTE) {
        return plugin_color_page(target);
    }

    if let Some(target) = route.strip_prefix(PLUGIN_CHOICE_ROUTE) {
        return plugin_choice_page(target);
    }

    if let Some(target) = route.strip_prefix(super::entity_picker_page::ROUTE) {
        return super::entity_picker_page::model(target).unwrap_or_else(|| plugin_page(target));
    }

    if let Some(identifier) = route.strip_prefix(super::plugin_scope_page::ROUTE) {
        return super::plugin_scope_page::model(identifier).unwrap_or_else(missing_plugin_page);
    }

    if let Some(identifier) = route.strip_prefix(super::exceptions_page::ROUTE) {
        return super::exceptions_page::model(identifier).unwrap_or_else(missing_plugin_page);
    }

    if let Some(target) = route.strip_prefix(super::exceptions_page::EDIT_ROUTE) {
        return super::exceptions_page::edit_model(target).unwrap_or_else(missing_plugin_page);
    }

    if let Some(identifier) = route.strip_prefix(PLUGIN_SETTINGS_ROUTE) {
        return plugin_settings_page(identifier);
    }

    if let Some(identifier) = route.strip_prefix(PLUGIN_ROUTE) {
        return plugin_page(identifier);
    }

    if let Some(identifier) = route.strip_prefix(bundles::ROUTE) {
        return bundles::model(identifier);
    }

    if let Some(identifier) = route.strip_prefix(super::reviews_page::ROUTE) {
        return super::reviews_page::model(identifier);
    }

    if let Some(target) = route.strip_prefix(super::review_page::ROUTE) {
        return super::review_page::model(target);
    }

    if let Some(id) = route.strip_prefix(super::local_addons_page::ONE_ROUTE) {
        return super::local_addons_page::one(id);
    }

    if let Some(part) = route.strip_prefix(super::tweaks_page::PART_ROUTE) {
        return super::tweaks_page::part(part);
    }

    if let Some(target) = route.strip_prefix(super::listing_page::ROUTE) {
        return super::listing_page::model(target);
    }

    fixed_page(route).map_or_else(|| page("astral", Vec::new()), |build| build())
}

fn fixed_page(route: &str) -> Option<fn() -> Page> {
    Some(match route {
        everywhere::ROUTE => everywhere::model,
        "design" => design_page,
        "marketplace" => marketplace_page,
        "updates" => updates_page,
        super::sync_page::ROUTE => super::sync_page::model,
        super::sync_copies_page::ROUTE => super::sync_copies_page::model,
        super::sync_devices_page::ROUTE => super::sync_devices_page::model,
        super::stored_data_page::ROUTE => super::stored_data_page::model,
        super::reported_reviews_page::ROUTE => super::reported_reviews_page::model,
        super::theme_editor_page::ROUTE => super::theme_editor_page::model,
        super::theme_editor_page::YOURS_ROUTE => super::theme_editor_page::yours,
        super::local_addons_page::ROUTE => super::local_addons_page::model,
        super::tweaks_page::ROUTE => super::tweaks_page::model,
        super::tweaks_page::PARTS_ROUTE => super::tweaks_page::parts,
        super::tweaks_page::EDIT_ROUTE => super::tweaks_page::edit,
        "crashes" => crashes_page,
        permissions::ROUTE => permissions::model,
        following::ROUTE => following::model,
        NOTIFICATION_LOG_ROUTE => notification_log_page,
        messages::ROUTE => messages::model,
        changes::ROUTE => changes::changes_page,
        earlier_versions::ROUTE => earlier_versions::model,
        startup_timings::ROUTE => startup_timings::startup_timings_page,
        smoothness::ROUTE => smoothness::model,
        space::ROUTE => space::model,
        _ => return None,
    })
}

fn updates_page() -> Page {
    declared_page("updates", context())
}

/// Whether this version of astral has a page at `route`, which a link may have misspelled or taken from a newer one.
pub fn known_route(route: &str) -> bool {
    matches!(route, "" | GENERAL | "plugins")
        || fixed_page(route).is_some()
        || TARGETED_ROUTES
            .iter()
            .any(|prefix| route.len() > prefix.len() && route.starts_with(prefix))
}

#[optimize(size)]
fn simple(method: &str, arguments: &Value) -> Option<String> {
    host(method, arguments);
    None
}

pub fn action(route: &str, key: &str, changed: Changed) -> Option<String> {
    changes::pressing(route, key, || act(route, key, changed))
}

#[optimize(size)]
fn act(route: &str, key: &str, changed: Changed) -> Option<String> {
    if let Some(search_key) = key.strip_prefix("search-clear.") {
        search(search_key, "");
        return None;
    }

    if let Some(target) = route.strip_prefix(PLUGIN_COLOR_ROUTE) {
        return plugin_color_action(target, key, &changed);
    }

    if let Some(target) = route.strip_prefix(PLUGIN_CHOICE_ROUTE) {
        return plugin_choice_action(target, key, &changed);
    }

    if let Some(target) = route.strip_prefix(super::entity_picker_page::ROUTE) {
        return super::entity_picker_page::action(target, key, &changed);
    }

    if let Some(identifier) = route.strip_prefix(super::plugin_scope_page::ROUTE) {
        let destination = super::plugin_scope_page::action(identifier, key);
        changed();
        return destination;
    }

    if let Some(identifier) = route.strip_prefix(super::exceptions_page::ROUTE) {
        return super::exceptions_page::action(identifier, key);
    }

    if let Some(target) = route.strip_prefix(super::exceptions_page::EDIT_ROUTE) {
        return super::exceptions_page::edit_action(target, key)
            .unwrap_or_else(|identifier| plugin_action(identifier, key, &changed));
    }

    if let Some(identifier) = route.strip_prefix(PLUGIN_SETTINGS_ROUTE) {
        return plugin_action(identifier, key, &changed);
    }

    if let Some(identifier) = route.strip_prefix(PLUGIN_ROUTE) {
        return plugin_action(identifier, key, &changed);
    }

    if let Some(identifier) = route.strip_prefix(bundles::ROUTE) {
        return bundles::action(identifier, key);
    }

    if let Some(identifier) = route.strip_prefix(super::reviews_page::ROUTE) {
        return super::reviews_page::action(identifier, key, &changed);
    }

    if let Some(target) = route.strip_prefix(super::review_page::ROUTE) {
        return super::review_page::action(target, key, &changed);
    }

    if let Some(target) = route.strip_prefix(super::listing_page::ROUTE) {
        return super::listing_page::action(target, key, changed);
    }

    if let Some(target) = key.strip_prefix(super::listing_page::OPEN) {
        return Some(format!("{}{target}", super::listing_page::ROUTE));
    }

    if route == super::reported_reviews_page::ROUTE {
        return super::reported_reviews_page::action(key);
    }

    if route == "design" {
        return design_action(key, changed);
    }

    if route == super::sync_page::ROUTE {
        return super::sync_page::action(key);
    }

    if route == super::sync_copies_page::ROUTE {
        return super::sync_copies_page::action(key);
    }

    if route == super::sync_devices_page::ROUTE {
        return super::sync_devices_page::action(key);
    }

    if route == super::stored_data_page::ROUTE {
        return super::stored_data_page::action(key);
    }

    if [
        super::theme_editor_page::ROUTE,
        super::theme_editor_page::YOURS_ROUTE,
    ]
    .contains(&route)
    {
        return super::theme_editor_page::action(key, &changed);
    }

    if route.starts_with(super::local_addons_page::ROUTE) {
        return super::local_addons_page::action(route, key, &changed);
    }

    if route.starts_with(super::tweaks_page::ROUTE) {
        return super::tweaks_page::action(key, &changed);
    }

    if let Some(name) = key.strip_prefix(commands::RUN) {
        commands::run(name);
        return None;
    }

    if let Some(destination) = everywhere::destination(key) {
        return Some(destination);
    }

    if let Some(destination) = built_in_action(key, &changed) {
        return destination;
    }

    if let Some(destination) = permissions::action(key) {
        return destination;
    }

    if key == "browse" {
        return Some("marketplace".into());
    }

    if key == super::local_addons_page::ROUTE {
        return Some(super::local_addons_page::ROUTE.into());
    }

    if key == NOTIFICATION_LOG_ROUTE {
        return Some(NOTIFICATION_LOG_ROUTE.into());
    }

    if key == following::ROUTE {
        return Some(following::ROUTE.into());
    }

    if key == following::NOTICE_SWITCH {
        following::toggle_notices();
        return None;
    }

    if let Some(author) = key.strip_prefix(following::FOLLOW) {
        following::toggle(author);
        return None;
    }

    if route == messages::ROUTE {
        messages::action(key);
        return None;
    }

    if key == messages::ROUTE {
        return Some(messages::ROUTE.into());
    }

    if route == changes::ROUTE {
        changes::action(key);
        return None;
    }

    if key == changes::ROUTE {
        return Some(changes::ROUTE.into());
    }

    if route == earlier_versions::ROUTE {
        earlier_versions::action(key);
        return None;
    }

    if key == earlier_versions::ROUTE {
        earlier_versions::refresh(changed);
        return Some(earlier_versions::ROUTE.into());
    }

    if route == space::ROUTE {
        return space::action(key);
    }

    if key == space::ROUTE {
        return Some(space::ROUTE.into());
    }

    if key == startup_timings::ROUTE {
        return Some(startup_timings::ROUTE.into());
    }

    if key == smoothness::ROUTE {
        return Some(smoothness::ROUTE.into());
    }

    if key == console::ROUTE {
        console::open();
        return None;
    }

    if key == "crashes" {
        host("refreshCrashIssues", &json!([]));
        return Some("crashes".into());
    }

    if key == "switch.crash-reports" {
        toggle("crash-reports");
        return simple("sendPendingCrashes", &json!([]));
    }

    if key == "notification-log-clear" {
        crate::app::notification_log::clear();
        return None;
    }

    if key == "crash-clear" {
        return simple("clearCrashReports", &json!([]));
    }

    if let Some(index) = key.strip_prefix(crash_fixes::UPDATE) {
        crash_fixes::update(leading_integer(index).max(0) as usize, &changed);
        return None;
    }

    if let Some(index) = key.strip_prefix("crash-disable.") {
        disable_blamed_plugin(leading_integer(index).max(0) as usize);
        return None;
    }

    if let Some(identifier) = key.strip_prefix("switch.plugin.") {
        if let Some(plugin) = plugin_with_id(identifier) {
            toggle_enabled(identifier, &plugin);
        }

        return None;
    }

    if let Some(identifier) = key.strip_prefix("settings.plugin.") {
        return Some(settings_route_of(identifier));
    }

    if let Some(identifier) = key.strip_prefix("more.plugin.") {
        return Some(format!("{PLUGIN_ROUTE}{identifier}"));
    }

    if let Some(index) = key.strip_prefix(DEV_BRIDGE_PREFIX) {
        pair_with_bridge(index);
        return None;
    }

    match key {
        "options" => {
            options::open(route == "marketplace");
            return None;
        }
        addon_install::BUTTON => {
            addon_install::open();
            return None;
        }
        "import-unbound-theme" => {
            host_with("importUnboundTheme", &json!([]), changed);
            return None;
        }
        "export-backup" => return simple("exportBackup", &json!([])),
        LINK_OPENING_ROW => {
            IN_LINK_SETTINGS.store(true, Ordering::Release);
            crate::app::host::request(crate::app::host::Request::OpenLinkSettings);
            return None;
        }
        "whats-new" => return simple("openChangelog", &json!([])),
        "sync" => return Some(super::sync_page::ROUTE.into()),
        "updates" => return Some("updates".into()),
        "import-backup" => {
            host_with("importBackup", &json!([]), changed);
            return None;
        }
        "switch.developer-mode" => {
            toggle("developer-mode");

            for plugin in plugins()
                .iter()
                .filter(|plugin| flag(plugin, "enabled") && !flag(plugin, "signed"))
            {
                set_enabled(&string(plugin, "id"), true);
            }

            return None;
        }
        "switch.ask-permissions" => {
            if has_settings() {
                store_setting("ask-permissions", json!(!permissions::asks_first()));
            }

            return None;
        }
        "switch.auto-update" => {
            if has_settings() {
                store_setting("auto-update", json!(!auto_updates()));
            }

            return None;
        }
        "switch.update-notifications" => {
            if has_settings() {
                store_setting(UPDATE_NOTIFICATIONS, json!(!update_notifications()));
            }

            return None;
        }
        "switch.daily-updates" => {
            if has_settings() {
                update_track::toggle();
            }

            return None;
        }
        "switch.self-update" => {
            self_update::toggle();
            return None;
        }
        "switch.staff-devtools" => {
            toggle("staff-devtools");
            return simple("restartGatewaySession", &json!([]));
        }
        "switch.forward-notifications" => {
            toggle(forwarded_notifications::SETTING);
            return None;
        }
        "switch.fps-overlay" => {
            toggle("fps-overlay");
            return simple("fpsOverlay", &json!([setting("fps-overlay")]));
        }
        "switch.safe-mode" => {
            toggle("safe-mode");
            return None;
        }
        "soft-restart" => return simple("softRestart", &json!([])),
        "reload" => {
            for plugin in plugins().iter().filter(|plugin| flag(plugin, "enabled")) {
                set_enabled(&string(plugin, "id"), true);
            }

            return None;
        }
        "refresh" => {
            if route == "updates" {
                check_for_updates(changed);
            } else {
                let _ = refresh_catalog_if_due(
                    crate::support::bridge::epoch_ms() / 1000,
                    true,
                    changed,
                );
            }

            return None;
        }
        "update-all" => {
            ask_for_held_updates(install_pending_updates(&changed), &changed);
            return None;
        }
        "astral-update" => {
            sideload::update_astral();
            return None;
        }
        "share-setup" => {
            setup_share::share();
            return None;
        }
        _ => {}
    }

    if let Some(index) = key.strip_prefix("report.") {
        return simple("openReport", &json!([leading_integer(index).max(0)]));
    }

    if route == "marketplace"
        && let Some(url) = key.strip_prefix("repository.")
    {
        repository_removal::ask(url);
        return None;
    }

    if route == "marketplace"
        && let Some(kind) = key.strip_prefix("market.")
    {
        *MARKET_KIND
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = kind.to_owned();
        return None;
    }

    if route == "marketplace" || route == "updates" {
        if let Some(stopped) = key.strip_prefix(STOP) {
            stop_install(stopped);
            return None;
        }

        install_from_key(
            key.strip_prefix(updates::UPDATE_BUTTON).unwrap_or(key),
            &changed,
        );
    }

    None
}

#[optimize(size)]
pub fn configure(host: Option<HostCall>, settings: *const AstralSettingsHandle, version: String) {
    let mut platform = PLATFORM
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    *platform = Platform {
        host,
        settings: settings as usize,
        version,
    };
}

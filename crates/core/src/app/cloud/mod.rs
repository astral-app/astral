pub mod account;
pub mod api;
pub mod device;
pub mod local;
pub mod merge;
pub mod sent_installs;
pub mod sessions;
pub mod storage_merge;
pub mod stored_data;
pub mod theme_merge;

use crate::support::question::Question;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use api::ApiError;
use astral_sync_format::{Put, State};
use device::KindSummary;

use merge::{
    Action, Document, RemovedAddons, Strategy, drop_unknown_kinds, hold_settings, keep_unexplained,
    leave_out_unfit_settings, mass_removal, plan, reconcile_base,
};

use storage_merge::{
    LocalStores, MergedStores, Stores, agreed_stores, hold_stores, merge_stores, pull_base,
};

use theme_merge::{agreed_themes, plan_themes};

use crate::support::translations::{tr, tr_with};

pub const BUCKET: &str = "astral::sync";
const STORAGE_OFF: &str = "storageOff";
const STORAGE_REMOVED: &str = "storageRemoved";
const STORAGE_SKIPPED: &str = "storageSkipped";
const SETTINGS_SKIPPED: &str = "settingsSkipped";
const DELETED_ELSEWHERE: &str = "deletedElsewhere";
const ADDONS_REMOVED: &str = "addonsRemoved";
const HOURS_OFF: &str = "hoursOff";
const CATALOG_TIMEOUT: Duration = Duration::from_secs(120);
const SYNC_DELAY: Duration = Duration::from_secs(5);
const FOREGROUND_INTERVAL_MS: u64 = 60_000;

static RUNNING: Mutex<()> = Mutex::new(());
static RERUN: AtomicBool = AtomicBool::new(false);
static APPLYING: AtomicBool = AtomicBool::new(false);
static SYNCING: AtomicBool = AtomicBool::new(false);
static SCHEDULED: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    TwoWay,
    Download,
    Upload,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::TwoWay, Mode::Download, Mode::Upload];

    pub fn name(self) -> &'static str {
        match self {
            Mode::TwoWay => "two-way",
            Mode::Download => "download",
            Mode::Upload => "upload",
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| mode.name() == name)
    }

    fn strategy(self) -> Strategy {
        match self {
            Mode::TwoWay => Strategy::Merge,
            Mode::Download => Strategy::Pull,
            Mode::Upload => Strategy::Push,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    Automatic,
    Chosen(Strategy),
}

impl Request {
    fn strategy(self) -> Strategy {
        match self {
            Request::Automatic => mode().strategy(),
            Request::Chosen(strategy) => strategy,
        }
    }
}

pub fn is_enabled() -> bool {
    account::current().is_some() && local::flag(BUCKET, "enabled") && !needs_first_sync_choice()
}

pub fn wants_sync() -> bool {
    local::flag(BUCKET, "enabled")
}

pub fn mode() -> Mode {
    Mode::parse(&local::text(BUCKET, "mode")).unwrap_or(Mode::TwoWay)
}

pub fn needs_first_sync_choice() -> bool {
    local::flag(BUCKET, "pendingChoice")
}

pub fn is_syncing() -> bool {
    SYNCING.load(Ordering::Acquire)
}

pub fn last_error() -> String {
    local::text(BUCKET, "lastError")
}

pub fn last_synced_ms() -> u64 {
    local::number(BUCKET, "lastSyncedAt")
}

pub fn cloud_updated_at() -> String {
    local::text(BUCKET, "cloudUpdatedAt")
}

pub fn summary() -> BTreeMap<String, KindSummary> {
    serde_json::from_str(&local::text(BUCKET, "summary")).unwrap_or_default()
}

fn put_list<T: serde::Serialize>(key: &str, items: &[T]) {
    local::put(BUCKET, key, (!items.is_empty()).then(|| json!(items)));
}

fn listed<T: serde::de::DeserializeOwned>(key: &str) -> Vec<T> {
    local::get(BUCKET, key)
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

pub fn storage_turned_off() -> Vec<String> {
    listed(STORAGE_OFF)
}

pub fn storage_skipped() -> Vec<String> {
    listed(STORAGE_SKIPPED)
}

/// The addons whose settings were too large for the last sync.
pub fn settings_skipped() -> Vec<String> {
    listed(SETTINGS_SKIPPED)
}

/// Whether syncing stopped here because another device deleted the cloud data.
pub fn was_deleted_elsewhere() -> bool {
    local::flag(BUCKET, DELETED_ELSEWHERE)
}

/// Stops one plugin from syncing what it saves until the user turns it back on.
pub fn keep_storage_here(plugin: &str) {
    let mut off = storage_turned_off();

    if !off.iter().any(|entry| entry == plugin) {
        off.push(plugin.to_owned());
        put_list(STORAGE_OFF, &off);
    }
}

pub fn toggle_storage(plugin: &str) {
    let mut off = storage_turned_off();

    if off.iter().any(|entry| entry == plugin) {
        off.retain(|entry| entry != plugin);
    } else {
        off.push(plugin.to_owned());
    }

    put_list(STORAGE_OFF, &off);
    crate::support::executor::spawn(local_changed);
}

fn removed_storage() -> BTreeSet<(String, String)> {
    listed(STORAGE_REMOVED).into_iter().collect()
}

fn put_removed(removed: BTreeSet<(String, String)>) {
    put_list(STORAGE_REMOVED, &removed.into_iter().collect::<Vec<_>>());
}

fn forget_removed(handled: &BTreeSet<(String, String)>) {
    if !handled.is_empty() {
        put_removed(removed_storage().difference(handled).cloned().collect());
    }
}

fn removed_addons() -> RemovedAddons {
    listed(ADDONS_REMOVED).into_iter().collect()
}

fn removed_themes(removed: &RemovedAddons) -> BTreeSet<String> {
    removed
        .iter()
        .filter(|(kind, _)| kind == "themes")
        .map(|(_, id)| id.clone())
        .collect()
}

fn put_removed_addons(removed: RemovedAddons) {
    put_list(ADDONS_REMOVED, &removed.into_iter().collect::<Vec<_>>());
}

fn forget_removed_addons(handled: &RemovedAddons, agreed: &Document) {
    let mut removed = removed_addons();

    if removed.is_empty() {
        return;
    }

    removed.retain(|(kind, id)| {
        !handled.contains(&(kind.clone(), id.clone()))
            && agreed
                .kind(kind)
                .installs
                .iter()
                .any(|install| &install.id == id)
    });
    put_removed_addons(removed);
}

/// Lets the next sync delete an addon from the cloud, which it never does for one that just vanished.
pub fn addon_uninstalled(kind: &str, id: &str) {
    if local::get(BUCKET, "base").is_some() {
        let mut removed = removed_addons();
        removed.insert((kind.to_owned(), id.to_owned()));
        put_removed_addons(removed);
    }
}

/// Lets the next sync delete a key from the cloud instead of bringing it back.
fn remember_removed(plugin: &str, key: &str) {
    if is_enabled() {
        let mut removed = removed_storage();
        removed.insert((plugin.to_owned(), key.to_owned()));
        put_removed(removed);
    }
}

pub fn storage_changed(plugin: &str, key: &str, removed: bool) {
    let (plugin, key) = (plugin.to_owned(), key.to_owned());
    crate::support::executor::spawn(move || {
        if removed {
            remember_removed(&plugin, &key);
        }

        local_changed();
    });
}

pub fn storage_cleared(plugin: &str) {
    for synced in crate::lua::host::synced_storage() {
        if synced.identifier == plugin {
            for key in &synced.keys {
                storage_changed(plugin, key, true);
            }
        }
    }
}

pub fn record_error(message: &str) {
    local::put(BUCKET, "lastError", Some(json!(message)));
}

fn clear_error() {
    local::put(BUCKET, "lastError", None);
}

fn reset_base() {
    for key in [
        "base",
        "revision",
        "summary",
        "cloudUpdatedAt",
        STORAGE_REMOVED,
        STORAGE_SKIPPED,
        SETTINGS_SKIPPED,
        ADDONS_REMOVED,
    ] {
        local::put(BUCKET, key, None);
    }
}

fn read_base(remote_revision: u64) -> Document {
    let revision = local::number(BUCKET, "revision");
    let base: Option<Document> = serde_json::from_str(&local::text(BUCKET, "base")).ok();

    match base {
        Some(base) if remote_revision != 0 && remote_revision >= revision => base,
        _ => Document::empty(),
    }
}

fn fetch() -> Result<State, ApiError> {
    let body = api::authenticated("GET", "/v1/sync", None)?;
    serde_json::from_value(body)
        .map_err(|_| ApiError::local("the astral cloud sent an unreadable document"))
}

fn save(remote: &State, document: &Document, restart: bool) -> Result<State, ApiError> {
    let body = api::authenticated(
        "PUT",
        "/v1/sync",
        Some(&json!(Put {
            revision: remote.revision,
            document: document.clone(),
            restart,
        })),
    )?;
    serde_json::from_value(body)
        .map_err(|_| ApiError::local("the astral cloud sent an unreadable document"))
}

fn plan_storage(
    strategy: Strategy,
    base: &Stores,
    local: &LocalStores,
    cloud: &Stores,
    planned: &Document,
) -> MergedStores {
    let mut merged = match strategy {
        Strategy::Merge => merge_stores(base, local, cloud),
        Strategy::Pull => MergedStores {
            stores: cloud.clone(),
            ..merge_stores(
                &pull_base(base, &local.stores, cloud),
                &local.without_removals(),
                cloud,
            )
        },
        Strategy::Push => MergedStores {
            actions: Vec::new(),
            ..merge_stores(cloud, local, cloud)
        },
    };

    let plugins = planned.kind("plugins").installs;
    merged
        .stores
        .retain(|plugin, _| plugins.iter().any(|install| &install.id == plugin));

    merged
}

fn refuse_mass_removal(local: &Document, actions: &[Action]) -> Result<(), ApiError> {
    match mass_removal(local, actions) {
        Some(count) => Err(ApiError::local(&tr_with(
            "ASTRAL_CLOUD_SYNC_MASS_REMOVAL",
            &[("count", count.to_string())],
        ))),
        None => Ok(()),
    }
}

fn attempt(request: Request) -> Result<(), ApiError> {
    if !crate::plugins::marketplace::wait_for_catalog(CATALOG_TIMEOUT) {
        return Err(ApiError::local(tr("ASTRAL_CLOUD_SYNC_NO_CATALOG")));
    }

    let strategy = request.strategy();
    let remote = fetch()?;

    let nothing_to_pull = strategy == Strategy::Pull && remote.revision == 0;

    if nothing_to_pull || (remote.deleted && request == Request::Automatic) {
        return Err(ApiError::deleted_elsewhere());
    }

    let base = read_base(remote.revision);
    let uninstalled = removed_addons();
    let mut device = device::collect(&[&base, &remote.document]);

    if request == Request::Automatic && strategy != Strategy::Pull {
        keep_unexplained(&mut device, &base, &remote.document, &uninstalled);
    }

    let held = crate::plugins::marketplace::plugins_root()
        .map(|root| crate::plugins::data_rollback::on_older_data(&root))
        .unwrap_or_default();
    hold_settings(&mut device, &remote.document, &held);
    let own_themes = device::collect_themes(removed_themes(&uninstalled));

    if remote.document.themes.is_some() {
        device::name_own_theme(&mut device, &own_themes);
    }

    let mut planned = plan(strategy, &base, &device, &remote.document);

    drop_unknown_kinds(&mut planned.document, &remote.document);
    let mut skipped_settings = leave_out_unfit_settings(&mut planned, &remote.document);

    if request == Request::Automatic {
        refuse_mass_removal(&device, &planned.actions)?;
    }

    let previous = base.storage.clone().unwrap_or_default();
    let local = device::collect_storage(&planned.document.kind("plugins").installs, &held);
    let stores = remote
        .document
        .storage
        .as_ref()
        .map(|cloud| plan_storage(strategy, &previous, &local, cloud, &planned.document));

    if let Some(stores) = &stores {
        planned.document.storage = Some(stores.stores.clone());
        planned.actions.extend(stores.actions.iter().cloned());
    }

    let previous_themes = base.themes.clone().unwrap_or_default();
    let themes = remote
        .document
        .themes
        .as_ref()
        .map(|cloud| plan_themes(strategy, &previous_themes, &own_themes, cloud));

    if let Some(themes) = &themes {
        planned.document.themes = Some(themes.themes.clone());
        planned.actions.extend(themes.actions.iter().cloned());
    }

    let installs = planned
        .actions
        .iter()
        .any(|action| matches!(action, Action::Install { .. }));
    APPLYING.store(true, Ordering::Release);
    let failed = device::apply(&planned.actions);
    crate::settings::store::flush();
    APPLYING.store(false, Ordering::Release);

    let saved = if strategy == Strategy::Pull || planned.document == remote.document {
        remote
    } else {
        save(&remote, &planned.document, request != Request::Automatic)?
    };

    skipped_settings.extend(saved.skipped.iter().cloned());
    skipped_settings.sort();
    skipped_settings.dedup();
    put_list(SETTINGS_SKIPPED, &skipped_settings);

    let mut agreed = reconcile_base(&saved.document, &base, &failed);
    hold_settings(&mut agreed, &base, &held);

    if let (Some(stores), Some(cloud)) = (&stores, &saved.document.storage) {
        let mut agreed_on = agreed_stores(cloud, &previous, &local, &stores.skipped, &failed);
        hold_stores(&mut agreed_on, &previous, &held);
        agreed.storage = Some(agreed_on);
        put_list(STORAGE_SKIPPED, &stores.skipped);
        forget_removed(&local.removed);
    } else {
        agreed.storage = base.storage;
    }

    agreed.themes = match (&themes, &saved.document.themes) {
        (Some(themes), Some(cloud)) => Some(agreed_themes(
            cloud,
            &previous_themes,
            &themes.skipped,
            &failed,
        )),
        _ => base.themes,
    };

    forget_removed_addons(&uninstalled, &agreed);

    if installs && failed.is_empty() {
        RERUN.store(true, Ordering::Release);
    }

    local::put(
        BUCKET,
        "base",
        serde_json::to_string(&agreed).ok().map(Value::String),
    );
    local::put(BUCKET, "revision", Some(json!(saved.revision)));
    local::put(
        BUCKET,
        "summary",
        serde_json::to_string(&device::summarize(&saved.document))
            .ok()
            .map(Value::String),
    );
    local::put(
        BUCKET,
        "cloudUpdatedAt",
        saved.updated_at.map(Value::String),
    );
    Ok(())
}

/// Turns syncing off here too, since going on would put back what the user deleted.
fn stop_after_deletion() {
    if !wants_sync() {
        return;
    }

    turn_off();
    local::put(BUCKET, DELETED_ELSEWHERE, Some(json!(true)));
    crate::app::host::toast(
        tr("ASTRAL_CLOUD_SYNC_STATUS_OFF"),
        tr("ASTRAL_CLOUD_SYNC_DELETED_ELSEWHERE"),
    );
}

fn turn_off() {
    local::put(BUCKET, "enabled", Some(json!(false)));
    local::put(BUCKET, "lastSyncedAt", None);
    clear_error();
    reset_base();
}

fn run(request: Request) -> bool {
    if account::current().is_none() {
        return false;
    }

    let outcome = attempt(request).or_else(|error| {
        if error.is_conflict() {
            attempt(request)
        } else {
            Err(error)
        }
    });

    match outcome {
        Ok(()) => {
            local::put(
                BUCKET,
                "lastSyncedAt",
                Some(json!(crate::support::bridge::epoch_ms())),
            );
            clear_error();
            true
        }
        Err(error) if error.is_deleted_elsewhere() => {
            stop_after_deletion();
            false
        }
        Err(error) => {
            crate::app::host::log(&format!(
                "Failed to sync with the astral cloud: {}",
                error.message
            ));

            if account::current().is_some() {
                record_error(&error.message);
            }

            false
        }
    }
}

pub fn now(strategy: Option<Strategy>) -> bool {
    let Ok(_held) = RUNNING.try_lock() else {
        RERUN.store(true, Ordering::Release);
        return false;
    };

    SYNCING.store(true, Ordering::Release);
    crate::app::refresh_settings();
    let mut next = strategy.map_or(Request::Automatic, Request::Chosen);
    let mut ok;

    loop {
        RERUN.store(false, Ordering::Release);
        ok = run(next);
        next = Request::Automatic;

        if !RERUN.load(Ordering::Acquire) {
            break;
        }
    }

    SYNCING.store(false, Ordering::Release);
    crate::app::refresh_settings();
    ok
}

pub fn now_in_background(strategy: Option<Strategy>) {
    crate::support::executor::spawn(move || now(strategy));
}

fn begin() -> bool {
    match fetch() {
        Ok(remote) => {
            let revision = local::number(BUCKET, "revision");
            let agreed = revision > 0 && remote.revision >= revision;
            local::put(BUCKET, "enabled", Some(json!(true)));
            local::put(BUCKET, DELETED_ELSEWHERE, None);
            clear_error();
            local::put(
                BUCKET,
                "pendingChoice",
                Some(json!(remote.revision > 0 && !agreed)),
            );

            if remote.revision == 0 {
                return now(Some(Strategy::Push));
            }

            if agreed {
                return now(None);
            }

            crate::app::refresh_settings();
            true
        }
        Err(error) => {
            crate::app::host::log(&format!(
                "Failed to read the astral cloud setup: {}",
                error.message
            ));
            record_error(&error.message);
            crate::app::refresh_settings();
            false
        }
    }
}

pub fn connect() -> bool {
    reset_base();
    begin()
}

pub fn disconnect() {
    for key in [
        "pendingChoice",
        "enabled",
        "lastSyncedAt",
        "lastError",
        DELETED_ELSEWHERE,
    ] {
        local::put(BUCKET, key, None);
    }

    reset_base();
}

pub fn set_enabled(enabled: bool) {
    if enabled {
        crate::support::executor::spawn(begin);
        return;
    }

    local::put(BUCKET, "pendingChoice", None);
    local::put(BUCKET, "enabled", Some(json!(false)));
}

pub fn counts_hours() -> bool {
    !local::flag(BUCKET, HOURS_OFF)
}

pub fn set_counts_hours(counted: bool) {
    local::put(BUCKET, HOURS_OFF, (!counted).then(|| json!(true)));
}

pub fn set_mode(mode: Mode) {
    local::put(BUCKET, "mode", Some(json!(mode.name())));

    if is_enabled() {
        now_in_background(None);
    }
}

pub fn resolve_first_sync(strategy: Strategy) {
    local::put(BUCKET, "pendingChoice", None);
    now_in_background(Some(strategy));
}

pub fn delete_data() {
    crate::support::executor::spawn(|| {
        match api::authenticated("DELETE", "/v1/sync", None) {
            Ok(_) => turn_off(),
            Err(error) => {
                crate::app::host::log(&format!(
                    "Failed to delete the astral cloud data: {}",
                    error.message
                ));
                record_error(&error.message);
            }
        }

        crate::app::refresh_settings();
    });
}

pub fn local_changed() {
    if APPLYING.load(Ordering::Acquire) || !is_enabled() || mode() == Mode::Download {
        return;
    }

    let ticket = SCHEDULED.fetch_add(1, Ordering::AcqRel) + 1;
    crate::support::executor::after(SYNC_DELAY, move || {
        if SCHEDULED.load(Ordering::Acquire) == ticket && is_enabled() && mode() != Mode::Download {
            now(None);
        }
    });
}

pub fn settings_changed(changes: &[Value]) {
    let relevant = changes.iter().any(|change| {
        let store = change
            .get("store")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let key = change
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or_default();
        !device::is_local_key(store, key)
    });

    if relevant {
        crate::support::executor::spawn(local_changed);
    }
}

pub fn foreground() {
    sent_installs::foreground();
    let since = (crate::support::bridge::epoch_ms() as u64).saturating_sub(last_synced_ms());

    if is_enabled() && since >= FOREGROUND_INTERVAL_MS {
        now_in_background(None);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Upload,
    Download,
    FirstPush,
    Delete,
    SignOutOthers,
    DeleteAccount,
}

pub fn ask(pending: Pending, question: &Question) {
    crate::app::questions::ask_to(question, move || carry_out(pending));
}

fn carry_out(pending: Pending) {
    match pending {
        Pending::Upload => now_in_background(Some(Strategy::Push)),
        Pending::Download => now_in_background(Some(Strategy::Pull)),
        Pending::FirstPush => resolve_first_sync(Strategy::Push),
        Pending::Delete => delete_data(),
        Pending::SignOutOthers => sessions::sign_out_others(),
        Pending::DeleteAccount => stored_data::delete(),
    }
}

use core::ffi::c_int;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::api::Outcome;
use super::live_steps::{self, Change, Rows, Step, Steps, read_event, read_stored};
use super::{Plugin, boundary};
use crate::api::{NOREF, Type};
use crate::discord::cache;
use crate::enums::LiveSource;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

const FUNCTION: &str = "astral.live";
const LANE: &str = "live";
const STAGE: &str = "live";
const WHERE_STAGE: &str = "live where";
const READY: &str = "READY";
const FIRST_SERVER: &str = "INITIAL_GUILD";
const MOST_VIEWS: usize = 16;
const LONGEST_NAME: usize = 64;
const PAGE: usize = 200;
const PRIVATE_KEYS: &str = "00000000000000000000:";

static IN_USE: AtomicBool = AtomicBool::new(false);
static CONNECTED: Mutex<String> = Mutex::new(String::new());
static FIRST: Mutex<Option<(String, live_steps::Fields)>> = Mutex::new(None);

/// The rows an addon follows.
pub struct View {
    id: u64,
    source: LiveSource,
    shows: c_int,
    changed: c_int,
    remember: Option<String>,
    rows: Rows,
}

impl View {
    pub fn references(&self) -> [c_int; 2] {
        [self.shows, self.changed]
    }
}

pub const fn permission(source: LiveSource) -> Capability {
    match source {
        LiveSource::Relationships => Capability::DiscordRelationships,
        LiveSource::Servers | LiveSource::PrivateChannels => Capability::DiscordGuilds,
    }
}

fn connected() -> String {
    CONNECTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn person(id: &str) -> Option<Value> {
    cache::user(id).map(|user| Value::clone(&user))
}

fn stored_rows(source: LiveSource) -> Vec<(String, serde_json::Map<String, Value>)> {
    let (table, prefix) = match source {
        LiveSource::Relationships => ("relationships", ""),
        LiveSource::Servers => ("guilds", ""),
        LiveSource::PrivateChannels => ("channels", PRIVATE_KEYS),
    };

    let mut rows = Vec::new();
    let mut after = String::new();

    loop {
        let page = cache::stored_scan(table, prefix, PAGE, &after);
        let is_last = page.len() < PAGE;

        for (key, mut record) in page {
            if record["id"].is_null() {
                record["id"] = json!(key.rsplit(':').next());
            }

            rows.extend(read_stored(source, &record, &person));
            after = key;
        }

        if is_last {
            return rows;
        }
    }
}

fn storage_key(account: &str, name: &str) -> String {
    super::api::account_key(account, &format!("live:{name}"))
}

fn remembered(plugin: &Plugin, account: &str, name: &str) -> Option<Value> {
    super::api::storage().get(plugin.identifier(), &storage_key(account, name))
}

fn remember(plugin: &Plugin, view: &View) {
    let Some(name) = &view.remember else {
        return;
    };

    let key = storage_key(view.rows.account(), name);

    if !super::api::keep_for(plugin, &key, &view.rows.to_remember()) {
        super::developer_log(&format!(
            "{}: {FUNCTION}: could not remember '{name}'",
            plugin.identifier()
        ));
    }
}

fn is_shown(plugin: *mut Plugin, shows: c_int, row: &Value) -> bool {
    if shows == NOREF {
        return true;
    }

    let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
        return false;
    };

    let top = lua.top();
    lua.push_reference(shows);
    lua.push_json(row, 0);
    let answered = boundary::call(plugin, shows, 1, 1, WHERE_STAGE);
    let is_shown = answered && lua.to_bool(-1);
    lua.set_top(top);

    if !answered {
        super::callback_failed(plugin);
    }

    is_shown
}

fn tell(plugin: *mut Plugin, changed: c_int, change: &Change) {
    if changed == NOREF {
        return;
    }

    let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
        return;
    };

    let top = lua.top();
    lua.push_reference(changed);
    lua.push_json(
        &json!({
            "added": change.added, "changed": change.changed, "removed": change.removed,
            "away": change.away, "fresh": change.fresh,
        }),
        0,
    );
    let succeeded = boundary::call(plugin, changed, 1, 0, STAGE);
    lua.set_top(top);

    if !succeeded {
        super::callback_failed(plugin);
    }
}

/// Runs `work` on the rows of a view while its addon may turn the view off.
fn update(
    plugin: *mut Plugin,
    id: u64,
    work: impl FnOnce(&mut Rows, &mut dyn FnMut(&Value) -> bool) -> Change,
) {
    let views = |plugin: *mut Plugin| unsafe { &mut (*plugin).live_views };

    let Some(position) = views(plugin).iter().position(|view| view.id == id) else {
        return;
    };

    let view = &mut views(plugin)[position];
    let (shows, changed) = (view.shows, view.changed);
    let mut rows = core::mem::take(&mut view.rows);
    let change = work(&mut rows, &mut |row| is_shown(plugin, shows, row));

    let Some(view) = views(plugin).iter_mut().find(|view| view.id == id) else {
        return;
    };

    view.rows = rows;

    if !change.is_empty() {
        tell(plugin, changed, &change);

        if let Some(view) = views(plugin).iter().find(|view| view.id == id) {
            remember(unsafe { &*plugin }, view);
        }
    }
}

/// The views of every addon that runs, in the order they are told.
fn views_by_addon() -> Vec<(String, Vec<(u64, LiveSource)>)> {
    let _held = super::lock();

    super::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running() && !plugin.live_views.is_empty())
        .map(|plugin| {
            let views = plugin.live_views.iter().map(|view| (view.id, view.source));

            (plugin.identifier().to_owned(), views.collect())
        })
        .collect()
}

/// Does something for each view and lets others in between: to draw, or to run another addon.
fn each_view(mut act: impl FnMut(*mut Plugin, u64, LiveSource)) {
    for (identifier, views) in views_by_addon() {
        for (id, source) in views {
            let _held = super::lock();

            let Some(plugin) = super::find(&identifier) else {
                break;
            };

            if unsafe { (*plugin).running() } {
                act(plugin, id, source);
            }
        }
    }
}

fn sign_in(plugin: *mut Plugin, id: u64, account: &str) {
    let Some(view) = unsafe { &mut (*plugin).live_views }
        .iter_mut()
        .find(|view| view.id == id && view.rows.account() != account)
    else {
        return;
    };

    let saved = view
        .remember
        .as_deref()
        .and_then(|name| remembered(unsafe { &*plugin }, account, name));
    view.rows = Rows::new(account, saved.as_ref()).as_news(view.remember.is_some());
}

fn with_names(source: LiveSource, step: Step) -> Step {
    let named = |rows: Vec<(String, serde_json::Map<String, Value>)>| {
        rows.into_iter()
            .map(|(id, mut fields)| {
                if !fields.contains_key("name")
                    && let Some(known) = cache::guild(&id)
                {
                    for name in ["name", "icon", "owner_id"] {
                        if let Some(value) = known.get(name) {
                            fields.insert(name.to_owned(), live_steps::unset(value.clone()));
                        }
                    }
                }

                (id, fields)
            })
            .collect()
    };

    match step {
        Step::Everything { rows, more } if source == LiveSource::Servers => Step::Everything {
            rows: named(rows),
            more,
        },
        step => step,
    }
}

fn deliver(account: Option<&str>, steps: Steps) {
    if let Some(account) = account {
        each_view(|plugin, id, _| sign_in(plugin, id, account));
    }

    for (source, step) in steps {
        let step = with_names(source, step);

        each_view(|plugin, id, of| {
            if of == source {
                update(plugin, id, |rows, shows| {
                    if rows.account().is_empty() {
                        return Change::default();
                    }

                    rows.apply(step.clone(), shows)
                });
            }
        });
    }
}

/// Reads what an event from Discord says, and tells the addons after Discord has it.
pub fn observe(kind: &str, message: &[u8]) {
    if kind == FIRST_SERVER {
        *FIRST.lock().unwrap_or_else(PoisonError::into_inner) = live_steps::read_first(message);
        return;
    }

    let first = (kind == READY)
        .then(|| FIRST.lock().unwrap_or_else(PoisonError::into_inner).take())
        .flatten();

    let account = (kind == READY)
        .then(|| {
            sonic_rs::get(message, ["d", "user", "id"])
                .ok()
                .and_then(|id| serde_json::from_str::<String>(id.as_raw_str()).ok())
        })
        .flatten();

    if let Some(account) = &account {
        account.clone_into(&mut CONNECTED.lock().unwrap_or_else(PoisonError::into_inner));
    }

    if !IN_USE.load(Ordering::Acquire) {
        return;
    }

    let mut steps = read_event(kind, message, &person);

    if let Some(first) = first {
        live_steps::add_first(&mut steps, first);
    }

    if !steps.is_empty() {
        crate::support::executor::spawn_in_order(LANE.to_owned(), move || {
            deliver(account.as_deref(), steps);
        });
    }
}

pub fn is_followed() -> bool {
    IN_USE.load(Ordering::Acquire)
        && super::plugins()
            .into_iter()
            .any(|plugin| unsafe { !(*plugin).live_views.is_empty() })
}

/// Fills a new view from Discord's own store, unless only Discord's first message can tell what
/// changed since the rows were remembered.
fn begin(identifier: &str, id: u64) {
    let _held = super::lock();

    let Some(plugin) = super::find(identifier) else {
        return;
    };

    let Some(view) = unsafe { &(*plugin).live_views }
        .iter()
        .find(|view| view.id == id)
    else {
        return;
    };

    let account = view.rows.account();
    let is_connected = !account.is_empty() && connected() == account;

    if account.is_empty() || (view.remember.is_some() && !is_connected) {
        return;
    }

    let rows = stored_rows(view.source);
    update(plugin, id, |known, shows| known.fill(rows, shows));
}

fn function_field(lua: &mut Lua, name: &str) -> Result<c_int, String> {
    lua.get_field(1, name);

    let reference = match lua.kind(-1) {
        Type::Nil => Ok(NOREF),
        Type::Function => return Ok(lua.reference()),
        _ => Err(format!("{FUNCTION}: {name} must be a function")),
    };

    lua.pop(1);

    reference
}

fn text_field(lua: &mut Lua, name: &str) -> Option<String> {
    lua.get_field(1, name);
    let text = lua.is_string(-1).then(|| lua.text(-1)).flatten();
    lua.pop(1);

    text
}

pub fn follow(lua: &mut Lua) -> Outcome {
    lua.check_type(1, Type::Table)?;
    let source = text_field(lua, "from")
        .and_then(|name| LiveSource::parse(&name))
        .ok_or_else(|| {
            format!("{FUNCTION}: from is one of relationships, servers, private_channels")
        })?;
    lua.require_permission(permission(source))?;
    let remember = text_field(lua, "remember");

    if let Some(name) = &remember {
        lua.require_permission(Capability::Storage)?;

        if name.is_empty() || name.len() > LONGEST_NAME {
            return Err(format!(
                "{FUNCTION}: remember is a name of 1 to {LONGEST_NAME} bytes"
            ));
        }
    }

    let plugin = super::plugin_of(lua);
    let views = unsafe { &mut (*plugin).live_views };

    if views.len() >= MOST_VIEWS {
        return Err(format!("{FUNCTION}: at most {MOST_VIEWS} per plugin"));
    }

    if remember.is_some() && views.iter().any(|view| view.remember == remember) {
        return Err(format!("{FUNCTION}: another one remembers under this name"));
    }

    let shows = function_field(lua, "where")?;
    let changed = function_field(lua, "on_change")?;
    let account = cache::current_user().unwrap_or_default();
    let saved = remember
        .as_deref()
        .filter(|_| !account.is_empty())
        .and_then(|name| remembered(unsafe { &*plugin }, &account, name));
    let id = super::next_request();
    let rows = Rows::new(&account, saved.as_ref()).as_news(remember.is_some());
    unsafe { &mut (*plugin).live_views }.push(View {
        id,
        source,
        shows,
        changed,
        remember,
        rows,
    });
    IN_USE.store(true, Ordering::Release);
    let identifier = unsafe { (*plugin).identifier() }.to_owned();
    crate::support::executor::spawn_in_order(LANE.to_owned(), move || begin(&identifier, id));
    lua.push_integer(id as i64);

    Ok(1)
}

fn view_of(lua: &Lua) -> Result<Option<&'static View>, String> {
    let id = lua.check_integer(1)? as u64;
    let plugin = super::plugin_of(lua);

    Ok(unsafe { &(*plugin).live_views }
        .iter()
        .find(|view| view.id == id))
}

pub fn count(lua: &mut Lua) -> Outcome {
    let count = view_of(lua)?.map_or(0, |view| view.rows.count());
    lua.push_integer(count as i64);

    Ok(1)
}

pub fn rows(lua: &mut Lua) -> Outcome {
    let view = view_of(lua)?;

    if lua.is_string(2) {
        let id = lua.check_text(2)?;

        match view.and_then(|view| view.rows.row(&id)) {
            Some(row) => lua.push_json(&row, 0),
            None => lua.push_nil(),
        }
    } else {
        let all = view.map(|view| view.rows.all()).unwrap_or_default();
        lua.push_json(&Value::Array(all), 0);
    }

    Ok(1)
}

pub fn remove(lua: &mut Lua) -> Outcome {
    let id = lua.check_integer(1)? as u64;
    let views = unsafe { &mut (*super::plugin_of(lua)).live_views };

    if let Some(position) = views.iter().position(|view| view.id == id) {
        for reference in views.remove(position).references() {
            lua.release(reference);
        }
    }

    Ok(0)
}

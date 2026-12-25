use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use super::api::Outcome;
use crate::handle::Lua;
use crate::plugins::capability::Capability;
use crate::wire::host_taps;

pub const MAX_PER_PLUGIN: usize = 8;

struct Tap {
    request: u64,
    plugin: String,
    module: String,
    number: u16,
}

static TAPS: Mutex<Vec<Tap>> = Mutex::new(Vec::new());

fn sync_modules(taps: &[Tap]) {
    let numbers = |events: bool| {
        taps.iter()
            .filter(move |tap| host_taps::is_event(&tap.module) == events)
            .map(|tap| tap.number)
    };

    host_taps::set_modules(numbers(false));
    host_taps::set_events(numbers(true));
}

fn deliver(mut call: Value) {
    crate::support::executor::spawn_in_order("taps".to_owned(), move || {
        super::login_text::mask(&mut call["arguments"]);
        let module = call["module"].as_str().unwrap_or_default().to_owned();
        let requests: Vec<u64> = TAPS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|tap| tap.module == module)
            .map(|tap| tap.request)
            .collect();
        let gone: Vec<u64> = requests
            .into_iter()
            .filter(|request| !super::socket_event(*request, &call, false))
            .collect();

        if !gone.is_empty() {
            let mut taps = TAPS.lock().unwrap_or_else(PoisonError::into_inner);
            taps.retain(|tap| !gone.contains(&tap.request));
            sync_modules(&taps);
        }
    });
}

fn is_known(module: &str) -> bool {
    host_taps::is_event(module) || host_taps::module_number(module).is_some()
}

pub fn tap(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::EventsGateway)?;
    let module = lua.check_text(1)?;
    lua.check_type(2, crate::api::Type::Function)?;

    if host_taps::is_withheld(&module) && is_known(&module) {
        return Err(format!(
            "astral.events.tap: '{module}' can carry sign-in, payment or private data and is withheld"
        ));
    }

    let number = host_taps::module_number(&module).ok_or_else(|| {
        format!("astral.events.tap: Phoenix has no native module or event named '{module}'")
    })?;
    let plugin = super::identifier_of(lua);

    if TAPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|tap| tap.plugin == plugin)
        .count()
        >= MAX_PER_PLUGIN
    {
        return Err(format!(
            "astral.events.tap: at most {MAX_PER_PLUGIN} taps per plugin"
        ));
    }

    host_taps::set_handler(deliver);
    let request = super::start_callback(lua, 2);
    let mut taps = TAPS.lock().unwrap_or_else(PoisonError::into_inner);
    taps.push(Tap {
        request,
        plugin,
        module,
        number,
    });
    sync_modules(&taps);
    drop(taps);
    lua.push_integer(request as i64);

    Ok(1)
}

pub fn untap(lua: &mut Lua) -> Outcome {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let plugin = super::identifier_of(lua);
    let mut taps = TAPS.lock().unwrap_or_else(PoisonError::into_inner);
    let before = taps.len();
    taps.retain(|tap| !(tap.request == request && tap.plugin == plugin));
    let removed = taps.len() != before;
    sync_modules(&taps);
    drop(taps);

    if removed {
        super::release_callback(lua, request);
    }

    lua.push_bool(removed);

    Ok(1)
}

pub fn forget_plugin(plugin: &str) {
    let mut taps = TAPS.lock().unwrap_or_else(PoisonError::into_inner);
    taps.retain(|tap| tap.plugin != plugin);
    sync_modules(&taps);
}

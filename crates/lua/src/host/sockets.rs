use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

use super::api::Outcome;
use super::rooms::{self, Heard};
use crate::api as lua;
use crate::handle::Lua;
use crate::plugins::capability::Capability;
use crate::support::address::Address;

#[cfg(not(target_family = "wasm"))]
mod native;

#[cfg(not(target_family = "wasm"))]
use native::Outbox;

#[cfg(target_family = "wasm")]
#[derive(Clone)]
enum Outbox {}

#[cfg(target_family = "wasm")]
impl Outbox {
    fn send(&self, _message: Outgoing) -> bool {
        match *self {}
    }
}

pub const MAX_PER_PLUGIN: usize = 4;
pub const MAX_MESSAGE: usize = 1 << 20;

pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

struct Open {
    plugin: String,
    url: String,
    outgoing: Option<Outbox>,
}

/// Opens sockets where astral can't reach the network itself, such as a page's own `WebSocket`.
pub struct Host {
    pub open: fn(request: u64, url: &str),
    pub send: fn(request: u64, message: Outgoing),
}

static HOST: OnceLock<Host> = OnceLock::new();
static OPEN: Mutex<Option<HashMap<u64, Open>>> = Mutex::new(None);

fn with_open<T>(work: impl FnOnce(&mut HashMap<u64, Open>) -> T) -> T {
    work(
        OPEN.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(HashMap::new),
    )
}

pub struct Target {
    pub secure: bool,
    pub host: String,
    pub port: u16,
}

pub fn target(url: &str) -> Result<Target, String> {
    let address = Address::read(url)
        .ok_or_else(|| "the URL must be a wss:// address without credentials".to_owned())?;

    let secure = match address.scheme.as_str() {
        "wss" => true,
        "ws" => false,
        _ => return Err("the URL must start with wss://".into()),
    };

    let host = address
        .host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();

    if !secure && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") {
        return Err("plain ws:// is only allowed to localhost; use wss://".into());
    }

    let port = address
        .port
        .ok_or_else(|| "the URL has a bad port".to_owned())?;

    Ok(Target { secure, host, port })
}

fn deliver(request: u64, event: &Value, finished: bool) -> bool {
    match rooms::heard(request, event, finished) {
        Heard::NoRoom => super::socket_event(request, event, finished),
        Heard::Nothing => true,
        Heard::Tell(event) => super::socket_event(request, &event, finished),
    }
}

/// Opens a socket to astral's own server, which needs no permission for its host.
pub(super) fn open_own(request: u64, plugin: String, url: String) -> Result<(), String> {
    let target = target(&url)?;
    launch(request, plugin, url, target)
}

pub fn open(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::Network)?;
    let url = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;
    let target = target(&url).map_err(|error| format!("astral.net.socket: {error}"))?;
    super::require_network_host(lua, &url, "astral.net.socket")?;
    super::private_text::check(lua, &url, "astral.net.socket")?;
    let plugin = super::identifier_of(lua);

    if with_open(|open| {
        open.values()
            .filter(|socket| socket.plugin == plugin)
            .count()
    }) >= MAX_PER_PLUGIN
    {
        return Err(format!(
            "astral.net.socket: at most {MAX_PER_PLUGIN} sockets per plugin"
        ));
    }

    let request = super::start_callback(lua, 2);

    if decision == super::permission_prompt::Decision::Ask {
        let Some(owner) = lua.plugin() else {
            return Err("astral.net.socket: no plugin is running".into());
        };

        let held = super::permission_prompt::hold(owner, request, move |allowed| {
            let error = if allowed {
                launch(request, plugin, url, target).err()
            } else {
                Some("permission denied".to_owned())
            };

            if let Some(error) = error {
                deliver(request, &json!({ "event": "error", "data": error }), true);
            }
        });

        if !held {
            deliver(
                request,
                &json!({ "event": "error", "data": "too many requests wait for a permission" }),
                true,
            );
        }
    } else {
        launch(request, plugin, url, target)?;
    }

    lua.push_integer(request as i64);

    Ok(1)
}

pub fn set_host(host: Host) {
    let _ = HOST.set(host);
}

/// Hands a plugin what its host-made socket did; a finished one is forgotten.
pub fn host_event(request: u64, event: &Value, finished: bool) -> bool {
    if finished {
        forget(request);
    }

    deliver(request, event, finished)
}

fn forget(request: u64) {
    with_open(|open| open.remove(&request));
}

#[cfg(not(target_family = "wasm"))]
fn launch_own(request: u64, url: String, target: Target) -> Result<Outbox, String> {
    native::launch(request, url, target)
}

#[cfg(target_family = "wasm")]
fn launch_own(_request: u64, _url: String, _target: Target) -> Result<Outbox, String> {
    Err("astral.net.socket: this page opens no sockets".into())
}

fn launch(request: u64, plugin: String, url: String, target: Target) -> Result<(), String> {
    with_open(|open| {
        open.insert(
            request,
            Open {
                plugin,
                url: url.clone(),
                outgoing: None,
            },
        );
    });

    if let Some(host) = HOST.get() {
        (host.open)(request, &url);
        return Ok(());
    }

    match launch_own(request, url, target) {
        Ok(outbox) => {
            with_open(|open| {
                if let Some(socket) = open.get_mut(&request) {
                    socket.outgoing = Some(outbox);
                }
            });

            Ok(())
        }
        Err(error) => {
            forget(request);
            Err(error)
        }
    }
}

pub(super) fn queue(request: u64, message: Outgoing) -> bool {
    let known = with_open(|open| open.get(&request).map(|socket| socket.outgoing.clone()));

    match (known, HOST.get()) {
        (Some(Some(outbox)), _) => outbox.send(message),
        (Some(None), Some(host)) => {
            (host.send)(request, message);
            true
        }
        _ => false,
    }
}

fn own_request(lua: &mut Lua) -> Result<Option<u64>, String> {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);

    Ok(lua
        .plugin()
        .is_some_and(|plugin| plugin.network_requests.contains_key(&request))
        .then_some(request))
}

pub fn send(lua: &mut Lua) -> Outcome {
    let request = own_request(lua)?;
    let data = lua.check_bytes(2)?;

    if data.len() > MAX_MESSAGE {
        return Err("astral.net.send: messages are at most 1 MiB".into());
    }

    let Some(request) = request else {
        lua.push_bool(false);
        return Ok(1);
    };

    if let Some(url) = with_open(|open| open.get(&request).map(|socket| socket.url.clone())) {
        super::private_text::check(lua, &url, "astral.net.send")?;
    }

    let message = if lua.to_bool(3) {
        Outgoing::Binary(data.to_vec())
    } else {
        Outgoing::Text(String::from_utf8_lossy(data).into_owned())
    };

    let queued = queue(request, message);
    lua.push_bool(queued);

    Ok(1)
}

pub fn close(request: u64) -> bool {
    super::permission_prompt::drop_held(request) || queue(request, Outgoing::Close)
}

pub fn close_socket(lua: &mut Lua) -> Outcome {
    let closed = own_request(lua)?.is_some_and(close);
    lua.push_bool(closed);

    Ok(1)
}

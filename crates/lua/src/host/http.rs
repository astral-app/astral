use crate::plugins::capability::Capability;
use core::ffi::c_int;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::api::{self as lua, NOREF};
use crate::handle::Lua;
use crate::host::commands::{Command, chosen, under_subcommands, with_files};
use crate::host::controls::{self, Answer};
use crate::host::message_lists::{Place, place_of};
use crate::host::registrations::{self, Registration};
use crate::host::required_hooks::{self, RequiredHook};
use crate::host::shared_answer::{self, SharedAnswer};
use crate::host::{self as host, Plugin};
use crate::support::address::{self, Address};
use crate::support::interactions::{CONTROL, EPHEMERAL, FORM, NO_ANSWER};
use crate::support::translations::tr_with;

pub const HOLD_REQUEST: &str = "hold";
pub const MAXIMUM_HTTP_BODY: usize = 4 << 20;
static HOLD_LIMIT_MS: AtomicU64 = AtomicU64::new(600_000);
const HOLD_TIMED_OUT: &str = "timeout";
pub const COMMAND_APPLICATION: &str = "1000000000000000001";
pub const COMMAND_APPLICATION_ICON: &str = "astral";

#[derive(Clone, Default)]
pub struct HttpRequest {
    pub id: u64,
    pub method: String,
    pub url: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Default)]
pub struct HttpResponse {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Default)]
pub struct HttpDecision {
    pub changed: bool,
    pub response: Option<HttpResponse>,
}

#[derive(Default)]
struct HoldState {
    done: bool,
    failed: bool,
    response: Option<HttpResponse>,
    changes: Option<Value>,
}

struct Hold {
    owner: usize,
    state: Mutex<HoldState>,
    ready: Condvar,
}

/// Changes how long a held request may wait before it ends on its own.
pub fn set_hold_limit(limit: Duration) {
    let limit = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
    HOLD_LIMIT_MS.store(limit, Ordering::Relaxed);
}

fn hold_limit() -> Duration {
    Duration::from_millis(HOLD_LIMIT_MS.load(Ordering::Relaxed))
}

impl Hold {
    #[cfg(not(target_os = "wasi"))]
    fn wait(&self) -> bool {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (guard, _) = self
            .ready
            .wait_timeout_while(guard, hold_limit(), |state| !state.done)
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        guard.done
    }

    #[cfg(target_os = "wasi")]
    fn wait(&self) -> bool {
        let deadline = std::time::Instant::now() + hold_limit();

        while std::time::Instant::now() < deadline {
            crate::support::executor::run_due();
            super::timers::fire_due();
            crate::network::http::finish_started();

            if self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .done
            {
                return true;
            }
        }

        false
    }
}

static HOLDS: Mutex<BTreeMap<u64, Arc<Hold>>> = Mutex::new(BTreeMap::new());
static PENDING_INTERACTIONS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn holds() -> std::sync::MutexGuard<'static, BTreeMap<u64, Arc<Hold>>> {
    HOLDS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn hidden_header(name: &str) -> bool {
    matches!(name, "authorization" | "cookie" | "set-cookie")
}

pub fn contains_control(value: &str) -> bool {
    value
        .bytes()
        .any(|byte| byte.is_ascii_control() || byte == b' ')
}

/// Whether this plugin is the one that asked for the request to wait.
fn holds_request(plugin: *const Plugin, exchange: u64) -> bool {
    holds()
        .get(&exchange)
        .is_some_and(|hold| hold.owner == plugin as usize)
}

fn finish_own_hold(
    lua: &Lua,
    exchange: u64,
    response: Option<HttpResponse>,
    changes: Option<Value>,
) {
    if holds_request(host::plugin_of(lua), exchange) {
        finish_hold(exchange, response, changes);
    }
}

/// How many requests addons are looking at or holding right now.
pub fn requests_in_hand() -> usize {
    HOLDS.lock().map_or(0, |holds| holds.len())
}

/// Ends a hold and tells whether it was still waiting.
pub fn finish_hold(exchange: u64, response: Option<HttpResponse>, changes: Option<Value>) -> bool {
    end_hold(
        exchange,
        HoldState {
            response,
            changes,
            ..HoldState::default()
        },
    )
}

fn end_hold(exchange: u64, ending: HoldState) -> bool {
    let Some(hold) = holds().remove(&exchange) else {
        return false;
    };

    let mut state = hold
        .state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    *state = HoldState {
        done: true,
        ..ending
    };

    hold.ready.notify_all();

    true
}

pub(crate) fn release_hooks(plugin: *mut Plugin) {
    let plugin_ref = unsafe { &mut *plugin };
    let hooks = core::mem::take(&mut plugin_ref.http_hooks);

    if let Some(mut lua) = Lua::of_plugin(plugin_ref) {
        for hook in hooks {
            lua.release(hook.request);
            lua.release(hook.response);
            lua.release(hook.failed);
            lua.release(hook.expired);
        }
    }

    let owned: Vec<u64> = holds()
        .iter()
        .filter(|(_, hold)| hold.owner == plugin as usize)
        .map(|(exchange, _)| *exchange)
        .collect();

    for exchange in owned {
        end_hold(
            exchange,
            HoldState {
                failed: plugin_ref.failed,
                ..HoldState::default()
            },
        );
    }
}

fn runs_for(plugin: *mut Plugin, path: &str) -> bool {
    host::scopes::allows_request(unsafe { (*plugin).identifier() }, path)
}

fn hook_matches(hook: &crate::host::HttpHook, method: &str, path: &str) -> bool {
    (hook.method.is_empty() || hook.method == method)
        && astral_pluto_vm::pattern::is_match(path.as_bytes(), hook.pattern.as_bytes())
}

fn push_headers(lua: &mut Lua, headers: &[(String, String)]) {
    lua.create_table(0, headers.len() as c_int);

    for (name, value) in headers.iter().filter(|(name, _)| !hidden_header(name)) {
        lua.get_field(-1, name);

        let joined = match lua.text(-1).filter(|_| lua.is_string(-1)) {
            Some(previous) => format!("{previous}, {value}"),
            None => value.clone(),
        };

        lua.pop(1);
        lua.set_text(name, &joined);
    }
}

const SHIELDED_PREFIXES: [&str; 3] = ["/auth/", "/oauth2/", "/users/@me/mfa/"];

const SHIELDED_PATHS: [&str; 4] = [
    "/users/@me/disable",
    "/users/@me/delete",
    "/users/@me/phone",
    "/users/@me/password",
];

pub(super) fn api_path(path: &str) -> &str {
    let Some(rest) = path.strip_prefix("/api/v") else {
        return path.strip_prefix("/api").unwrap_or(path);
    };

    let version_end = rest
        .find('/')
        .filter(|end| rest[..*end].bytes().all(|byte| byte.is_ascii_digit()));

    version_end.map_or(path, |end| &rest[end..])
}

/// The path as a server may read it: decoded, in one case, without empty or relative parts.
fn plain_path(path: &str) -> String {
    let path = path.split('?').next().unwrap_or(path);
    let decoded = crate::support::bytes::percent_decoded(path).to_ascii_lowercase();
    let mut parts = Vec::new();

    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }

    format!("/{}", parts.join("/"))
}

pub fn shielded(method: &str, path: &str, body: &[u8]) -> bool {
    let path = plain_path(path);
    let route = api_path(&path);

    if SHIELDED_PREFIXES
        .iter()
        .any(|prefix| route.starts_with(prefix))
        || SHIELDED_PATHS.contains(&route)
        || route.contains("/mfa/")
    {
        return true;
    }

    method.eq_ignore_ascii_case("PATCH")
        && route == "/users/@me"
        && body
            .windows(b"password".len())
            .any(|window| window == b"password")
}

fn push_request(lua: &mut Lua, request: &HttpRequest) {
    lua.create_table(0, 6);
    lua.set_text("id", &request.id.to_string());
    lua.set_text("method", &request.method);
    lua.set_text("url", &request.url);
    lua.set_text("path", &request.path);
    push_headers(lua, &request.headers);
    lua.set_field(-2, "headers");
    lua.push_bytes(&request.body);
    lua.set_field(-2, "body");
}

fn headers_from_json(value: &Value, previous: &[(String, String)]) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = previous
        .iter()
        .filter(|(name, _)| hidden_header(name))
        .cloned()
        .collect();

    for (name, header) in value.as_object().into_iter().flatten() {
        let lower = name.to_ascii_lowercase();

        let Some(text) = header.as_str() else {
            continue;
        };

        if hidden_header(&lower)
            || !host::safe_header_name(&lower)
            || !host::safe_header_value(text)
        {
            continue;
        }

        headers.push((lower, text.to_owned()));
    }

    headers
}

/// Takes the login off a request that no longer goes where Discord sent it.
pub fn forget_login_elsewhere(request: &mut HttpRequest, sent_to: &str) {
    if request.url != sent_to && !address::same_origin(&request.url, sent_to) {
        request
            .headers
            .retain(|(name, _)| !hidden_header(&name.to_ascii_lowercase()));
    }
}

fn apply_request_changes(request: &mut HttpRequest, changes: &Value) {
    let mut changed = request.clone();
    change_request(&mut changed, changes);

    if shielded(&changed.method, &changed.path, &changed.body) {
        host::developer_log("astral.net.intercept: change ignored, account routes are off limits");
        return;
    }

    *request = changed;
}

fn change_request(request: &mut HttpRequest, changes: &Value) {
    if let Some(method) = changes.get("method").and_then(Value::as_str) {
        request.method = method.to_owned();
    }

    let previous = request.url.clone();

    if let Some(address) = changes
        .get("url")
        .and_then(Value::as_str)
        .and_then(Address::read_https)
        && crate::network::policy::is_discord_host(&address.host)
    {
        request.url = address.text();
        request.path = address.path().to_owned();
    }

    if let Some(headers) = changes.get("headers").filter(|headers| headers.is_object()) {
        request.headers = headers_from_json(headers, &request.headers);
    }

    forget_login_elsewhere(request, &previous);

    if let Some(body) = changed_body(changes) {
        request.body = body;
    }
}

fn given_body(value: &Value) -> Option<Result<Vec<u8>, &'static str>> {
    if let Some(encoded) = value.get("body_base64").and_then(Value::as_str) {
        return Some(
            crate::host::install::decode_base64(encoded).ok_or("body_base64 is not valid Base64"),
        );
    }

    value
        .get("body")
        .and_then(Value::as_str)
        .map(|body| Ok(body.as_bytes().to_vec()))
}

fn changed_body(value: &Value) -> Option<Vec<u8>> {
    let body = given_body(value)?.and_then(|body| {
        (body.len() <= MAXIMUM_HTTP_BODY)
            .then_some(body)
            .ok_or("the body is larger than 4 MiB")
    });

    body.inspect_err(|problem| {
        host::developer_log(&format!("astral.net.intercept: body ignored, {problem}"));
    })
    .ok()
}

fn response_from_json(value: &Value) -> HttpResponse {
    let mut status = value.get("status").and_then(Value::as_i64).unwrap_or(200);

    if !(100..=599).contains(&status) {
        status = 200;
    }

    HttpResponse {
        status,
        headers: value
            .get("headers")
            .filter(|headers| headers.is_object())
            .map(|headers| headers_from_json(headers, &[]))
            .unwrap_or_default(),
        body: changed_body(value).unwrap_or_default(),
    }
}

fn exchange_argument(lua: &Lua, index: c_int) -> Result<u64, String> {
    let text = lua.check_text(index)?;

    match text.parse::<u64>() {
        Ok(parsed) if parsed != 0 => Ok(parsed),
        _ => Err(format!("astral.net: '{text}' is not a held request")),
    }
}

pub fn register_intercept(lua: &mut Lua) -> crate::host::api::Outcome {
    lua.require_permission(Capability::NetDiscord)?;
    lua.check_type(1, lua::Type::Table)?;

    if lua.plugin().map_or(0, |plugin| plugin.http_hooks.len()) >= 16 {
        return Err("astral.net.intercept: at most 16 intercepts per plugin".into());
    }

    lua.get_field(1, "path");

    if !lua.is_string(-1) {
        return Err("astral.net.intercept: path must be a Lua pattern".into());
    }

    let pattern = lua.text(-1).unwrap_or_default();
    lua.get_field(1, "method");

    let method = if lua.is_string(-1) {
        lua.text(-1).unwrap_or_default()
    } else {
        String::new()
    };

    lua.pop(2);

    let mut reference_of = |field: &str| {
        lua.get_field(1, field);

        if lua.is_function(-1) {
            lua.reference()
        } else {
            lua.pop(1);
            NOREF
        }
    };

    let request = reference_of("request");
    let response = reference_of("response");
    let failed = reference_of("failed");
    let expired = reference_of("expired");
    lua.get_field(1, "required");
    let required = request != NOREF && lua.is_true(-1);
    lua.pop(1);

    if request == NOREF && response == NOREF && failed == NOREF {
        return Err("astral.net.intercept: give a request, response or failed function".into());
    }

    let plugin = unsafe { &mut *host::plugin_of(lua) };

    if required {
        plugin.required_hooks.push(RequiredHook::Request {
            method: method.clone(),
            pattern: pattern.clone(),
        });
    }

    let id = host::next_request();
    plugin.http_hooks.push(crate::host::HttpHook {
        id,
        method,
        pattern,
        request,
        response,
        failed,
        expired,
        required,
    });

    registrations::keep(lua, plugin, Registration::RequestHook(id))
}

pub fn release_held(lua: &mut Lua) -> crate::host::api::Outcome {
    lua.require_permission(Capability::NetDiscord)?;
    let exchange = exchange_argument(lua, 1)?;

    let changes = if lua.is_table(2) {
        lua.to_json(2, 0).filter(Value::is_object)
    } else {
        None
    };

    finish_own_hold(lua, exchange, None, changes);

    Ok(0)
}

pub fn respond_held(lua: &mut Lua) -> crate::host::api::Outcome {
    lua.require_permission(Capability::NetDiscord)?;
    let exchange = exchange_argument(lua, 1)?;

    let Some(value) = lua.to_json(2, 0).filter(Value::is_object) else {
        return Err("astral.net.respond: give a response table".into());
    };

    finish_own_hold(lua, exchange, Some(response_from_json(&value)), None);

    Ok(0)
}

/// Ends the hold of a hook that waited and then failed.
pub fn fail_held(lua: &mut Lua) -> crate::host::api::Outcome {
    let exchange = exchange_argument(lua, 1)?;

    if holds_request(host::plugin_of(lua), exchange) {
        end_hold(
            exchange,
            HoldState {
                failed: true,
                ..HoldState::default()
            },
        );
    }

    Ok(0)
}

const NATIVE_OWNER: &str = "astral";
const MAX_ATTACHMENT_DESCRIPTION: usize = 1024;

fn command_id(plugin: &str, name: &str) -> String {
    let mut hash: u64 = 1_469_598_103_934_665_603;

    for byte in format!("{plugin}/{name}").bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
    }

    ((hash >> 2) | (1 << 60)).to_string()
}

pub(super) fn has_commands() -> bool {
    !NATIVE_COMMANDS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .is_empty()
        || host::plugins()
            .into_iter()
            .any(|plugin| unsafe { (*plugin).running() && !(*plugin).commands.is_empty() })
}

fn is_command_index(method: &str, path: &str) -> bool {
    const SUFFIX: &str = "/application-command-index";

    method == "GET" && path.len() > SUFFIX.len() && path.ends_with(SUFFIX)
}

fn is_message_history(method: &str, path: &str) -> bool {
    place_of(method, path) == Some(Place::Chat)
}

fn refresh_own_messages(request: &HttpRequest, response: &mut HttpResponse) -> bool {
    if place_of(&request.method, &request.path).is_none()
        || response.status != crate::network::status::OK
        || !crate::discord::identity::known()
    {
        return false;
    }

    let Ok(mut messages) = serde_json::from_slice::<Value>(&response.body) else {
        return false;
    };

    if !crate::discord::identity::refresh_own_snapshots(&mut messages) {
        return false;
    }

    response.body = messages.to_string().into_bytes();

    true
}

fn is_current_user(method: &str, host_name: &str, path: &str) -> bool {
    method == "GET" && crate::network::policy::is_current_user_request(host_name, path)
}

fn learn_current_user(request: &HttpRequest, response: &HttpResponse) {
    let host_name = address::host_of(&request.url);

    if !is_current_user(&request.method, &host_name, &request.path)
        || response.status != crate::network::status::OK
    {
        return;
    }

    if let Ok(user) = serde_json::from_slice::<Value>(&response.body) {
        crate::discord::identity::remember_current_user(&user);
    }
}

fn is_interaction(method: &str, path: &str) -> bool {
    method == "POST" && path.ends_with("/interactions")
}

fn inject_commands(body: &mut Vec<u8>) -> bool {
    let Ok(mut index) = serde_json::from_slice::<Value>(body) else {
        return false;
    };

    if !index.is_object() {
        return false;
    }

    if !index.get("applications").is_some_and(Value::is_array) {
        index["applications"] = json!([]);
    }

    if !index
        .get("application_commands")
        .is_some_and(Value::is_array)
    {
        index["application_commands"] = json!([]);
    }

    if let Some(applications) = index["applications"].as_array_mut() {
        applications.push(json!({
            "id": COMMAND_APPLICATION, "name": "astral", "description": "Commands from astral plugins",
            "icon": COMMAND_APPLICATION_ICON, "bot_id": COMMAND_APPLICATION, "flags": "0",
        }));
    }

    for (name, description, options, _) in native_commands() {
        if let Some(commands) = index["application_commands"].as_array_mut() {
            commands.push(json!({
                "id": command_id(NATIVE_OWNER, &name), "application_id": COMMAND_APPLICATION, "version": "1",
                "type": 1, "name": name, "description": description, "options": options,
                "contexts": [0, 1, 2], "integration_types": [0, 1], "dm_permission": true,
            }));
        }
    }

    for plugin in host::plugins() {
        let plugin = unsafe { &*plugin };

        if !plugin.running() {
            continue;
        }

        for command in &plugin.commands {
            if let Some(commands) = index["application_commands"].as_array_mut() {
                commands.push(json!({
                    "id": command_id(plugin.identifier(), &command.name), "application_id": COMMAND_APPLICATION, "version": "1",
                    "type": 1, "name": command.name, "description": command.description, "options": command.options,
                    "contexts": [0, 1, 2], "integration_types": [0, 1], "dm_permission": true,
                }));
            }
        }
    }

    *body = index.to_string().into_bytes();

    true
}

fn find_bytes(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > haystack.len() {
        return None;
    }

    crate::support::bytes::find(&haystack[from..], needle).map(|index| index + from)
}

fn interaction_payload(request: &HttpRequest) -> Option<Value> {
    let content_type = request
        .headers
        .iter()
        .filter(|(name, _)| name == "content-type")
        .map(|(_, value)| value.as_str())
        .next_back()
        .unwrap_or("");

    if !content_type.contains("multipart/form-data") {
        return serde_json::from_slice::<Value>(&request.body)
            .ok()
            .filter(Value::is_object);
    }

    let field = find_bytes(&request.body, b"name=\"payload_json\"", 0)?;
    let start = find_bytes(&request.body, b"\r\n\r\n", field)? + 4;
    let end = find_bytes(&request.body, b"\r\n--", start).unwrap_or(request.body.len());

    serde_json::from_slice::<Value>(&request.body[start..end])
        .ok()
        .filter(Value::is_object)
}

fn push_option_values(lua: &mut Lua, options: &[Value]) {
    lua.create_table(0, 4);

    for option in options {
        let Some(name) = option.get("name").and_then(Value::as_str) else {
            continue;
        };

        lua.push_json(option.get("value").unwrap_or(&Value::Null), 0);
        lua.set_field(-2, name);
    }
}

fn dispatch_gateway(message: &Value) -> bool {
    host::platform_flag(crate::host::platform_call::Call::DispatchGateway {
        message: &message.to_string(),
    })
}

fn remember_pending_interaction(nonce: &str, interaction: &str) {
    if nonce.is_empty() {
        return;
    }

    let mut pending = PENDING_INTERACTIONS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if pending.len() >= 256
        && let Some(oldest) = pending.keys().next().cloned()
    {
        pending.remove(&oldest);
    }

    pending.insert(nonce.to_owned(), interaction.to_owned());
}

fn complete_pending_interaction(request: &HttpRequest) {
    if request.method != "POST" || !request.path.ends_with("/messages") {
        return;
    }

    let Some(nonce) = interaction_payload(request)
        .and_then(|payload| payload.get("nonce")?.as_str().map(str::to_owned))
    else {
        return;
    };

    let interaction = PENDING_INTERACTIONS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remove(&nonce);

    if let Some(interaction) = interaction {
        dispatch_gateway(
            &json!({"op": 0, "t": "INTERACTION_SUCCESS", "s": null, "d": {"id": interaction, "nonce": nonce}}),
        );
    }
}

pub struct Attachment {
    pub name: String,
    pub content_type: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

pub enum CommandReply {
    Silent,
    Local(Value),
    Send {
        message: Value,
        attachments: Vec<Attachment>,
    },
}

pub struct CommandContext {
    pub channel_id: String,
    pub guild_id: Option<String>,
}

pub type NativeExecute = fn(&Value, &CommandContext) -> CommandReply;

pub struct NativeCommand {
    pub name: &'static str,
    pub description: &'static str,
    pub options: Value,
    pub execute: NativeExecute,
}

static NATIVE_COMMANDS: std::sync::RwLock<Vec<NativeCommand>> = std::sync::RwLock::new(Vec::new());

pub fn register_native(command: NativeCommand) {
    let mut commands = NATIVE_COMMANDS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    commands.retain(|existing| existing.name != command.name);
    commands.push(command);
}

fn native_commands() -> Vec<(String, String, Value, NativeExecute)> {
    NATIVE_COMMANDS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .map(|command| {
            (
                command.name.to_owned(),
                command.description.to_owned(),
                command.options.clone(),
                command.execute,
            )
        })
        .collect()
}

fn option_values(options: &Value) -> Value {
    let values: serde_json::Map<String, Value> = options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|option| {
            Some((
                option.get("name")?.as_str()?.to_owned(),
                option.get("value").cloned().unwrap_or(Value::Null),
            ))
        })
        .collect();

    Value::Object(values)
}

const MAX_COMMAND_FILES: usize = 10;

fn attachment_data(file: &Value) -> Option<Vec<u8>> {
    if let Some(encoded) = file.get("data_base64").and_then(Value::as_str) {
        return crate::host::install::decode_base64(encoded);
    }

    file.get("data")
        .and_then(Value::as_str)
        .map(|data| data.as_bytes().to_vec())
}

fn command_attachment(file: &Value) -> Option<Attachment> {
    let data = attachment_data(file)?;

    Some(Attachment {
        name: file
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("file.png")
            .to_owned(),
        content_type: file
            .get("content_type")
            .and_then(Value::as_str)
            .unwrap_or("image/png")
            .to_owned(),
        description: file
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned),
        data,
    })
}

fn lua_reply(reply: Option<Value>) -> CommandReply {
    let Some(mut reply) = reply else {
        return CommandReply::Silent;
    };

    if reply.is_string() {
        reply = json!({"content": reply});
    }

    let Some(mut message) = reply.get("send").filter(|send| send.is_object()).cloned() else {
        return CommandReply::Local(reply);
    };

    let object = message.as_object_mut();
    let single = object
        .as_ref()
        .and_then(|object| object.get("file"))
        .cloned();
    let listed = object.and_then(|object| {
        object.remove("file");
        object.remove("files")
    });

    let files: Vec<Value> = match listed {
        Some(Value::Array(files)) => files,
        _ => single.into_iter().collect(),
    };

    let attachments = files
        .iter()
        .take(MAX_COMMAND_FILES)
        .filter_map(command_attachment)
        .collect();

    CommandReply::Send {
        message,
        attachments,
    }
}

pub fn run_command(name: &str, options: &Value, context: &CommandContext) -> Option<CommandReply> {
    match run_plugin_command(name, &json!({ "options": options }), context) {
        Outcome::Replied(reply) => Some(reply),
        Outcome::Unknown | Outcome::Failed => None,
    }
}

enum Outcome {
    Unknown,
    Failed,
    Replied(CommandReply),
}

enum Called {
    Unknown,
    Failed,
    Refused(String),
    Returned(Option<Value>),
}

const AUTOCOMPLETE_INTERACTION: i64 = 4;
const MAX_CHOICES: usize = 25;
const MAX_CHOICE_TEXT: usize = 100;

fn focused_option(options: &Value) -> Option<(String, Value)> {
    options.as_array()?.iter().find_map(|option| {
        if option.get("focused").and_then(Value::as_bool) == Some(true) {
            let name = option.get("name")?.as_str()?.to_owned();
            return Some((name, option.get("value").cloned().unwrap_or(Value::Null)));
        }

        focused_option(option.get("options").unwrap_or(&Value::Null))
    })
}

fn completer(name: &str, data: &Value, option: &str) -> Option<(*mut Plugin, c_int)> {
    let path = chosen(&data["options"]).path;

    let of_command = |(plugin, command): (*mut Plugin, &Command)| {
        command
            .completer(&path, option)
            .map(|reference| (plugin, reference))
    };

    match picked_command(name, data) {
        Some(picked) => of_command(picked),
        None => commands_named(name).find_map(of_command),
    }
}

pub fn choices(returned: &Value) -> Value {
    let entries = returned.as_array().cloned().unwrap_or_default();
    let choices: Vec<Value> = entries
        .iter()
        .filter_map(|entry| match entry {
            Value::String(text) => {
                Some(json!({ "name": clip_choice(text), "value": clip_choice(text) }))
            }
            Value::Number(_) => Some(json!({ "name": entry.to_string(), "value": entry })),
            Value::Object(fields) => {
                let value = fields.get("value")?;
                let name = fields
                    .get("name")
                    .and_then(Value::as_str)
                    .map_or_else(|| value.to_string(), str::to_owned);
                Some(json!({ "name": clip_choice(&name), "value": value }))
            }
            _ => None,
        })
        .take(MAX_CHOICES)
        .collect();

    Value::Array(choices)
}

fn clip_choice(text: &str) -> String {
    text.chars().take(MAX_CHOICE_TEXT).collect()
}

fn answer_autocomplete(name: &str, data: &Value, context: &CommandContext, payload: &Value) {
    let Some((option, typed)) = focused_option(data.get("options").unwrap_or(&Value::Null)) else {
        return;
    };

    let Some((plugin, reference)) = completer(name, data, &option) else {
        return;
    };

    let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
        return;
    };

    let top = lua.top();
    lua.push_reference(reference);
    lua.push_json(&typed, 0);
    lua.create_table(0, 2);
    lua.set_text("channel_id", &context.channel_id);

    if let Some(guild) = &context.guild_id {
        lua.set_text("guild_id", guild);
    }

    if !host::call(plugin, 2, 1, "command autocomplete") {
        lua.set_top(top);
        return;
    }

    let returned = lua.to_json(-1, 0).unwrap_or(Value::Null);
    lua.set_top(top);

    let nonce = payload
        .get("nonce")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if host::platform_has(crate::host::platform_call::Method::DispatchGateway) {
        dispatch_gateway(&json!({
            "op": 0,
            "t": "APPLICATION_COMMAND_AUTOCOMPLETE_RESPONSE",
            "s": null,
            "d": { "choices": choices(&returned), "nonce": nonce },
        }));
    }
}

fn owned_reply(name: &str, data: &Value, reply: Option<Value>) -> CommandReply {
    let mut reply = lua_reply(reply);

    if let CommandReply::Local(message) = &mut reply
        && let Some((plugin, _)) = running_command_owner(name, data)
    {
        controls::claim_message(unsafe { (*plugin).identifier() }, message, EPHEMERAL);
    }

    reply
}

fn run_plugin_command(name: &str, data: &Value, context: &CommandContext) -> Outcome {
    match call_plugin_command(name, data, context, core::ptr::null_mut()) {
        Called::Unknown => Outcome::Unknown,
        Called::Failed => Outcome::Failed,
        Called::Refused(option) => Outcome::Replied(CommandReply::Local(
            json!({ "content": tr_with("ASTRAL_COMMAND_REFUSED", &[("option", option)]) }),
        )),
        Called::Returned(reply) => Outcome::Replied(owned_reply(name, data, reply)),
    }
}

fn command_owner(name: &str, data: &Value) -> Option<(*mut Plugin, &'static Command)> {
    running_command_owner(name, data).or_else(|| {
        (host::activate_for_command(name) > 0)
            .then(|| running_command_owner(name, data))
            .flatten()
    })
}

fn commands_named(name: &str) -> impl Iterator<Item = (*mut Plugin, &'static Command)> {
    host::plugins()
        .into_iter()
        .filter(|plugin| unsafe { (**plugin).running() })
        .filter_map(move |plugin| {
            unsafe { &*plugin }
                .commands
                .iter()
                .find(|command| command.name == name)
                .map(|command| (plugin, command))
        })
}

fn picked(owner: &str, name: &str, data: &Value) -> bool {
    data.get("id").and_then(Value::as_str) == Some(&command_id(owner, name))
}

/// The command with exactly the id Discord sent, as two plugins may share a name.
fn picked_command(name: &str, data: &Value) -> Option<(*mut Plugin, &'static Command)> {
    commands_named(name).find(|(plugin, _)| picked(unsafe { (**plugin).identifier() }, name, data))
}

fn running_command_owner(name: &str, data: &Value) -> Option<(*mut Plugin, &'static Command)> {
    picked_command(name, data).or_else(|| commands_named(name).next())
}

fn call_plugin_command(
    name: &str,
    data: &Value,
    context: &CommandContext,
    caller: *mut Plugin,
) -> Called {
    let Some((plugin, command)) = command_owner(name, data) else {
        return Called::Unknown;
    };

    if plugin == caller {
        return Called::Unknown;
    }

    let chosen = chosen(&data["options"]);

    let Some(reference) = command.action(&chosen.path) else {
        return Called::Unknown;
    };

    if let Some(option) = command.refused(&chosen) {
        return Called::Refused(option.to_owned());
    }

    let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
        return Called::Unknown;
    };

    let top = lua.top();
    lua.push_reference(reference);
    push_option_values(&mut lua, &with_files(chosen.values, &data["attachments"]));
    lua.create_table(0, 3);

    if !chosen.path.is_empty() {
        lua.set_text("subcommand", &chosen.path);
    }

    lua.set_text("channel_id", &context.channel_id);

    if let Some(guild) = &context.guild_id {
        lua.set_text("guild_id", guild);
    }

    if !host::call(plugin, 2, 1, "command") {
        lua.set_top(top);
        host::callback_failed(plugin);
        return Called::Failed;
    }

    let reply = if lua.kind(-1) != lua::Type::Nil {
        lua.to_json(-1, 0)
    } else {
        None
    };

    lua.set_top(top);

    Called::Returned(reply)
}

pub fn execute_for(
    caller: *mut Plugin,
    name: &str,
    options: &Value,
    context: &CommandContext,
) -> Result<Option<Value>, String> {
    let (command, options) = under_subcommands(name, options);

    match call_plugin_command(command, &json!({ "options": options }), context, caller) {
        Called::Returned(reply) => Ok(reply),
        Called::Failed => Err(format!("astral.commands.execute: /{name} failed")),
        Called::Refused(option) => Err(format!(
            "astral.commands.execute: /{name} doesn't accept that {option}"
        )),
        Called::Unknown => Err(format!(
            "astral.commands.execute: no other plugin registered /{name}"
        )),
    }
}

pub fn command_list() -> Value {
    let mut listed = Vec::new();

    for plugin in host::plugins() {
        let plugin = unsafe { &*plugin };

        if !plugin.running() {
            continue;
        }

        for command in &plugin.commands {
            listed.push(json!({
                "name": command.name, "description": command.description,
                "options": command.options, "plugin": plugin.identifier(),
            }));
        }
    }

    for (name, description, identifier) in host::dormant_commands() {
        listed.push(json!({
            "name": name, "description": description,
            "options": [], "plugin": identifier,
        }));
    }

    Value::Array(listed)
}

pub fn started_command(name: &str) -> Option<Value> {
    let _held = host::lock();
    command_owner(name, &Value::Null)?;

    command_list()
        .as_array()?
        .iter()
        .find(|command| command["name"] == name)
        .cloned()
}

pub fn post_message(channel: &str, message: &Value) -> bool {
    let options = json!({
        "method": "POST",
        "path": format!("/channels/{channel}/messages"),
        "body": message.to_string(),
    });

    !matches!(
        host::platform(crate::host::platform_call::Call::DiscordRequest {
            request: 0,
            options: &options,
        }),
        host::Platform::Threw | host::Platform::Missing
    )
}

fn attachment_payload(index: usize, attachment: &Attachment) -> Value {
    let mut payload = json!({"id": index, "filename": attachment.name});

    if let Some(description) = &attachment.description {
        payload["description"] = json!(
            description
                .chars()
                .take(MAX_ATTACHMENT_DESCRIPTION)
                .collect::<String>()
        );
    }

    payload
}

fn multipart_message(payload: &Value, attachments: &[Attachment]) -> (Vec<u8>, String) {
    let boundary = format!(
        "astral{}",
        std::time::Instant::now().elapsed().as_nanos() ^ u128::from(host::next_request())
    );
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n{payload}\r\n"
    )
    .into_bytes();

    for (index, attachment) in attachments.iter().enumerate() {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[{index}]\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                attachment.name, attachment.content_type
            )
            .as_bytes(),
        );
        body.extend_from_slice(&attachment.data);
        body.extend_from_slice(b"\r\n");
    }

    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    (body, boundary)
}

fn send_from_interaction(
    request: &mut HttpRequest,
    channel: &str,
    nonce: &str,
    mut message: Value,
    attachments: &[Attachment],
) {
    if !nonce.is_empty() {
        message["nonce"] = json!(nonce);
    }

    request.method = "POST".into();
    request.url = format!("https://discord.com/api/v9/channels/{channel}/messages");
    request.path = address::path_of(&request.url);
    let mut headers: Vec<(String, String)> = request
        .headers
        .iter()
        .filter(|(header, _)| header != "content-type" && header != "content-length")
        .cloned()
        .collect();

    if attachments.is_empty() {
        request.body = message.to_string().into_bytes();
        headers.push(("content-type".into(), "application/json".into()));
    } else {
        message["attachments"] = Value::Array(
            attachments
                .iter()
                .enumerate()
                .map(|(index, attachment)| attachment_payload(index, attachment))
                .collect(),
        );
        let (body, boundary) = multipart_message(&message, attachments);
        request.body = body;
        headers.push((
            "content-type".into(),
            format!("multipart/form-data; boundary={boundary}"),
        ));
    }

    request.headers = headers;
}

fn interaction_id() -> String {
    command_id("interaction", &host::next_request().to_string())
}

fn accepted() -> HttpDecision {
    HttpDecision {
        changed: false,
        response: Some(HttpResponse {
            status: 204,
            headers: Vec::new(),
            body: Vec::new(),
        }),
    }
}

fn announce(kind: &str, data: &Value) {
    dispatch_gateway(&json!({ "op": 0, "t": kind, "s": null, "d": data }));
}

fn open_form(channel: &str, ids: &Value, form: &Value) {
    let application = json!({
        "id": COMMAND_APPLICATION, "name": "astral", "icon": COMMAND_APPLICATION_ICON,
        "bot": { "id": COMMAND_APPLICATION, "username": "astral", "discriminator": "0", "avatar": null, "bot": true },
    });

    announce(
        "INTERACTION_MODAL_CREATE",
        &json!({
            "id": ids["id"], "nonce": ids["nonce"], "channel_id": channel, "application": application,
            "custom_id": form["custom_id"], "title": form["title"], "components": form["components"],
        }),
    );
}

fn edit_used(owner: &str, payload: &Value, mut fields: Value) {
    let text = |name: &str| payload[name].as_str().unwrap_or_default();
    let (channel, message) = (text("channel_id"), text("message_id"));
    controls::claim_edit(owner, channel, message, &mut fields);

    for name in ["channel_id", "guild_id"] {
        if !payload[name].is_null() {
            fields[name] = payload[name].clone();
        }
    }

    announce("MESSAGE_UPDATE", &fields);
}

fn answer_control(payload: &Value) {
    let ids = json!({ "id": interaction_id(), "nonce": payload["nonce"] });
    let used = controls::used(payload);
    let answer = used
        .as_ref()
        .and_then(|used| Some((used.owner(), used.answer()?)));
    announce("INTERACTION_CREATE", &ids);

    let Some((owner, answer)) = answer else {
        let mut failure = ids;
        failure["reason_code"] = json!(NO_ANSWER);
        announce("INTERACTION_FAILURE", &failure);
        return;
    };

    let channel = payload["channel_id"].as_str().unwrap_or_default();

    if let Answer::Form(form) = &answer {
        open_form(channel, &ids, form);
        return;
    }

    announce("INTERACTION_SUCCESS", &ids);

    match answer {
        Answer::Edit(fields) => edit_used(owner, payload, fields),
        Answer::Message(message) => {
            crate::host::ui::send_local_message_json(channel, &message, |message| {
                host::platform_flag(crate::host::platform_call::Call::DispatchGateway { message })
            });
        }
        Answer::Form(_) | Answer::Nothing => {}
    }
}

fn handle_interaction(request: &mut HttpRequest) -> Option<HttpDecision> {
    let payload = interaction_payload(request)?;

    if payload.get("application_id").and_then(Value::as_str) != Some(COMMAND_APPLICATION) {
        return None;
    }

    if matches!(payload["type"].as_u64(), Some(CONTROL | FORM)) {
        answer_control(&payload);

        return Some(accepted());
    }

    let data = payload.get("data").cloned().unwrap_or_else(|| json!({}));
    let name = data
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let context = CommandContext {
        channel_id: payload
            .get("channel_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        guild_id: payload
            .get("guild_id")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };

    if payload.get("type").and_then(Value::as_i64) == Some(AUTOCOMPLETE_INTERACTION) {
        answer_autocomplete(&name, &data, &context, &payload);

        return Some(accepted());
    }

    let channel = context.channel_id.clone();

    let mut decision = accepted();

    let native = native_commands()
        .into_iter()
        .find(|(command, ..)| *command == name)
        .filter(|_| picked(NATIVE_OWNER, &name, &data) || picked_command(&name, &data).is_none())
        .map(|(.., execute)| execute);

    let reply = match native {
        Some(execute) => {
            let options = option_values(data.get("options").unwrap_or(&Value::Null));
            host::while_unlocked(|| execute(&options, &context))
        }
        None => match run_plugin_command(&name, &data, &context) {
            Outcome::Replied(reply) => reply,
            Outcome::Unknown | Outcome::Failed => return Some(decision),
        },
    };

    let nonce = payload
        .get("nonce")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let interaction = interaction_id();
    let snowflake = crate::host::ui::snowflake_text(&channel);
    let sends = matches!(reply, CommandReply::Send { .. }) && snowflake;

    if host::platform_has(crate::host::platform_call::Method::DispatchGateway) {
        dispatch_gateway(
            &json!({"op": 0, "t": "INTERACTION_CREATE", "s": null, "d": {"id": interaction, "nonce": nonce}}),
        );

        if !sends || nonce.is_empty() {
            dispatch_gateway(
                &json!({"op": 0, "t": "INTERACTION_SUCCESS", "s": null, "d": {"id": interaction, "nonce": nonce}}),
            );
        }
    }

    if (matches!(reply, CommandReply::Silent) || sends) && !nonce.is_empty() {
        dispatch_gateway(
            &json!({"op": 0, "t": "MESSAGE_DELETE", "s": null, "d": {"id": nonce, "channel_id": channel}}),
        );
    }

    let local = match reply {
        CommandReply::Silent => return Some(decision),
        CommandReply::Send {
            message,
            attachments,
        } if sends => {
            remember_pending_interaction(&nonce, &interaction);
            send_from_interaction(request, &channel, &nonce, message, &attachments);
            decision.response = None;
            decision.changed = true;
            return Some(decision);
        }
        CommandReply::Send { message, .. } => message,
        CommandReply::Local(local) => local,
    };

    if local.is_object() && snowflake {
        let mut local = local;
        local["nonce"] = json!(nonce);
        local["type"] = json!(20);
        local["application_id"] = json!(COMMAND_APPLICATION);
        let current = host::host().current_user_id.clone();
        let mut user = json!({"id": current});

        if !current.is_empty()
            && let Some(cached) =
                crate::discord::cache::user(&current).filter(|user| user.is_object())
        {
            user = Value::clone(&cached);
        }

        local["interaction_metadata"] =
            json!({"id": interaction, "type": 2, "name": name, "user": user});
        crate::host::ui::send_local_message_json(&channel, &local, |message| {
            host::platform_flag(crate::host::platform_call::Call::DispatchGateway { message })
        });
    }

    Some(decision)
}

fn gif_results(method: &str, path: &str) -> bool {
    if method != "GET" {
        return false;
    }

    let mut parts = path.split('/');

    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(""), Some("api"), Some(version), Some("gifs"), Some("search" | "trending-gifs" | "favorites"), None)
            if version.strip_prefix('v').is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
    )
}

fn cache_gif_results(request: &HttpRequest, response: &HttpResponse) {
    if response.status == crate::network::status::OK && gif_results(&request.method, &request.path)
    {
        crate::wire::insert::remember_gif_results(&response.body);
    }
}

pub fn wants_http(method: &str, host_name: &str, path: &str) -> bool {
    if !crate::network::policy::is_discord_host(host_name) {
        return false;
    }

    crate::wire::insert::note_profile_request(method, path);

    if gif_results(method, path)
        || is_current_user(method, host_name, path)
        || (place_of(method, path).is_some()
            && (crate::discord::identity::known() || super::message_layers::reads_history()))
    {
        return true;
    }

    let _held = host::lock();

    if (is_command_index(method, path) && has_commands()) || is_interaction(method, path) {
        return true;
    }

    if required_hooks::wants(method, path) {
        return true;
    }

    host::plugins().into_iter().any(|plugin| unsafe {
        (*plugin).running()
            && (*plugin)
                .http_hooks
                .iter()
                .any(|hook| hook_matches(hook, method, path))
    })
}

fn note_skipped_hooks(answerer: &str, request: &HttpRequest) {
    for plugin in host::plugins() {
        if unsafe { (*plugin).identifier() } == answerer || !unsafe { (*plugin).running() } {
            continue;
        }

        let skipped = unsafe { &(*plugin).http_hooks }.iter().find(|hook| {
            hook.request != NOREF && hook_matches(hook, &request.method, &request.path)
        });

        if let Some(hook) = skipped {
            let method = if hook.method.is_empty() {
                "*"
            } else {
                hook.method.as_str()
            };

            let target = format!("net.intercept {method} {}", hook.pattern);
            crate::host::conflicts::record(answerer, unsafe { (*plugin).identifier() }, &target);
        }
    }
}

enum Asked {
    Nothing,
    Changed,
    Failed,
    Answered(HttpResponse),
}

fn next_request_plugin(asked: &BTreeSet<String>, path: &str) -> Option<*mut Plugin> {
    host::plugins().into_iter().find(|plugin| {
        if !runs_for(*plugin, path) {
            return false;
        }

        let plugin = unsafe { &**plugin };

        plugin.running()
            && !asked.contains(plugin.identifier())
            && plugin.http_hooks.iter().any(|hook| hook.request != NOREF)
    })
}

fn request_hooks(plugin: *mut Plugin) -> Vec<u64> {
    unsafe { &(*plugin).http_hooks }
        .iter()
        .filter(|hook| hook.request != NOREF)
        .map(|hook| hook.id)
        .collect()
}

fn request_hook_lives(plugin: *mut Plugin, hook: u64) -> bool {
    host::plugins().contains(&plugin)
        && unsafe { &*plugin }.running()
        && unsafe { &(*plugin).http_hooks }
            .iter()
            .any(|registered| registered.id == hook)
}

#[derive(Clone, Copy)]
struct RequestHook {
    request: c_int,
    expired: c_int,
    required: bool,
}

fn matching_request_hook(
    plugin: *mut Plugin,
    id: u64,
    request: &HttpRequest,
) -> Option<RequestHook> {
    unsafe { &(*plugin).http_hooks }
        .iter()
        .find(|hook| hook.id == id)
        .filter(|hook| hook_matches(hook, &request.method, &request.path))
        .map(|hook| RequestHook {
            request: hook.request,
            expired: hook.expired,
            required: hook.required,
        })
}

struct Returned {
    changes: Option<Value>,
    held: bool,
}

/// What the addon wants done with `request`, or nothing when its function failed.
fn call_request_hook(
    plugin: *mut Plugin,
    reference: c_int,
    request: &HttpRequest,
    ended: Option<&str>,
) -> Option<Returned> {
    let mut lua = Lua::of_plugin(unsafe { &*plugin })?;
    lua.push_reference(reference);
    push_request(&mut lua, request);

    let (arguments, stage) = match ended {
        Some(reason) => {
            lua.push_str(reason);
            (2, "net.intercept expired")
        }
        None => (1, "net.intercept request"),
    };

    if !host::call(plugin, arguments, 1, stage) {
        return None;
    }

    let held = lua.kind(-1) == lua::Type::String && lua.bytes(-1) == Some(HOLD_REQUEST.as_bytes());

    let changes = if lua.is_table(-1) {
        lua.to_json(-1, 0).filter(Value::is_object)
    } else {
        None
    };

    lua.pop(1);

    Some(Returned { changes, held })
}

fn ask_request_hook(plugin: *mut Plugin, id: u64, request: &mut HttpRequest) -> Asked {
    let Some(hook) = matching_request_hook(plugin, id, request) else {
        return Asked::Nothing;
    };

    if Lua::of_plugin(unsafe { &*plugin }).is_none() {
        return Asked::Failed;
    }

    let identifier = unsafe { (*plugin).identifier() }.to_owned();
    let mut returned = call_request_hook(plugin, hook.request, request, None);
    let mut response = None;

    while returned.as_ref().is_some_and(|returned| returned.held) {
        let pending = start_hold(request.id, plugin as usize);
        let answer = wait_for_answer(request.id, &pending, None);
        response = answer.response;

        if answer.failed {
            if request_hook_lives(plugin, id) {
                host::hook_failed(plugin, hook.required);
            }

            return Asked::Failed;
        }

        returned = if answer.expired && hook.expired != NOREF && request_hook_lives(plugin, id) {
            call_request_hook(plugin, hook.expired, request, Some(HOLD_TIMED_OUT))
        } else {
            Some(Returned {
                changes: answer.changes,
                held: false,
            })
        };
    }

    let Some(Returned { changes, .. }) = returned else {
        host::hook_failed(plugin, hook.required);
        return Asked::Failed;
    };

    let answered = changes
        .as_ref()
        .filter(|changes| changes.get("status").is_some())
        .map(response_from_json);

    if let Some(response) = response.or(answered) {
        note_skipped_hooks(&identifier, request);
        cache_gif_results(request, &response);
        return Asked::Answered(response);
    }

    let Some(changes) = changes else {
        return Asked::Nothing;
    };

    apply_request_changes(request, &changes);
    Asked::Changed
}

fn start_hold(exchange: u64, owner: usize) -> Arc<Hold> {
    let pending = Arc::new(Hold {
        owner,
        state: Mutex::new(HoldState::default()),
        ready: Condvar::new(),
    });
    holds().insert(exchange, pending.clone());

    pending
}

struct HoldAnswer {
    changes: Option<Value>,
    response: Option<HttpResponse>,
    failed: bool,
    expired: bool,
}

fn wait_for_answer(exchange: u64, pending: &Hold, unanswered: Option<HttpResponse>) -> HoldAnswer {
    host::while_unlocked(|| {
        let expired = !pending.wait() && finish_hold(exchange, unanswered, None);

        let mut state = pending
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        HoldAnswer {
            changes: state.changes.take(),
            response: state.response.take(),
            failed: state.failed,
            expired,
        }
    })
}

/// Holds a request that a broken plugin had to see until the user decides whether it may go out.
fn keep_unprotected(request: &HttpRequest, waived: &mut BTreeSet<String>) -> Option<HttpResponse> {
    let is_oversized = request.body.len() > MAXIMUM_HTTP_BODY;

    while let Some(plugin) =
        required_hooks::broken(&request.method, &request.path, is_oversized, waived)
    {
        waived.insert(plugin.identifier().to_owned());
        let exchange = host::next_request();
        let pending = start_hold(exchange, 0);
        required_hooks::ask(plugin, exchange);
        let response = wait_for_answer(exchange, &pending, Some(required_hooks::unsent())).response;

        if response.is_some() {
            return response;
        }
    }

    None
}

pub fn intercept_request(request: &mut HttpRequest) -> HttpDecision {
    let mut decision = HttpDecision::default();
    request.id = host::next_request();
    let _held = host::lock();

    if request.body.len() > MAXIMUM_HTTP_BODY {
        if !shielded(&request.method, &request.path, &[]) {
            decision.response = keep_unprotected(request, &mut BTreeSet::new());
        }

        return decision;
    }

    if is_interaction(&request.method, &request.path)
        && let Some(handled) = handle_interaction(request)
    {
        return handled;
    }

    if shielded(&request.method, &request.path, &request.body) {
        return decision;
    }

    let mut waived = BTreeSet::new();
    decision.response = keep_unprotected(request, &mut waived);

    if decision.response.is_some() {
        return decision;
    }

    let page = may_leave_messages_out(request)
        .then(|| super::history_pages::asked_for(request))
        .flatten();
    let mut asked = BTreeSet::new();

    while let Some(plugin) = next_request_plugin(&asked, &request.path) {
        asked.insert(unsafe { (*plugin).identifier() }.to_owned());

        for hook in request_hooks(plugin) {
            if !request_hook_lives(plugin, hook) {
                break;
            }

            match ask_request_hook(plugin, hook, request) {
                Asked::Nothing => {}
                Asked::Changed => decision.changed = true,
                Asked::Failed => {
                    decision.response = keep_unprotected(request, &mut waived);

                    if decision.response.is_some() {
                        return decision;
                    }

                    break;
                }
                Asked::Answered(response) => {
                    decision.response = Some(response);
                    return decision;
                }
            }
        }
    }

    if let Some(page) = page.filter(|_| is_message_history(&request.method, &request.path)) {
        decision.changed |= super::history_pages::widen(request, page);
    }

    decision
}

/// Whether an addon reads this page of messages and so may take some out.
fn may_leave_messages_out(request: &HttpRequest) -> bool {
    is_message_history(&request.method, &request.path)
        && host::hooks::running_plugins()
            .into_iter()
            .filter(|plugin| runs_for(*plugin, &request.path))
            .flat_map(|plugin| unsafe { &(*plugin).http_hooks })
            .any(|hook| {
                hook.response != NOREF && hook_matches(hook, &request.method, &request.path)
            })
}

fn has_response_hook(method: &str, path: &str) -> bool {
    host::plugins()
        .into_iter()
        .filter(|plugin| runs_for(*plugin, path))
        .flat_map(|plugin| unsafe { &(*plugin).http_hooks })
        .any(|hook| {
            (hook.response != NOREF || hook.failed != NOREF) && hook_matches(hook, method, path)
        })
}

/// Whether `intercept_response` has anything to do with the answer to `request`.
pub fn reads_response(request: &HttpRequest) -> bool {
    let (method, path) = (request.method.as_str(), request.path.as_str());

    if super::history_pages::waits(request.id)
        || gif_results(method, path)
        || is_current_user(method, &address::host_of(&request.url), path)
        || place_of(method, path).is_some()
        || (method == "POST" && path.ends_with("/messages"))
    {
        return true;
    }

    let _held = host::lock();

    (is_command_index(method, path) && has_commands())
        || (!shielded(method, path, &request.body) && has_response_hook(method, path))
}

/// Tells addons that Discord never answered `request`.
pub fn request_failed(request: &HttpRequest, reason: &str) {
    super::history_pages::take(request.id);
    let _held = host::lock();

    if shielded(&request.method, &request.path, &request.body) {
        return;
    }

    for plugin in host::plugins() {
        if !runs_for(plugin, &request.path) {
            continue;
        }

        let hooks: Vec<c_int> = unsafe { &(*plugin).http_hooks }
            .iter()
            .filter(|hook| {
                hook.failed != NOREF && hook_matches(hook, &request.method, &request.path)
            })
            .map(|hook| hook.failed)
            .collect();

        for failed in hooks {
            if !unsafe { (*plugin).running() } {
                break;
            }

            let Some(mut lua) = Lua::of_plugin(unsafe { &*plugin }) else {
                break;
            };

            lua.push_reference(failed);
            push_request(&mut lua, request);
            lua.push_str(reason);

            if !host::call(plugin, 2, 0, "net.intercept failed") {
                host::callback_failed(plugin);
                break;
            }
        }
    }
}

fn response_hooks(plugin: *mut Plugin, request: &HttpRequest) -> Vec<u64> {
    if !host::plugins().contains(&plugin) {
        return Vec::new();
    }

    unsafe { &(*plugin).http_hooks }
        .iter()
        .filter(|hook| hook.response != NOREF && hook_matches(hook, &request.method, &request.path))
        .map(|hook| hook.id)
        .collect()
}

fn next_response_plugin(asked: &BTreeSet<String>, request: &HttpRequest) -> Option<*mut Plugin> {
    host::plugins().into_iter().find(|plugin| {
        let asking = unsafe { &**plugin };

        asking.running()
            && !asked.contains(asking.identifier())
            && runs_for(*plugin, &request.path)
            && !response_hooks(*plugin, request).is_empty()
    })
}

/// Whether the hook changed the answer, or nothing when it failed.
fn ask_response_hook(
    plugin: *mut Plugin,
    id: u64,
    request: &HttpRequest,
    response: &mut HttpResponse,
    shared: &mut SharedAnswer,
) -> Option<bool> {
    let reference = unsafe { &(*plugin).http_hooks }
        .iter()
        .find(|hook| hook.id == id)?
        .response;
    let mut lua = Lua::of_plugin(unsafe { &*plugin })?;

    lua.create_table(0, 3);
    lua.push_integer(response.status);
    lua.set_field(-2, "status");
    push_headers(&mut lua, &response.headers);
    lua.set_field(-2, "headers");
    shared_answer::push_parts(&mut lua, unsafe { &*plugin }, shared);
    let shown = lua.top();
    lua.push_reference(reference);
    push_request(&mut lua, request);
    lua.push_value(shown);

    if !shared_answer::while_asked(shared, || {
        host::call(plugin, 2, 1, "net.intercept response")
    }) {
        lua.pop(1);
        host::callback_failed(plugin);
        return None;
    }

    let has_new_json = shared_answer::take_changes(&mut lua, shown, shared);

    let answer = if lua.is_table(-1) {
        lua.to_json(-1, 0).filter(Value::is_object)
    } else {
        None
    };

    lua.pop(2);

    let Some(value) = answer else {
        return Some(has_new_json);
    };

    if let Some(status) = value
        .get("status")
        .and_then(Value::as_i64)
        .filter(|status| (100..=599).contains(status))
    {
        response.status = status;
    }

    if let Some(headers) = value.get("headers").filter(|headers| headers.is_object()) {
        response.headers = headers_from_json(headers, &response.headers);
    }

    if let Some(body) = changed_body(&value).filter(|body| !shared.has_text(body)) {
        shared.set_body(body);
    }

    Some(true)
}

pub fn intercept_response(request: &HttpRequest, response: &mut HttpResponse) -> bool {
    let page = super::history_pages::take(request.id);

    if response.body.len() > MAXIMUM_HTTP_BODY {
        return false;
    }

    cache_gif_results(request, response);
    let _held = host::lock();
    complete_pending_interaction(request);
    learn_current_user(request, response);
    let mut changed = refresh_own_messages(request, response);

    if is_command_index(&request.method, &request.path)
        && response.status == crate::network::status::OK
        && has_commands()
    {
        changed = inject_commands(&mut response.body);
    }

    if shielded(&request.method, &request.path, &request.body) {
        return changed;
    }

    let received = page.map_or(0, |_| super::history_pages::count(&response.body));

    let mut asked = BTreeSet::new();
    let mut shared = SharedAnswer::new(core::mem::take(&mut response.body));

    while let Some(plugin) = next_response_plugin(&asked, request) {
        asked.insert(unsafe { (*plugin).identifier() }.to_owned());
        host::give_way();

        for hook in response_hooks(plugin, request) {
            if !request_hook_lives(plugin, hook) {
                break;
            }

            match ask_response_hook(plugin, hook, request, response, &mut shared) {
                Some(is_changed) => changed |= is_changed,
                None => break,
            }
        }
    }

    host::give_way();
    response.body = shared.into_body();

    if let Some(page) = page.filter(|_| response.status == crate::network::status::OK) {
        changed |= super::history_pages::trim(page, received, response);
    }

    draw_layers(request, response) || changed
}

fn draw_layers(request: &HttpRequest, response: &mut HttpResponse) -> bool {
    if place_of(&request.method, &request.path).is_none()
        || response.status != crate::network::status::OK
    {
        return false;
    }

    super::threads::observe_history(&response.body);

    let Some(body) = super::message_layers::on_history(&response.body) else {
        return false;
    };

    response.body = body;

    true
}

use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use std::time::Duration;

use serde_json::{Value, json};

use crate::settings::pages::HostCall;
use crate::settings::store::{AstralSettingsHandle, store};
use crate::support::host_callback::AstralCallback;

const PAIRING_CODE_LENGTH: usize = 8;

const PORT: u16 = 9324;
const RELISTEN_DELAY: Duration = Duration::from_millis(500);
const MAX_ASSET_BYTES: usize = 384 << 10;
const ASSET_EXTENSIONS: [&str; 8] = ["wgsl", "mp3", "m4a", "wav", "caf", "aac", "png", "webp"];

const PACK_FOLDERS: [&str; 6] = [
    "bundles",
    "emoji-packs",
    "font-packs",
    "icon-packs",
    "shaders",
    "sound-packs",
];

const MAX_LOG: usize = 500;
const MAX_REQUEST: usize = 4 << 20;
const PAIRING_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

struct Hooks {
    host: Option<HostCall>,
    settings: usize,
    version: String,
    state_directory: String,
}

static HOOKS: RwLock<Hooks> = RwLock::new(Hooks {
    host: None,
    settings: 0,
    version: String::new(),
    state_directory: String::new(),
});

static LOG: Mutex<(VecDeque<Value>, u64)> = Mutex::new((VecDeque::new(), 0));
static STARTED: Once = Once::new();
static IN_PLACE: AtomicBool = AtomicBool::new(false);
static PAIRING: OnceLock<String> = OnceLock::new();

pub struct Request {
    pub method: String,
    pub route: String,
    pub query: BTreeMap<String, String>,
    pub body: String,
    pub json: Value,
}

pub struct Response {
    pub status: u16,
    pub body: Value,
}

fn response(status: u16, body: Value) -> Response {
    Response { status, body }
}

fn error(status: u16, message: &str) -> Response {
    response(status, json!({"error": message}))
}

fn hooks<T>(read: impl FnOnce(&Hooks) -> T) -> T {
    read(
        &HOOKS
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn call_host(method: &str, arguments: &Value, callback: AstralCallback) -> Value {
    let Some(host) = hooks(|hooks| hooks.host) else {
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

    serde_json::from_slice(&crate::support::bridge::take(result)).unwrap_or(Value::Null)
}

fn host(method: &str, arguments: &Value) -> Value {
    call_host(method, arguments, AstralCallback::none())
}

fn on_main(work: impl Fn() + Send + Sync + 'static) {
    call_host(
        "onMain",
        &json!([]),
        AstralCallback::from_changed(Arc::new(work)),
    );
}

fn changed() {
    host("changed", &json!([]));
}

fn plugins() -> Vec<Value> {
    match host("plugins", &json!([])) {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

fn plugin_named(identifier: &str) -> Option<Value> {
    plugins()
        .into_iter()
        .find(|plugin| plugin.get("id").and_then(Value::as_str) == Some(identifier))
}

fn field<'a>(object: &'a Value, key: &str) -> &'a str {
    object.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);

    for character in text.bytes() {
        if character == b'=' {
            break;
        }

        let value = match character {
            b'A'..=b'Z' => character - b'A',
            b'a'..=b'z' => character - b'a' + 26,
            b'0'..=b'9' => character - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };

        buffer = (buffer << 6) | u32::from(value);
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }

    Some(bytes)
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16)
        {
            decoded.push(byte);
            index += 3;
            continue;
        }

        decoded.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

fn split_path(path: &str, request: &mut Request) {
    let (route, query) = path
        .split_once('?')
        .map_or((path, None), |(route, query)| (route, Some(query)));
    request.route = route.to_owned();

    for pair in query
        .into_iter()
        .flat_map(|query| query.split('&'))
        .filter(|pair| !pair.is_empty())
    {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        request
            .query
            .insert(percent_decode(name), percent_decode(value));
    }
}

fn pairing_matches(offered: &str) -> bool {
    let expected = pairing_code();
    let given = offered.to_ascii_uppercase();

    if given.len() != expected.len() {
        return false;
    }

    expected
        .bytes()
        .zip(given.bytes())
        .fold(0u8, |difference, (left, right)| difference | (left ^ right))
        == 0
}

fn safe_relative(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.contains("..") && !path.contains('\\')
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, bytes))
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

fn extension(path: &str) -> &str {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
}

fn write_source(path: &Path, source: &str) -> Result<(), String> {
    if path.extension().is_some_and(|extension| extension == "lua") {
        let _ = std::fs::remove_file(path.with_extension("luac"));
    }

    write_file(path, source.as_bytes())
}

fn put_plugin_settings(request: &Request) -> Response {
    let body = &request.json;

    let (Some(identifier), Some(text)) = (
        body.get("id").and_then(Value::as_str),
        body.get("settings").and_then(Value::as_str),
    ) else {
        return error(400, "id and settings are required");
    };

    if identifier.is_empty() || identifier.contains('/') || identifier.contains("..") {
        return error(400, "invalid id");
    }

    if let Err(problem) = crate::lua::host::reapply_settings_schema(identifier, text) {
        return error(400, &problem);
    }

    let directory = PathBuf::from(hooks(|hooks| hooks.state_directory.clone()))
        .join("plugins")
        .join(identifier);

    if let Err(problem) = write_file(&directory.join("settings.toml"), text.as_bytes()) {
        return error(500, &problem);
    }

    super::refresh_settings();

    response(200, json!({ "applied": true }))
}

/// What a pushed addon left behind: its id, and the files that could not be taken, each with the reason.
pub struct Pushed {
    pub identifier: String,
    pub skipped: BTreeMap<String, String>,
}

fn is_source(path: &str) -> bool {
    let translation = path.starts_with("i18n/") && extension(path) == "toml";

    extension(path) == "lua" || translation || path == "settings.toml"
}

fn is_asset(path: &str) -> bool {
    ASSET_EXTENSIONS.contains(&extension(path))
}

fn pushed_files<'a>(body: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    body.get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}

fn asset_bytes(asset: &Value) -> Result<Vec<u8>, String> {
    let bytes = asset
        .as_str()
        .and_then(decode_base64)
        .ok_or("the file is not readable")?;

    if bytes.len() > MAX_ASSET_BYTES {
        return Err(format!(
            "{} KB is more than the {} KB a file may have",
            bytes.len().div_ceil(1024),
            MAX_ASSET_BYTES >> 10
        ));
    }

    Ok(bytes)
}

/// Removes the files an earlier push left that are not part of the addon any more.
fn remove_old(directory: &Path, folder: &Path, old: &dyn Fn(&str) -> bool) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();

        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            remove_old(directory, &path, old);
            let _ = std::fs::remove_dir(&path);
            continue;
        }

        let Ok(relative) = path.strip_prefix(directory) else {
            continue;
        };

        if old(&relative.to_string_lossy()) {
            let _ = std::fs::remove_file(path.with_extension("luac"));
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Writes a pushed addon to the plugins folder. A push that lists its modules or assets lists all of them, so
/// others that are still there go.
pub fn write_plugin(plugins: &Path, body: &Value) -> Result<Pushed, Response> {
    let (Some(manifest_text), Some(main_source)) = (
        body.get("manifest").and_then(Value::as_str),
        body.get("main").and_then(Value::as_str),
    ) else {
        return Err(error(400, "manifest and main are required"));
    };

    let Ok(manifest) = manifest_text.parse::<toml::Table>() else {
        return Err(error(400, "invalid manifest"));
    };

    let identifier = manifest
        .get("id")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let main = manifest
        .get("main")
        .and_then(toml::Value::as_str)
        .unwrap_or("main.lua");

    if identifier.is_empty()
        || identifier.contains('/')
        || identifier.contains("..")
        || main.contains('/')
    {
        return Err(error(400, "invalid manifest"));
    }

    let directory = plugins.join(&identifier);
    let full = |problem: String| error(500, &problem);
    write_file(&directory.join("manifest.toml"), manifest_text.as_bytes()).map_err(full)?;
    write_source(&directory.join(main), main_source).map_err(full)?;
    let mut skipped = BTreeMap::new();

    for (path, module) in pushed_files(body, "modules") {
        let written = match module.as_str() {
            Some(source) if is_source(path) && safe_relative(path) => {
                write_source(&directory.join(path), source)
            }
            _ => Err("an addon can't have this file".to_owned()),
        };

        if let Err(reason) = written {
            skipped.insert(path.clone(), reason);
        }
    }

    for (path, asset) in pushed_files(body, "assets") {
        let written = if is_asset(path) && safe_relative(path) {
            asset_bytes(asset).and_then(|bytes| write_file(&directory.join(path), &bytes))
        } else {
            Err("an addon can't have this file".to_owned())
        };

        if let Err(reason) = written {
            skipped.insert(path.clone(), reason);
        }
    }

    let gone = |key: &str, path: &str| {
        body.get(key)
            .and_then(Value::as_object)
            .is_some_and(|files| !files.contains_key(path))
    };

    remove_old(&directory, &directory, &|path| {
        (is_source(path) && path != main && gone("modules", path))
            || (is_asset(path) && gone("assets", path))
    });

    Ok(Pushed {
        identifier,
        skipped,
    })
}

/// The version an addon had before a push, kept until the pushed one has started.
struct Before {
    folder: PathBuf,
    copy: PathBuf,
}

impl Before {
    fn of(plugins: &Path, identifier: &str) -> Option<Self> {
        let works = plugin_named(identifier)
            .is_some_and(|plugin| plugin["running"] == true && field(&plugin, "error").is_empty());

        if !works {
            return None;
        }

        let before = Self {
            folder: plugins.join(identifier),
            copy: plugins.join(format!(".{identifier}.before")),
        };
        let _ = std::fs::remove_dir_all(&before.copy);
        copy_folder(&before.folder, &before.copy).ok()?;

        Some(before)
    }

    fn put_back(&self) -> bool {
        std::fs::remove_dir_all(&self.folder).is_ok()
            && std::fs::rename(&self.copy, &self.folder).is_ok()
    }
}

impl Drop for Before {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.copy);
    }
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;

    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());

        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }

    Ok(())
}

fn reload(identifier: &str) -> Option<Value> {
    let reloaded = identifier.to_owned();
    on_main(move || {
        host("reload", &json!([reloaded]));
        changed();
    });

    plugin_named(identifier)
}

fn pushed_identifier(body: &Value) -> Option<String> {
    let manifest: toml::Table = body.get("manifest")?.as_str()?.parse().ok()?;
    let identifier = manifest.get("id")?.as_str()?;

    (!identifier.is_empty() && !identifier.contains('/') && !identifier.contains(".."))
        .then(|| identifier.to_owned())
}

/// Writes a pushed addon and starts it. When it does not start, the version that ran before it comes back.
fn put_plugin(request: &Request) -> Response {
    let plugins = PathBuf::from(hooks(|hooks| hooks.state_directory.clone())).join("plugins");
    let before =
        pushed_identifier(&request.json).and_then(|identifier| Before::of(&plugins, &identifier));

    let Pushed {
        identifier,
        skipped,
    } = match write_plugin(&plugins, &request.json) {
        Ok(pushed) => pushed,
        Err(refused) => return refused,
    };

    let directory = plugins.join(&identifier);
    let _ = std::fs::remove_file(directory.join("signature"));
    let pushed = reload(&identifier);
    let problem = match &pushed {
        Some(plugin) => field(plugin, "error"),
        None => "the plugin did not load",
    };
    let kept = !problem.is_empty()
        && before.is_some_and(|before| before.put_back())
        && reload(&identifier).is_some_and(|plugin| plugin["running"] == true);

    match pushed {
        Some(_) if kept => response(
            200,
            json!({"id": identifier, "running": false, "error": problem, "skipped": skipped, "kept": true}),
        ),
        Some(ref plugin) => response(
            200,
            json!({"id": identifier, "running": plugin["running"] == true, "error": problem, "skipped": skipped, "kept": false}),
        ),
        None => error(500, problem),
    }
}

/// Replaces one file of an installed pack or bundle, or removes it when the request has no data.
pub fn put_pack_file(state: &Path, body: &Value) -> Response {
    let text = |key: &str| body.get(key).and_then(Value::as_str).unwrap_or_default();
    let (folder, identifier, file) = (text("folder"), text("id"), text("path"));

    if !PACK_FOLDERS.contains(&folder)
        || !safe_relative(identifier)
        || identifier.contains('/')
        || !safe_relative(file)
    {
        return error(400, "folder, id and path must name a file of a pack");
    }

    let directory = state.join(folder).join(identifier);

    if !directory.join("manifest.toml").is_file() {
        return error(404, "install the addon on the phone first");
    }

    let Some(encoded) = body.get("data").and_then(Value::as_str) else {
        let _ = std::fs::remove_file(directory.join(file));
        return response(200, json!({ "removed": file }));
    };

    let Some(bytes) = decode_base64(encoded).filter(|bytes| bytes.len() <= MAX_ASSET_BYTES) else {
        return error(400, "the file is not readable or too large");
    };

    match write_file(&directory.join(file), &bytes) {
        Ok(()) => response(200, json!({ "written": file })),
        Err(problem) => error(500, &problem),
    }
}

fn logs(request: &Request) -> Response {
    let since: u64 = request
        .query
        .get("since")
        .and_then(|since| since.parse().ok())
        .unwrap_or(0);
    let log = LOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let lines: Vec<Value> = log
        .0
        .iter()
        .filter(|line| line["id"].as_u64().unwrap_or(0) > since)
        .cloned()
        .collect();

    response(200, Value::Array(lines))
}

fn record_gateway(request: &Request) -> Response {
    if request.json["on"].as_bool() == Some(true) {
        crate::lua::host::gateway_recording::start();
        return response(200, json!({"recording": true}));
    }

    response(200, crate::lua::host::gateway_recording::stop())
}

fn status() -> Response {
    let mut body = host("status", &json!([]));

    if !body.is_object() {
        body = json!({});
    }

    body["astral"] = json!(hooks(|hooks| hooks.version.clone()));
    body["plugins"] = Value::Array(plugins());
    body["screenStepsOff"] = json!(crate::wire::rewrite::steps_off());

    response(200, body)
}

fn eval(request: &Request) -> Response {
    let body = &request.json;

    let (Some(plugin), Some(code)) = (
        body.get("plugin").and_then(Value::as_str),
        body.get("code").and_then(Value::as_str),
    ) else {
        return error(400, "plugin and code are required");
    };

    let method = if body.get("shapes").and_then(Value::as_bool) == Some(true) {
        "evalShapes"
    } else {
        "eval"
    };

    response(
        200,
        json!({"result": host(method, &json!([plugin, code])).as_str().unwrap_or_default()}),
    )
}

fn set_plugin_enabled(request: &Request) -> Response {
    let body = &request.json;

    let (Some(identifier), Some(enabled)) = (
        body.get("id").and_then(Value::as_str),
        body.get("enabled").and_then(Value::as_bool),
    ) else {
        return error(400, "id and enabled are required");
    };

    let target = identifier.to_owned();
    on_main(move || {
        host("setEnabled", &json!([target, enabled]));
        changed();
    });

    match plugin_named(identifier) {
        Some(plugin) => response(
            200,
            json!({
                "id": identifier,
                "enabled": plugin.get("enabled").and_then(Value::as_bool).unwrap_or(false),
                "running": plugin.get("running").and_then(Value::as_bool).unwrap_or(false),
                "error": field(&plugin, "error"),
            }),
        ),
        None => error(404, "no such plugin"),
    }
}

fn platform_route(request: &Request) -> Option<Response> {
    let reply = host(
        "routes",
        &json!({"method": request.method, "route": request.route, "query": request.query, "body": request.body}),
    );
    let status = reply.get("status").and_then(Value::as_u64)?;

    Some(response(
        status as u16,
        reply.get("body").cloned().unwrap_or_else(|| json!({})),
    ))
}

const DEFAULT_SAMPLE_SECONDS: f64 = 5.0;
const SAMPLE_INTERVAL: std::time::Duration = std::time::Duration::from_millis(5);

fn sample_threads(request: &Request) -> Response {
    let seconds = request.json["seconds"]
        .as_f64()
        .filter(|seconds| *seconds > 0.0)
        .unwrap_or(DEFAULT_SAMPLE_SECONDS);
    crate::support::trace::sample_threads(
        std::time::Duration::from_secs_f64(seconds),
        SAMPLE_INTERVAL,
    );

    response(200, crate::support::trace::chrome_trace())
}

pub fn developer_mode() -> bool {
    host("enabled", &json!([])).as_bool().unwrap_or(false)
}

fn screenshot() -> Response {
    match super::host::request(super::host::Request::CaptureScreen) {
        super::host::Reply::Text(Some(png)) => response(200, json!({ "png_base64": png })),
        _ => response(503, json!({ "error": "the screen could not be captured" })),
    }
}

pub fn handle(request: &mut Request, pairing: &str) -> Response {
    if !developer_mode() {
        return error(403, "turn on developer mode in astral's settings");
    }

    if !pairing_matches(pairing) {
        return error(
            401,
            "pairing code missing or wrong; run astral dev pair <code> with the code under Developer mode",
        );
    }

    request.json = if request.body.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&request.body).unwrap_or(Value::Null)
    };

    match (request.method.as_str(), request.route.as_str()) {
        ("GET", "/status") => status(),
        ("GET", "/screenshot") => screenshot(),
        ("GET", "/logs") => logs(request),
        ("GET", "/trace") => response(200, crate::support::trace::chrome_trace()),
        ("POST", "/trace/threads") => sample_threads(request),
        ("PUT", "/plugin") => put_plugin(request),
        ("PUT", "/plugin/settings") => put_plugin_settings(request),
        ("PUT", "/pack/file") => put_pack_file(
            Path::new(&hooks(|hooks| hooks.state_directory.clone())),
            &request.json,
        ),
        ("POST", "/eval") => eval(request),
        ("POST", "/plugin/enabled") => set_plugin_enabled(request),
        ("POST", "/debug") => response(200, crate::lua::debugger::handle(&request.json)),
        ("POST", "/instrument") => response(200, crate::lua::instrument::handle(&request.json)),
        ("POST", "/activity") => response(200, crate::lua::host::activity::handle(&request.json)),
        ("POST", "/gateway/record") => record_gateway(request),
        _ => platform_route(request).unwrap_or_else(|| error(404, "unknown route")),
    }
}

fn serialize(response: &Response) -> Vec<u8> {
    let payload = response.body.to_string();

    format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        response.status,
        if i64::from(response.status) == crate::network::status::OK {
            "OK"
        } else {
            "Error"
        },
        payload.len()
    )
    .into_bytes()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_head(head: &str, request: &mut Request) -> (usize, String) {
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or_default();

    if let Some((method, rest)) = first.split_once(' ') {
        request.method = method.to_owned();
        split_path(rest.split(' ').next().unwrap_or_default(), request);
    }

    let (mut length, mut pairing) = (0, String::new());

    for line in lines {
        let (name, value) = line.split_once(':').map_or((line, ""), |(name, value)| {
            (name, value.trim_matches([' ', '\t', '\r']))
        });

        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "x-astral-pairing" => pairing = value.to_owned(),
            _ => {}
        }
    }

    (length, pairing)
}

fn serve(mut client: TcpStream) {
    let mut received = Vec::new();
    let mut buffer = [0u8; 16384];
    let (mut expected, mut header_end) = (usize::MAX, 0);

    let mut request = Request {
        method: String::new(),
        route: String::new(),
        query: BTreeMap::new(),
        body: String::new(),
        json: Value::Null,
    };

    let mut pairing = String::new();

    while received.len() < MAX_REQUEST {
        let count = match client.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => count,
        };

        received.extend_from_slice(&buffer[..count]);

        if header_end == 0 {
            let Some(end) = find(&received, b"\r\n\r\n") else {
                continue;
            };

            header_end = end + 4;
            let (length, offered) =
                parse_head(&String::from_utf8_lossy(&received[..end]), &mut request);
            pairing = offered;
            expected = header_end + length;
        }

        if received.len() >= expected {
            break;
        }
    }

    if header_end != 0 && received.len() >= header_end {
        request.body = String::from_utf8_lossy(&received[header_end..]).into_owned();
    }

    let reply = if received.len() >= MAX_REQUEST {
        error(413, "request too large")
    } else {
        handle(&mut request, &pairing)
    };

    let _ = client.write_all(&serialize(&reply));
}

fn listen_loop() {
    loop {
        if let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)) {
            for client in listener.incoming() {
                match client {
                    Ok(client) => {
                        std::thread::spawn(move || serve(client));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        }

        std::thread::sleep(RELISTEN_DELAY);
    }
}

pub fn append_log(line: &str) {
    let line = crate::support::secret_mask::mask(line);
    let mut log = LOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    log.1 += 1;
    let entry = json!({"id": log.1, "time": crate::support::bridge::epoch_ms() as f64 / 1000.0, "line": line.as_ref()});
    log.0.push_back(entry);

    while log.0.len() > MAX_LOG {
        log.0.pop_front();
    }
}

fn random_code() -> String {
    let mut bytes = [0u8; 8];

    if let Ok(mut random) = std::fs::File::open("/dev/urandom") {
        let _ = random.read_exact(&mut bytes);
    }

    bytes
        .iter()
        .map(|byte| PAIRING_ALPHABET[usize::from(*byte) % PAIRING_ALPHABET.len()] as char)
        .collect()
}

pub fn pairing_code() -> String {
    PAIRING
        .get_or_init(|| {
            let handle = hooks(|hooks| hooks.settings) as *const AstralSettingsHandle;
            let stored = unsafe { store(handle) }
                .and_then(|mut settings| settings.get_string("astral", "dev-pairing-code"))
                .unwrap_or_default();

            let code = if stored.len() == PAIRING_CODE_LENGTH {
                stored
            } else {
                let code = random_code();

                if let Some(mut settings) = unsafe { store(handle) }
                    && settings.set("astral", "dev-pairing-code", json!(code))
                {
                    settings.save();
                }

                code
            };

            let directory = hooks(|hooks| hooks.state_directory.clone());

            if !directory.is_empty() {
                let file = PathBuf::from(directory).join("dev-pairing-code");

                if std::fs::write(&file, &code).is_ok() {
                    crate::support::os::set_path_mode(&file, 0o600);
                }
            }

            code
        })
        .clone()
}

pub fn answer_in_place() {
    IN_PLACE.store(true, Ordering::Relaxed);
}

pub fn start(
    host: Option<HostCall>,
    settings: *const AstralSettingsHandle,
    version: String,
    state_directory: String,
) {
    STARTED.call_once(|| {
        *HOOKS
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Hooks {
            host,
            settings: settings as usize,
            version,
            state_directory,
        };

        pairing_code();

        if !IN_PLACE.load(Ordering::Relaxed) {
            let _ = std::thread::Builder::new().spawn(listen_loop);
        }
    });
}

pub fn log_lines() -> Vec<String> {
    let log = LOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    log.0
        .iter()
        .map(|entry| {
            let time = entry["time"].as_f64().unwrap_or(0.0);
            format!("{time:.3} {}", entry["line"].as_str().unwrap_or_default())
        })
        .collect()
}

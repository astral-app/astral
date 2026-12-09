use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

use astral_lint::blueprint;
use astral_lint::enums::{self, EnumLiteral};
use astral_lint::format;
use astral_lint::lint::{ApiEntries, LintInput, Problem};
use astral_lint::syntax;
use astral_lint::toml_json;
use serde::Deserialize;
use serde_json::{Value, json};

type State = *mut c_void;
type OpenLibrary = unsafe extern "C-unwind" fn(State) -> c_int;
type Hook = unsafe extern "C-unwind" fn(State, *mut c_void);

const LUA_OK: c_int = 0;
const LUA_MASKCOUNT: c_int = 1 << 3;
const INSTRUCTION_BUDGET: c_int = 50_000_000;
const RUNAWAY: &CStr = c"stopped after 50000000 instructions; does the plugin loop forever?";
const CHUNK_NAME: &CStr = c"=playground";
const TEXT_MODE: &CStr = c"t";

unsafe extern "C-unwind" {
    fn luaL_newstate() -> State;
    fn lua_close(state: State);
    fn luaL_requiref(state: State, name: *const c_char, open: OpenLibrary, global: c_int);
    fn lua_settop(state: State, index: c_int);
    fn lua_sethook(state: State, hook: Hook, mask: c_int, count: c_int);
    fn luaL_loadbufferx(
        state: State,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_pushstring(state: State, text: *const c_char) -> *const c_char;
    fn lua_pcallk(
        state: State,
        arguments: c_int,
        results: c_int,
        handler: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    fn lua_tolstring(state: State, index: c_int, length: *mut usize) -> *const c_char;
    fn lua_error(state: State) -> c_int;
    fn luaopen_base(state: State) -> c_int;
    fn luaopen_table(state: State) -> c_int;
    fn luaopen_string(state: State) -> c_int;
    fn luaopen_math(state: State) -> c_int;
    fn luaopen_utf8(state: State) -> c_int;
    fn luaopen_coroutine(state: State) -> c_int;
    fn luaopen_base64(state: State) -> c_int;
    fn luaopen_base32(state: State) -> c_int;
    fn luaopen_crypto(state: State) -> c_int;
    fn luaopen_url(state: State) -> c_int;
    fn luaopen_xml(state: State) -> c_int;
    fn luaopen_bigint(state: State) -> c_int;
    fn luaopen_buffer(state: State) -> c_int;
}

const LIBRARIES: [(&CStr, OpenLibrary); 13] = [
    (c"_G", luaopen_base),
    (c"table", luaopen_table),
    (c"string", luaopen_string),
    (c"math", luaopen_math),
    (c"utf8", luaopen_utf8),
    (c"coroutine", luaopen_coroutine),
    (c"base64", luaopen_base64),
    (c"base32", luaopen_base32),
    (c"crypto", luaopen_crypto),
    (c"url", luaopen_url),
    (c"xml", luaopen_xml),
    (c"bigint", luaopen_bigint),
    (c"buffer", luaopen_buffer),
];

static mut REPLY: Option<CString> = None;

unsafe extern "C-unwind" fn stop_runaway(state: State, _: *mut c_void) {
    unsafe {
        lua_pushstring(state, RUNAWAY.as_ptr());
        lua_error(state);
    }
}

fn escape(message: &str) -> String {
    message.chars().fold(
        String::with_capacity(message.len()),
        |mut escaped, character| {
            match character {
                '"' => escaped.push_str("\\\""),
                '\\' => escaped.push_str("\\\\"),
                '\n' => escaped.push_str("\\n"),
                _ => escaped.push(character),
            }
            escaped
        },
    )
}

unsafe fn top_text(state: State) -> Option<String> {
    let text = unsafe { lua_tolstring(state, -1, ptr::null_mut()) };
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

unsafe fn error_reply(state: State) -> String {
    let message = unsafe { top_text(state) }.unwrap_or_else(|| "unknown error".to_owned());
    format!("{{\"error\":\"{}\"}}", escape(&message))
}

unsafe fn run(state: State, harness: &CStr, source: *const c_char) -> String {
    unsafe {
        for (name, open) in LIBRARIES {
            luaL_requiref(state, name.as_ptr(), open, 1);
            lua_settop(state, -2);
        }
        lua_sethook(state, stop_runaway, LUA_MASKCOUNT, INSTRUCTION_BUDGET);
        let bytes = harness.to_bytes();
        if luaL_loadbufferx(
            state,
            harness.as_ptr(),
            bytes.len(),
            CHUNK_NAME.as_ptr(),
            TEXT_MODE.as_ptr(),
        ) != LUA_OK
        {
            return error_reply(state);
        }
        lua_pushstring(state, source);
        if lua_pcallk(state, 1, 1, 0, 0, ptr::null()) != LUA_OK {
            return error_reply(state);
        }
        top_text(state).unwrap_or_else(|| "{}".to_owned())
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_run(
    harness: *const c_char,
    source: *const c_char,
) -> *const c_char {
    let reply = unsafe {
        let state = luaL_newstate();
        if state.is_null() {
            "{\"error\":\"out of memory\"}".to_owned()
        } else {
            let reply = run(state, CStr::from_ptr(harness), source);
            lua_close(state);
            reply
        }
    };
    store_reply(&reply)
}

#[unsafe(no_mangle)]
extern "C" fn playground_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_free(pointer: *mut u8, size: usize) {
    unsafe { drop(Vec::from_raw_parts(pointer, 0, size)) };
}

fn store_reply(reply: &str) -> *const c_char {
    let reply = CString::new(reply.replace('\0', "")).unwrap_or_default();
    let pointer = reply.as_ptr();
    unsafe { *ptr::addr_of_mut!(REPLY) = Some(reply) };
    pointer
}

#[derive(Deserialize)]
struct LintRequest {
    source: String,
    entries: Option<Vec<(String, String)>>,
    #[serde(default)]
    literals: Vec<(String, String)>,
    #[serde(default)]
    warnings: Vec<String>,
    error: Option<String>,
}

fn lint(input: &str) -> Result<Value, String> {
    let request: LintRequest = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let entries = request.entries.map(ApiEntries::new);
    let literals: Vec<EnumLiteral> = request
        .literals
        .into_iter()
        .map(|(value, member)| EnumLiteral { value, member })
        .collect();
    let problems = astral_lint::lint::lint(&LintInput {
        source: &request.source,
        entries: entries.as_ref(),
        literals: &literals,
        warnings: &request.warnings,
        error: request.error.as_deref(),
    });
    Ok(Value::Array(
        problems.iter().map(Problem::to_json).collect(),
    ))
}

fn indent_of(input: &str) -> Result<Value, String> {
    let (before, line): (String, String) =
        serde_json::from_str(input).map_err(|error| error.to_string())?;
    Ok(Value::String(format::indent_of(&before, &line)))
}

fn toml_stringify(input: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(input).map_err(|error| error.to_string())?;
    Ok(Value::String(toml_json::stringify(&value)))
}

fn parse_lua(input: &str) -> Result<Value, String> {
    let block = syntax::parse(input)?;
    serde_json::to_value(block).map_err(|error| error.to_string())
}

#[derive(serde::Deserialize)]
struct PrintInput {
    tree: syntax::tree::Block,
    source: Option<String>,
}

fn print_lua(input: &str) -> Result<Value, String> {
    let request: PrintInput = serde_json::from_str(input).map_err(|error| error.to_string())?;
    Ok(Value::String(syntax::print(
        &request.tree,
        request.source.as_deref(),
    )))
}

thread_local! {
    static BLUEPRINT_API: std::cell::RefCell<blueprint::spec::Api> = std::cell::RefCell::default();
}

fn read<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| error.to_string())
}

fn json_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

#[derive(serde::Deserialize)]
struct GraphRequest {
    source: String,
    #[serde(default)]
    layout: blueprint::layout::Layout,
}

#[derive(serde::Deserialize)]
struct LuaRequest {
    graph: blueprint::graph::Graph,
    source: String,
}

#[derive(serde::Deserialize)]
struct SpecRequest {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    values: serde_json::Map<String, Value>,
    #[serde(default)]
    callee_linked: bool,
}

fn blueprint_tool(name: &str, input: &str) -> Result<Value, String> {
    let api = BLUEPRINT_API.with(|api| api.borrow().clone());
    match name {
        "blueprint_api" => {
            let next: blueprint::spec::Api = read(input)?;
            BLUEPRINT_API.with(|api| *api.borrow_mut() = next);
            Ok(Value::Null)
        }
        "blueprint_graph" => {
            let request: GraphRequest = read(input)?;
            json_value(&blueprint::to_graph(
                &request.source,
                &api,
                &request.layout,
            )?)
        }
        "blueprint_refresh" => {
            let request: LuaRequest = read(input)?;
            json_value(&blueprint::refresh(&request.graph, &request.source, &api)?)
        }
        "blueprint_lua" => {
            let request: LuaRequest = read(input)?;
            Ok(Value::String(blueprint::to_lua(
                &request.graph,
                &request.source,
            )?))
        }
        "blueprint_layout" => {
            let graph: blueprint::graph::Graph = read(input)?;
            json_value(&blueprint::layout::layout_of(&graph))
        }
        "blueprint_spec" => {
            let request: SpecRequest = read(input)?;
            json_value(&blueprint::spec::spec_of(
                &request.kind,
                &request.values,
                request.callee_linked,
                &api,
            ))
        }
        "blueprint_palette" => json_value(&blueprint::palette::palette(&api)),
        _ => Err(format!("unknown tool {name}")),
    }
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct PreviewRequest {
    kind: String,
    spec: Value,
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct ReplayRequest {
    dump: String,
    through: usize,
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct DiffRequest {
    before: String,
    before_through: usize,
    after: String,
    after_through: usize,
}

#[cfg(feature = "preview")]
fn wire_diff(input: &str) -> Result<Value, String> {
    let request: DiffRequest = read(input)?;
    Ok(astral_core::wire::replay::diff(
        &request.before,
        request.before_through,
        &request.after,
        request.after_through,
    ))
}

#[cfg(feature = "preview")]
fn wire_replay(input: &str) -> Result<Value, String> {
    let request: ReplayRequest = read(input)?;
    Ok(astral_core::wire::replay::replay(
        &request.dump,
        request.through,
    ))
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct ScreenRequest {
    properties: Vec<Option<String>>,
    batches: Vec<String>,
    through: usize,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    emoji: String,
}

#[cfg(feature = "preview")]
static EMOJI_TEMPLATE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

#[cfg(feature = "preview")]
unsafe extern "C" fn resolve_emoji(
    codepoints: *const core::ffi::c_char,
    url: *mut core::ffi::c_char,
    capacity: usize,
) -> core::ffi::c_int {
    if codepoints.is_null() || url.is_null() {
        return 0;
    }
    let codepoints = unsafe { core::ffi::CStr::from_ptr(codepoints) }
        .to_string_lossy()
        .to_ascii_lowercase();
    let template = EMOJI_TEMPLATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let resolved = template.replace("{codepoints}", &codepoints);
    if template.is_empty() || resolved.len() >= capacity {
        return 0;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(resolved.as_ptr(), url.cast::<u8>(), resolved.len());
        *url.add(resolved.len()) = 0;
    }
    1
}

#[cfg(feature = "preview")]
fn palette_colors(text: &str) -> Value {
    astral_core::support::toml_json::parse(text)
        .and_then(|parsed| parsed.get("colors").cloned())
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
}

#[cfg(feature = "preview")]
fn apply_screen_theme(theme: &str) {
    let parsed = astral_core::support::toml_json::parse(theme)
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let raw = palette_colors(include_str!(
        "../../../../docs/themes/palettes/discord-raw.toml"
    ));
    let semantic = palette_colors(include_str!(
        "../../../../docs/themes/palettes/discord-semantic.toml"
    ));
    let style = astral_core::plugins::themes::theme_style(&parsed, &raw, &semantic);
    astral_core::app::theme::apply_style(&style);
}

#[cfg(feature = "preview")]
fn apply_screen_emoji(template: &str) {
    *EMOJI_TEMPLATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = template.to_owned();
    astral_core::wire::emoji::astral_wire_set_emoji_resolver(Some(resolve_emoji));
}

#[cfg(feature = "preview")]
fn screen_render(input: &str) -> Result<Value, String> {
    use base64::Engine;
    let request: ScreenRequest = read(input)?;
    apply_screen_theme(&request.theme);
    apply_screen_emoji(&request.emoji);
    let batches = request
        .batches
        .iter()
        .take(request.through)
        .map(|batch| {
            base64::engine::general_purpose::STANDARD
                .decode(batch)
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<Vec<u8>>, String>>()?;
    Ok(astral_core::wire::replay::render_batches(
        request.properties,
        &batches,
    ))
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct PluginsRequest {
    root: String,
}

#[cfg(feature = "preview")]
static HOST_EVENTS: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "preview")]
fn record_event(event: Value) {
    HOST_EVENTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(event);
}

#[cfg(feature = "preview")]
fn take_events() -> Value {
    Value::Array(std::mem::take(
        &mut *HOST_EVENTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    ))
}

#[cfg(feature = "preview")]
unsafe fn borrowed_text<'a>(text: *const c_char, length: usize) -> &'a str {
    if text.is_null() {
        return "";
    }
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(text.cast::<u8>(), length) })
        .unwrap_or("")
}

#[cfg(feature = "preview")]
unsafe extern "C" fn host_platform(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
) -> astral_core::support::bridge::AstralRustString {
    use astral_core::support::platform_codec;
    let method = unsafe { borrowed_text(method, method_length) };
    let bytes = if arguments.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(arguments.cast::<u8>(), arguments_length) }
    };
    record_event(
        json!({ "platform": method, "arguments": platform_codec::decode_arguments(bytes) }),
    );
    astral_core::support::bridge::AstralRustString::new(platform_codec::encode_reply(
        &json!({ "missing": true }),
    ))
}

#[cfg(feature = "preview")]
unsafe extern "C" fn host_log(
    _context: *mut c_void,
    level: c_int,
    category: *const c_char,
    category_length: usize,
    message: *const c_char,
    message_length: usize,
) {
    let category = unsafe { borrowed_text(category, category_length) };
    let message = unsafe { borrowed_text(message, message_length) };
    record_event(json!({ "log": level, "category": category, "message": message }));
}

#[cfg(feature = "preview")]
static PLUGINS_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "preview")]
fn plugins_start(input: &str) -> Result<Value, String> {
    use astral_core::lua::host::{self as lua_host, Config};
    use std::sync::atomic::Ordering;
    let request: PluginsRequest = read(input)?;
    let started = PLUGINS_STARTED.swap(true, Ordering::AcqRel);
    if started {
        lua_host::stop();
    } else {
        lua_host::set_platform(Some(host_platform));
        unsafe {
            astral_core::support::log::astral_set_log_sink(Some(host_log), ptr::null_mut(), None)
        };
    }
    let settings = format!("{}/settings.toml", request.root);
    let handle = unsafe {
        astral_core::settings::store::astral_settings_open(
            settings.as_ptr().cast(),
            settings.len(),
            0,
        )
    };
    if let Some(mut store) = unsafe { astral_core::settings::store::store(handle) } {
        store.set("astral", "developer-mode", Value::Bool(true));
    }
    lua_host::start(
        vec![format!("{}/plugins", request.root)],
        handle,
        true,
        Config {
            storage_path: ":memory:".to_owned(),
            ..Config::default()
        },
    );
    if !started {
        astral_core::app::install_decorators();
    }
    let updated = plugins_pump();
    Ok(
        json!({ "plugins": lua_host::plugin_list(), "updated": updated["updated"], "events": updated["events"] }),
    )
}

#[cfg(feature = "preview")]
fn plugins_pump() -> Value {
    astral_core::support::executor::run_due();
    astral_core::lua::host::timers::fire_due();
    let updated = !astral_core::app::pending_updates().is_empty();
    json!({ "updated": updated, "events": take_events() })
}

#[cfg(feature = "preview")]
fn phoenix_preview(input: &str) -> Result<Value, String> {
    let request: PreviewRequest = read(input)?;
    let node = astral_core::app::phoenix_preview::node(&request.kind, &request.spec)?;
    Ok(astral_core::app::phoenix_preview::to_json(&node))
}

fn tool(name: &str, input: &str) -> Result<Value, String> {
    match name {
        "format" => Ok(Value::String(format::format(input))),
        "indent_after" => Ok(Value::String(format::indent_after(input))),
        "indent_of" => indent_of(input),
        "lint" => lint(input),
        "parse" => parse_lua(input),
        "parse_expression" => syntax::parse_expression(input).and_then(|expression| {
            serde_json::to_value(expression).map_err(|error| error.to_string())
        }),
        "print" => print_lua(input),
        "print_expression" => serde_json::from_str(input)
            .map(|expression| Value::String(syntax::print_expression(&expression)))
            .map_err(|error| error.to_string()),
        #[cfg(feature = "preview")]
        "phoenix_preview" => phoenix_preview(input),
        #[cfg(feature = "preview")]
        "wire_replay" => wire_replay(input),
        #[cfg(feature = "preview")]
        "screen_render" => screen_render(input),
        #[cfg(feature = "preview")]
        "wire_diff" => wire_diff(input),
        #[cfg(feature = "preview")]
        "plugins_start" => plugins_start(input),
        #[cfg(feature = "preview")]
        "plugins_pump" => Ok(plugins_pump()),
        "enum_literals" => Ok(Value::Array(
            enums::sdk_literals(input, enums::LITERAL_ENUMS)
                .into_iter()
                .map(|literal| json!([literal.value, literal.member]))
                .collect(),
        )),
        "toml_parse" => toml_json::parse(input),
        "toml_stringify" => toml_stringify(input),
        _ if name.starts_with("blueprint_") => blueprint_tool(name, input),
        _ => Err(format!("unknown tool {name}")),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_tool(name: *const c_char, input: *const c_char) -> *const c_char {
    let (name, input) = unsafe {
        (
            CStr::from_ptr(name).to_string_lossy(),
            CStr::from_ptr(input).to_string_lossy(),
        )
    };
    let reply = match tool(&name, &input) {
        Ok(value) => json!({ "value": value }),
        Err(error) => json!({ "error": error }),
    };
    store_reply(&reply.to_string())
}

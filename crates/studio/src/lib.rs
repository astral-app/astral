use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use astral_addon_rules::{AddonKind, manifest_problems};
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
type Writer = unsafe extern "C-unwind" fn(State, *const c_void, usize, *mut c_void) -> c_int;

const LUA_OK: c_int = 0;
const LUA_MASKCOUNT: c_int = 1 << 3;
const INSTRUCTION_BUDGET: c_int = 50_000_000;
const RUNAWAY: &CStr = c"stopped after 50000000 instructions; does the plugin loop forever?";
const TRACE_DEBUG: &CStr = c"PLAYGROUND_DEBUG";
const COST: &CStr = c"PLAYGROUND_COST";
const COST_GRAIN: c_int = 100;
const TEST_BUDGET: c_int = 1_000_000_000;
const TEST_RUNAWAY: &CStr = c"stopped after 1000000000 instructions; does the test loop forever?";
const CHUNK_NAME: &CStr = c"=studio";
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
    fn lua_pushinteger(state: State, value: i64);
    fn lua_pushnumber(state: State, value: f64);
    fn lua_pushcclosure(state: State, function: OpenLibrary, upvalues: c_int);
    fn lua_setglobal(state: State, name: *const c_char);
    fn lua_dump(state: State, writer: Writer, data: *mut c_void, strip: c_int) -> c_int;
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
    fn luaopen_trace_debug(state: State) -> c_int;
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
static mut RUNAWAY_TEXT: &CStr = RUNAWAY;

unsafe extern "C-unwind" fn stop_runaway(state: State, _: *mut c_void) {
    unsafe {
        lua_pushstring(state, (*ptr::addr_of!(RUNAWAY_TEXT)).as_ptr());
        lua_error(state);
    }
}

static EXECUTED: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);
static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

unsafe extern "C-unwind" fn count_instructions(state: State, record: *mut c_void) {
    let grain = COST_GRAIN as u64;
    let executed = EXECUTED.fetch_add(grain, Ordering::Relaxed) + grain;

    if executed >= BUDGET.load(Ordering::Relaxed) {
        unsafe { stop_runaway(state, record) };
    }
}

unsafe extern "C-unwind" fn push_cost(state: State) -> c_int {
    unsafe {
        lua_pushinteger(state, EXECUTED.load(Ordering::Relaxed) as i64);
        lua_pushnumber(state, CLOCK.elapsed().as_secs_f64() * 1000.0);
    }

    2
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
    json!({ "error": message }).to_string()
}

unsafe fn run(
    state: State,
    harness: &CStr,
    source: *const c_char,
    budget: c_int,
    traced: bool,
) -> String {
    unsafe {
        for (name, open) in LIBRARIES {
            luaL_requiref(state, name.as_ptr(), open, 1);
            lua_settop(state, -2);
        }

        if traced {
            luaL_requiref(state, TRACE_DEBUG.as_ptr(), luaopen_trace_debug, 1);
            lua_settop(state, -2);
        }

        EXECUTED.store(0, Ordering::Relaxed);
        BUDGET.store(budget as u64, Ordering::Relaxed);
        lua_pushcclosure(state, push_cost, 0);
        lua_setglobal(state, COST.as_ptr());
        lua_sethook(state, count_instructions, LUA_MASKCOUNT, COST_GRAIN);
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

unsafe fn run_fresh(
    harness: *const c_char,
    source: *const c_char,
    budget: c_int,
    runaway: &'static CStr,
    traced: bool,
) -> *const c_char {
    let reply = unsafe {
        *ptr::addr_of_mut!(RUNAWAY_TEXT) = runaway;
        let state = luaL_newstate();

        if state.is_null() {
            "{\"error\":\"out of memory\"}".to_owned()
        } else {
            let reply = run(state, CStr::from_ptr(harness), source, budget, traced);
            lua_close(state);
            reply
        }
    };

    store_reply(&reply)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_run(
    harness: *const c_char,
    source: *const c_char,
) -> *const c_char {
    unsafe { run_fresh(harness, source, INSTRUCTION_BUDGET, RUNAWAY, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_test(
    harness: *const c_char,
    source: *const c_char,
) -> *const c_char {
    unsafe { run_fresh(harness, source, TEST_BUDGET, TEST_RUNAWAY, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn playground_trace(
    harness: *const c_char,
    source: *const c_char,
) -> *const c_char {
    unsafe { run_fresh(harness, source, INSTRUCTION_BUDGET, RUNAWAY, true) }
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
    let entries = request.entries.map(|entries| {
        ApiEntries::new(entries)
            .with_signatures(astral_lint::signatures::parse(astral_lsp::sdk_source()))
    });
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

fn read<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| error.to_string())
}

fn json_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

#[derive(Deserialize)]
struct FlowEdits {
    source: String,
    edits: Vec<astral_lint::flow::Edit>,
}

fn flow_apply(input: &str) -> Result<Value, String> {
    let request: FlowEdits = read(input)?;
    astral_lint::flow::apply(&request.source, &request.edits).map(Value::String)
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
const PREVIEW_USER: &str = "Nova";

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct ScreenRequest {
    name: String,
    through: usize,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    emoji: String,
    mirror: Option<astral_mirror::View>,
}

#[cfg(feature = "preview")]
static LOADED_SCREENS: std::sync::Mutex<
    std::collections::BTreeMap<String, std::sync::Arc<astral_core::wire::capture::CapturedScreen>>,
> = std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(feature = "preview")]
fn loaded_screen(
    name: &str,
) -> Result<std::sync::Arc<astral_core::wire::capture::CapturedScreen>, String> {
    LOADED_SCREENS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(name)
        .cloned()
        .ok_or_else(|| format!("The captured screen {name} is not loaded"))
}

#[cfg(feature = "preview")]
fn load_screen(name: &str, bytes: &[u8]) -> Result<Value, String> {
    let screen = astral_core::wire::capture::decode(bytes)?;
    let summary = json!({ "batches": screen.batches.len(), "flow": json_value(&screen.flow)? });
    LOADED_SCREENS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(name.to_owned(), std::sync::Arc::new(screen));
    prepared_screens().retain(|key, _| !key.starts_with(&format!("{name}:")));
    phone::add_screen(name, bytes)?;
    Ok(summary)
}

#[cfg(feature = "preview")]
#[unsafe(no_mangle)]
unsafe extern "C" fn playground_load_screen(
    name: *const c_char,
    bytes: *const u8,
    length: usize,
) -> *const c_char {
    let name = unsafe { CStr::from_ptr(name).to_string_lossy() };
    let bytes = unsafe { std::slice::from_raw_parts(bytes, length) };

    let reply = match load_screen(&name, bytes) {
        Ok(value) => json!({ "value": value }),
        Err(error) => json!({ "error": error }),
    };

    store_reply(&reply.to_string())
}

#[cfg(feature = "preview")]
static EMOJI_IMAGES: std::sync::Mutex<std::collections::BTreeMap<String, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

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
    let key = astral_core::plugins::packs::coverage_key(&codepoints);
    let resolved = EMOJI_IMAGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .cloned()
        .unwrap_or_default();

    if resolved.is_empty() || resolved.len() >= capacity {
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
        "../../../docs/themes/palettes/discord-raw.toml"
    ));
    let semantic = palette_colors(include_str!(
        "../../../docs/themes/palettes/discord-semantic.toml"
    ));
    let style = astral_core::plugins::themes::theme_style(&parsed, &raw, &semantic);
    astral_core::app::theme::apply_style(&style);
}

#[cfg(feature = "preview")]
fn apply_screen_emoji(images: &str) {
    let images: std::collections::BTreeMap<String, String> =
        serde_json::from_str(images).unwrap_or_default();
    *EMOJI_IMAGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = images
        .iter()
        .map(|(codepoints, url)| {
            (
                astral_core::plugins::packs::coverage_key(&codepoints.to_ascii_lowercase()),
                url.clone(),
            )
        })
        .collect();
    astral_core::wire::emoji::astral_wire_set_emoji_resolver(Some(resolve_emoji));
}

#[cfg(feature = "preview")]
fn screen_render(input: &str) -> Result<Value, String> {
    let request: ScreenRequest = read(input)?;
    let screen = loaded_screen(&request.name)?;
    apply_screen_theme(&request.theme);
    apply_screen_emoji(&request.emoji);
    let key = format!(
        "{}:{}:{}:{}",
        request.name, request.through, request.theme, request.emoji
    );
    let generation = PLUGIN_GENERATION.load(std::sync::atomic::Ordering::Acquire);
    let mut cache = prepared_screens();

    if cache.len() >= MAX_PREPARED_SCREENS && !cache.contains_key(&key) {
        cache.clear();
    }

    let entry = cache.entry(key).or_insert_with(|| PreparedScreen {
        generation,
        batches: Vec::new(),
        applied: 0,
        replay: None,
        mirrored: None,
    });

    if entry.generation != generation {
        entry.generation = generation;
        entry.batches.clear();
        entry.applied = 0;
        entry.replay = None;
        entry.mirrored = None;
    }

    let through = request.through.min(screen.batches.len());

    while entry.batches.len() < through {
        let bytes = &screen.batches[entry.batches.len()];
        entry
            .batches
            .push(astral_core::wire::replay::prepare(bytes).unwrap_or(Value::Null));
    }

    if entry.applied > through {
        entry.replay = None;
    }

    let replay = entry.replay.get_or_insert_with(|| {
        astral_core::wire::properties::resolve_names(&screen.properties);
        entry.applied = 0;
        astral_core::wire::replay::Replay::with_names(screen.properties.clone())
    });

    for batch in entry.batches[entry.applied..through]
        .iter()
        .filter(|batch| !batch.is_null())
    {
        replay.apply_batch(batch);
    }

    entry.applied = through;
    let counted = entry.batches[..through]
        .iter()
        .filter(|batch| !batch.is_null())
        .count();
    let mut rendered = replay.clone();

    if let Some(view) = request.mirror {
        astral_core::wire::ids::wire_set_current_channel(view.channel.parse().unwrap_or_default());
        let known = entry
            .mirrored
            .take()
            .filter(|known| known.through == through && known.view == view);
        let mirrored = known.unwrap_or_else(|| MirroredBatch {
            batch: rendered
                .tree()
                .and_then(|tree| mirror_batch(&tree, &screen.properties, &view))
                .and_then(|bytes| astral_core::wire::replay::prepare(&bytes)),
            through,
            view,
        });

        if let Some(batch) = &mirrored.batch {
            rendered.apply_batch(batch);
        }

        entry.mirrored = Some(mirrored);
    }

    drop(cache);
    astral_core::wire::properties::resolve_names(&screen.properties);

    let mut updates = 0;

    if PLUGINS_STARTED.load(std::sync::atomic::Ordering::Acquire) {
        for update in core_updates()
            .iter()
            .filter_map(|update| astral_core::wire::replay::prepare(update))
        {
            rendered.apply_batch(&update);
            updates += 1;
        }
    }

    Ok(serde_json::json!({ "batches": counted + updates, "tree": rendered.tree() }))
}

#[cfg(feature = "preview")]
fn screen_components(input: &str) -> Result<Value, String> {
    let request: ScreenRequest = read(input)?;
    let rendered = screen_render(input)?;

    Ok(astral_core::wire::gallery::components(
        &rendered["tree"],
        &request.name,
    ))
}

#[cfg(feature = "preview")]
const MAX_PREPARED_SCREENS: usize = 8;

#[cfg(feature = "preview")]
struct PreparedScreen {
    generation: u64,
    batches: Vec<Value>,
    applied: usize,
    replay: Option<astral_core::wire::replay::Replay>,
    mirrored: Option<MirroredBatch>,
}

#[cfg(feature = "preview")]
struct MirroredBatch {
    through: usize,
    view: astral_mirror::View,
    batch: Option<Value>,
}

#[cfg(feature = "preview")]
static MIRROR: std::sync::Mutex<Option<std::sync::Arc<astral_mirror::Snapshot>>> =
    std::sync::Mutex::new(None);

#[cfg(feature = "preview")]
static MIRROR_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(feature = "preview")]
fn mirror_snapshot() -> Option<std::sync::Arc<astral_mirror::Snapshot>> {
    MIRROR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[cfg(feature = "preview")]
fn mirror_load(input: &str) -> Result<Value, String> {
    let mut snapshot: astral_mirror::Snapshot = read(input)?;
    snapshot
        .people
        .entry(astral_mirror::ME.to_owned())
        .or_insert_with(|| astral_mirror::Person {
            name: PREVIEW_USER.to_owned(),
            ..astral_mirror::Person::default()
        });
    let channels: Vec<Value> = snapshot
        .channels
        .iter()
        .filter(|channel| snapshot.messages.contains_key(&channel.id))
        .map(|channel| json!({ "id": channel.id, "writable": channel.writable }))
        .collect();
    let texts: std::collections::BTreeMap<&str, &str> = snapshot
        .messages
        .values()
        .flatten()
        .map(|message| (message.id.as_str(), message.content.as_str()))
        .collect();
    let summary = json!({
        "texts": texts,
        "revision": MIRROR_REVISION.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1,
        "opening": astral_mirror::opening_channel(&snapshot),
        "channels": channels,
    });
    *MIRROR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::sync::Arc::new(snapshot));
    Ok(summary)
}

#[cfg(feature = "preview")]
fn mirror_batch(
    tree: &Value,
    names: &[Option<String>],
    view: &astral_mirror::View,
) -> Option<Vec<u8>> {
    let snapshot = mirror_snapshot()?;
    astral_mirror::compose(tree, names, &snapshot, view)
}

#[cfg(feature = "preview")]
static PLUGIN_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(feature = "preview")]
static PREPARED_SCREENS: std::sync::Mutex<std::collections::BTreeMap<String, PreparedScreen>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(feature = "preview")]
fn prepared_screens()
-> std::sync::MutexGuard<'static, std::collections::BTreeMap<String, PreparedScreen>> {
    PREPARED_SCREENS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(feature = "preview")]
fn bump_plugin_generation() {
    PLUGIN_GENERATION.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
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
static CORE_UPDATES: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "preview")]
const MAX_CORE_UPDATES: usize = 256;

#[cfg(feature = "preview")]
fn core_updates() -> std::sync::MutexGuard<'static, Vec<Vec<u8>>> {
    CORE_UPDATES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(feature = "preview")]
static PLUGINS_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "preview")]
fn plugins_start(input: &str) -> Result<Value, String> {
    use astral_core::lua::host::{self as lua_host, Config};
    use std::sync::atomic::Ordering;
    let request: PluginsRequest = read(input)?;
    let started = PLUGINS_STARTED.swap(true, Ordering::AcqRel);
    core_updates().clear();
    bump_plugin_generation();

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
    let pending = astral_core::app::pending_updates();
    let updated = !pending.is_empty();

    if updated {
        bump_plugin_generation();
        let mut updates = core_updates();

        if updates.len() >= MAX_CORE_UPDATES {
            updates.remove(0);
        }

        updates.push(pending);
    }

    json!({ "updated": updated, "events": take_events() })
}

#[cfg(feature = "preview")]
mod discord_seed {
    use serde_json::{Map, Value, json};
    use std::collections::BTreeMap;

    const DATA_DIRECTORY: &str = "/discord";
    const FIRST_USER_ID: u64 = 1_300_000_000_000_000_000;

    const TABLES: [&str; 8] = [
        "users",
        "guilds",
        "channels",
        "members",
        "messages",
        "relationships",
        "user_guild_settings",
        "channel_overwrites",
    ];

    #[derive(Default)]
    struct Seen {
        guild: Option<(String, String)>,
        channels: Vec<(String, String)>,
        authors: Vec<(String, String)>,
        contents: BTreeMap<String, String>,
        me: Option<String>,
    }

    fn identifier(node: &Value) -> &str {
        node["props"]["accessibilityId"].as_str().unwrap_or("")
    }

    fn text_of(node: &Value) -> String {
        let mut text = node["props"]["text"].as_str().unwrap_or("").to_owned();

        for span in node["props"]["spans"].as_array().into_iter().flatten() {
            text.push_str(span["text"].as_str().unwrap_or(""));
        }

        for child in node["children"].as_array().into_iter().flatten() {
            text.push_str(&text_of(child));
        }

        text
    }

    fn suffix<'a>(id: &'a str, prefix: &str) -> Option<&'a str> {
        id.strip_prefix(prefix)
            .filter(|rest| rest.bytes().all(|byte| byte.is_ascii_digit()) && !rest.is_empty())
    }

    fn visit(node: &Value, seen: &mut Seen) {
        let id = identifier(node);
        let text = || text_of(node).trim().to_owned();

        if let Some(guild) = suffix(id, "navigation.server:") {
            if seen.guild.is_none() {
                seen.guild = Some((guild.to_owned(), String::new()));
            }
        } else if let Some(channel) = suffix(id, "navigation.channel:") {
            if !seen.channels.iter().any(|(known, _)| known == channel) {
                seen.channels.push((channel.to_owned(), text()));
            }
        } else if let Some(message) = suffix(id, "message.author:") {
            if !seen.authors.iter().any(|(known, _)| known == message) {
                seen.authors.push((message.to_owned(), text()));
            }
        } else if let Some(message) = suffix(id, "message.content:") {
            let content = text();

            if !content.is_empty() || !seen.contents.contains_key(message) {
                seen.contents.insert(message.to_owned(), content);
            }
        } else if id == "guild.menu" {
            if let Some((_, name)) = seen.guild.as_mut() {
                *name = text().lines().next().unwrap_or("").to_owned();
            }
        } else if id == "you-bar-card" && seen.me.is_none() {
            seen.me = text()
                .lines()
                .next()
                .map(str::to_owned)
                .filter(|name| !name.is_empty());
        }

        for child in node["children"].as_array().into_iter().flatten() {
            visit(child, seen);
        }
    }

    fn key(id: &str) -> String {
        format!("{}{id}", "0".repeat(20 - id.len().min(20)))
    }

    fn user(id: &str, name: &str) -> Value {
        json!({ "id": id, "username": name.to_lowercase().replace(' ', "_"), "global_name": name })
    }

    fn insert(
        database: &astral_core::support::sqlite_api::Database,
        table: &str,
        key: &str,
        value: &Value,
    ) {
        let value = value.to_string();
        let mut statement = database.prepare(
            &format!("INSERT OR REPLACE INTO {table} (k, v) VALUES (?, ?)"),
            &[key.as_bytes(), value.as_bytes()],
        );
        statement.step();
    }

    pub fn seed(names: Vec<Option<String>>, batches: &[Vec<u8>]) -> Result<Value, String> {
        use astral_core::support::sqlite_api::{self as sqlite, Database};
        let mut seen = Seen::default();
        astral_core::wire::replay::visit_states(names, batches, |tree| visit(tree, &mut seen));
        let channel = &astral_core::wire::ids::current_channel().to_string();
        let me_name = seen
            .me
            .clone()
            .unwrap_or_else(|| super::PREVIEW_USER.to_owned());
        let mut users: BTreeMap<String, String> = BTreeMap::new();
        let mut next = FIRST_USER_ID;

        let mut user_id = |name: &str, users: &mut BTreeMap<String, String>| {
            users
                .entry(name.to_owned())
                .or_insert_with(|| {
                    next += 1;
                    next.to_string()
                })
                .clone()
        };

        let me = user_id(&me_name, &mut users);
        let (guild, guild_name) = seen.guild.clone().unwrap_or_default();
        let store = format!("{DATA_DIRECTORY}/store/{me}");
        std::fs::create_dir_all(&store)
            .map_err(|error| format!("Failed to create {store}: {error}"))?;
        let path = format!("{store}/cache.sqlite");
        let _ = std::fs::remove_file(&path);
        let database = Database::open(&path, sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE)
            .ok_or_else(|| format!("Failed to open {path}"))?;

        for table in TABLES {
            database.execute(&format!(
                "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
            ));
        }

        if !guild.is_empty() {
            insert(
                &database,
                "guilds",
                &key(&guild),
                &json!({ "id": guild, "properties": { "id": guild, "name": guild_name, "owner_id": me }, "roles": [] }),
            );
        }

        for (id, name) in &seen.channels {
            insert(
                &database,
                "channels",
                &format!("{}:{}", key(&guild), key(id)),
                &json!({ "id": id, "name": name, "type": 0, "guild_id": guild }),
            );
        }

        let mut author = me_name.clone();
        let mut messages = Vec::new();
        let mut ids: Vec<&String> = seen.contents.keys().collect();

        for (id, _) in &seen.authors {
            if !seen.contents.contains_key(id) {
                ids.push(id);
            }
        }

        ids.sort();
        ids.dedup();
        let named: BTreeMap<&String, &String> =
            seen.authors.iter().map(|(id, name)| (id, name)).collect();

        for id in ids {
            if let Some(name) = named.get(id).filter(|name| !name.is_empty()) {
                author.clone_from(name);
            }

            let author_id = user_id(&author, &mut users);
            let content = seen.contents.get(id).cloned().unwrap_or_default();
            insert(
                &database,
                "messages",
                &format!("{}:{}", key(channel), key(id)),
                &json!({ "id": id, "channel_id": channel, "guild_id": guild, "author": user(&author_id, &author), "content": content, "type": 0 }),
            );
            messages.push(id.clone());
        }

        for (name, id) in &users {
            insert(&database, "users", &key(id), &user(id, name));

            if !guild.is_empty() {
                insert(
                    &database,
                    "members",
                    &format!("{}:{}", key(&guild), key(id)),
                    &json!({ "user_id": id, "roles": [] }),
                );
            }
        }

        drop(database);
        astral_core::discord::cache::set_data_directory(DATA_DIRECTORY);
        astral_core::discord::cache::set_current_user(&me);
        let mut summary = Map::new();
        summary.insert("me".into(), json!(me));
        summary.insert("guild".into(), json!(guild));
        summary.insert("users".into(), json!(users.len()));
        summary.insert("messages".into(), json!(messages.len()));
        summary.insert("channels".into(), json!(seen.channels.len()));
        Ok(Value::Object(summary))
    }
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct SeedRequest {
    name: String,
    through: Option<usize>,
    mirror: Option<astral_mirror::View>,
}

#[cfg(feature = "preview")]
fn discord_seed(input: &str) -> Result<Value, String> {
    let request: SeedRequest = read(input)?;
    let screen = loaded_screen(&request.name)?;
    let names = &screen.properties;
    let through = request.through.unwrap_or(screen.batches.len());
    let mut batches = screen.batches[..through.min(screen.batches.len())].to_vec();

    if let Some(view) = request.mirror {
        let rendered = astral_core::wire::replay::render_batches(names.clone(), &batches);
        batches.extend(mirror_batch(&rendered["tree"], names, &view));
        astral_core::wire::ids::wire_set_current_channel(view.channel.parse().unwrap_or_default());
    }

    discord_seed::seed(names.clone(), &batches)
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct AuditedUi {
    kind: String,
    spec: Value,
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct UiAuditRequest {
    source: String,
    ui: Vec<AuditedUi>,
}

#[cfg(feature = "preview")]
fn quoted_line(source: &str, needle: &str) -> Option<usize> {
    let wanted = [format!("\"{needle}\""), format!("'{needle}'")];

    source
        .lines()
        .position(|line| wanted.iter().any(|quoted| line.contains(quoted.as_str())))
        .map(|index| index + 1)
}

#[cfg(feature = "preview")]
fn opening_line(source: &str, kind: &str) -> usize {
    let call = format!("astral.ui.{kind}");

    source
        .lines()
        .position(|line| line.contains(call.as_str()))
        .map_or(1, |index| index + 1)
}

#[cfg(feature = "preview")]
fn ui_audit(input: &str) -> Result<Value, String> {
    let request: UiAuditRequest = read(input)?;
    let mut problems = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    for ui in &request.ui {
        for finding in astral_core::app::ui_audit::audit(&ui.kind, &ui.spec)? {
            let line = finding
                .needle
                .as_deref()
                .and_then(|needle| quoted_line(&request.source, needle))
                .unwrap_or_else(|| opening_line(&request.source, &ui.kind));

            if seen.insert((line, finding.message.clone())) {
                problems.push(json!({
                    "line": line,
                    "severity": "warning",
                    "message": format!("accessibility: {}", finding.message),
                }));
            }
        }
    }

    Ok(Value::Array(problems))
}

#[cfg(feature = "preview")]
fn phoenix_preview(input: &str) -> Result<Value, String> {
    let request: PreviewRequest = read(input)?;
    let node = astral_core::app::phoenix_preview::node(&request.kind, &request.spec)?;
    Ok(astral_core::app::phoenix_preview::to_json(&node))
}

#[cfg(feature = "preview")]
static LOTTIES: std::sync::Mutex<Vec<astral_graphics::lottie::Animation>> =
    std::sync::Mutex::new(Vec::new());

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct LottieLoad {
    bytes: String,
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct LottieFrame {
    id: usize,
    frame: f64,
    width: u16,
    height: u16,
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct DrawRequest {
    tree: astral_layout::Tree,
    frames: std::collections::BTreeMap<String, astral_layout::Frame>,
}

#[cfg(feature = "preview")]
fn lottie_load(input: &str) -> Result<Value, String> {
    use base64::Engine;

    let request: LottieLoad = read(input)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(request.bytes)
        .map_err(|error| format!("The Lottie bytes are not base64: {error}"))?;
    let animation = astral_graphics::lottie::Animation::load(&bytes)?;
    let (width, height) = animation.size();
    let frames = animation.frames();
    let rate = animation.frame_rate();
    let mut lotties = LOTTIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    lotties.push(animation);

    Ok(json!({
        "id": lotties.len() - 1,
        "width": width,
        "height": height,
        "start": frames.start,
        "end": frames.end,
        "rate": rate,
    }))
}

#[cfg(feature = "preview")]
fn lottie_frame(input: &str) -> Result<Value, String> {
    use base64::Engine;

    let request: LottieFrame = read(input)?;
    let mut lotties = LOTTIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let animation = lotties
        .get_mut(request.id)
        .ok_or_else(|| format!("The Lottie animation {} is not loaded", request.id))?;
    let png = animation.png(request.frame, request.width, request.height)?;

    Ok(Value::String(
        base64::engine::general_purpose::STANDARD.encode(png),
    ))
}

const BINARY_MODE: &CStr = c"b";
const MAX_BYTECODE_LOADS: u64 = 64;

unsafe extern "C-unwind" fn collect_bytecode(
    _: State,
    data: *const c_void,
    size: usize,
    into: *mut c_void,
) -> c_int {
    if !data.is_null() && size > 0 {
        let into = unsafe { &mut *into.cast::<Vec<u8>>() };
        into.extend_from_slice(unsafe { core::slice::from_raw_parts(data.cast::<u8>(), size) });
    }

    0
}

unsafe fn load_chunk(state: State, bytes: &[u8], mode: &CStr) -> Result<(), String> {
    let status = unsafe {
        luaL_loadbufferx(
            state,
            bytes.as_ptr().cast(),
            bytes.len(),
            CHUNK_NAME.as_ptr(),
            mode.as_ptr(),
        )
    };

    if status == LUA_OK {
        return Ok(());
    }

    Err(unsafe { top_text(state) }.unwrap_or_else(|| "unknown error".to_owned()))
}

unsafe fn compile_and_load(state: State, source: &str, loads: u64) -> Result<Value, String> {
    unsafe {
        load_chunk(state, source.as_bytes(), TEXT_MODE)?;
        let mut bytecode = Vec::new();
        lua_dump(
            state,
            collect_bytecode,
            (&mut bytecode as *mut Vec<u8>).cast(),
            1,
        );
        lua_settop(state, 0);

        for _ in 0..loads.min(MAX_BYTECODE_LOADS) {
            load_chunk(state, &bytecode, BINARY_MODE)?;
            lua_settop(state, 0);
        }

        Ok(json!({ "source": source.len(), "bytecode": bytecode.len() }))
    }
}

fn bytecode(input: &str) -> Result<Value, String> {
    #[derive(Deserialize)]
    struct Request {
        source: String,
        #[serde(default)]
        loads: u64,
    }

    let request: Request = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let state = unsafe { luaL_newstate() };

    if state.is_null() {
        return Err("out of memory".into());
    }

    let result = unsafe { compile_and_load(state, &request.source, request.loads) };
    unsafe { lua_close(state) };

    result
}

fn manifest_lint(input: &str) -> Result<Value, String> {
    #[derive(Deserialize)]
    struct Request {
        kind: String,
        folder: String,
        text: String,
    }

    let request: Request = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let kind = match request.kind.as_str() {
        "plugin" => AddonKind::Plugin,
        "theme" => AddonKind::Theme,
        _ => AddonKind::Pack,
    };

    json_value(&manifest_problems(kind, &request.folder, &request.text))
}

fn utf16_offsets(source: &str) -> Vec<usize> {
    let mut offsets = vec![0; source.len() + 1];
    let mut units = 0;

    for (index, character) in source.char_indices() {
        offsets[index] = units;
        units += character.len_utf16();
    }

    offsets[source.len()] = units;
    offsets
}

fn highlight(source: &str) -> Vec<(usize, usize, &'static str)> {
    let offsets = utf16_offsets(source);

    astral_tree_sitter_pluto::highlight(source)
        .into_iter()
        .map(|span| (offsets[span.start], offsets[span.end], span.name))
        .collect()
}

fn tool(name: &str, input: &str) -> Result<Value, String> {
    match name {
        "format" => Ok(Value::String(format::format(&astral_lint::consts::fix(
            input,
        )))),
        "bytecode" => bytecode(input),
        "manifest_lint" => manifest_lint(input),
        "markdown" => json_value(&astral_markdown::parse(input)),
        "qr" => qr::svg(input).map(Value::String),
        "git_blob_id" => Ok(Value::String(astral_lint::repo_sync::blob_id(input))),
        "sync_plan" => read::<astral_lint::repo_sync::SyncState>(input)
            .and_then(|state| json_value(&astral_lint::repo_sync::plan(&state))),
        "native_insert" => read::<(String, serde_json::Map<String, Value>)>(input)
            .map(|(kind, props)| Value::String(astral_lint::native_insert::lua(&kind, &props))),
        "tap_macro" => read::<Vec<tap_macro::RecordedTap>>(input)
            .map(|taps| Value::String(tap_macro::skeleton(&taps))),
        "diff" => serde_json::from_str::<(String, String)>(input)
            .map_err(|error| error.to_string())
            .and_then(|(before, after)| json_value(&astral_lint::diff::lines(&before, &after))),
        "indent_after" => Ok(Value::String(format::indent_after(input))),
        "indent_of" => indent_of(input),
        "lint" => lint(input),
        "highlight" => json_value(&highlight(input)),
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
        "ui_audit" => ui_audit(input),
        #[cfg(feature = "preview")]
        "phoenix_sheet" => {
            read::<Value>(input).map(|spec| astral_core::app::phoenix_preview::sheet_json(&spec))
        }
        #[cfg(feature = "preview")]
        "phoenix_layout" => read::<astral_layout::Request>(input)
            .and_then(|request| json_value(&astral_layout::layout(&request))),
        #[cfg(feature = "preview")]
        "phoenix_labels" => read::<astral_layout::Tree>(input)
            .and_then(|tree| serde_json::to_value(astral_layout::draw::labels(&tree)).map_err(|error| error.to_string())),
        #[cfg(feature = "preview")]
        "phoenix_draw" => read::<DrawRequest>(input).and_then(|request| {
            json_value(&astral_layout::draw::draw(&request.tree, &request.frames))
        }),
        #[cfg(feature = "preview")]
        "lottie_load" => lottie_load(input),
        #[cfg(feature = "preview")]
        "lottie_frame" => lottie_frame(input),
        #[cfg(feature = "preview")]
        "wire_replay" => wire_replay(input),
        #[cfg(feature = "preview")]
        "screen_render" => screen_render(input),
        #[cfg(feature = "preview")]
        "mirror_load" => mirror_load(input),
        #[cfg(feature = "preview")]
        "screen_components" => screen_components(input),
        #[cfg(feature = "preview")]
        "wire_diff" => wire_diff(input),
        #[cfg(feature = "preview")]
        "plugins_start" => plugins_start(input),
        #[cfg(feature = "preview")]
        "plugins_pump" => Ok(plugins_pump()),
        #[cfg(feature = "preview")]
        "discord_seed" => discord_seed(input),
        #[cfg(feature = "preview")]
        "phone_start" => phone::start(input),
        #[cfg(feature = "preview")]
        "phone_boot" => phone::boot(),
        #[cfg(feature = "preview")]
        "phone_style" => phone::style(input),
        #[cfg(feature = "preview")]
        "phone_act" => phone::act(input),
        #[cfg(feature = "preview")]
        "phone_facts" => phone::facts(),
        #[cfg(feature = "preview")]
        "phone_event" => phone::event(input),
        #[cfg(feature = "preview")]
        "phone_tick" => phone::tick(input),
        #[cfg(feature = "preview")]
        "phone_complete" => phone::complete(input),
        #[cfg(feature = "preview")]
        "phone_dev" => phone::dev(input),
        #[cfg(feature = "preview")]
        "phone_gateway" => phone::gateway(input),
        "api_entries" => Ok(Value::Array(
            astral_lsp::api_entries(input)
                .into_values()
                .map(|entry| {
                    json!({ "path": entry.path, "kind": entry.kind, "detail": entry.detail, "doc": entry.doc })
                })
                .collect(),
        )),
        "outline" => Ok(Value::Array(astral_lsp::document_symbols(input))),
        "enum_literals" => Ok(Value::Array(
            enums::sdk_literals(input, enums::LITERAL_ENUMS)
                .into_iter()
                .map(|literal| json!([literal.value, literal.member]))
                .collect(),
        )),
        "toml_parse" => toml_json::parse(input),
        "toml_stringify" => toml_stringify(input),
        "flow_read" => json_value(&astral_lint::flow::read(input)?),
        "flow_apply" => flow_apply(input),
        "flow_palette" => json_value(&astral_lint::flow::palette()),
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

#[cfg(feature = "bench")]
mod bench;
#[cfg(feature = "preview")]
mod phone;
mod qr;
mod tap_macro;

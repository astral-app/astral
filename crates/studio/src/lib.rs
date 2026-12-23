use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

use astral_addon_rules::{AddonKind, manifest_problems};
use astral_lint::enums::{self, EnumLiteral};
use astral_lint::format;
use astral_lint::lint::{ApiEntries, LintInput, Problem};
use astral_lint::place::{Want, place};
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
const COST_GRAIN: c_int = 100;
const TEST_BUDGET: c_int = 1_000_000_000;
const TEST_RUNAWAY: &CStr = c"stopped after 1000000000 instructions; does the test loop forever?";
const CHUNK_NAME: &CStr = c"=studio";
const MAIN_CHUNK: &CStr = c"=main.lua";
const TEXT_MODE: &CStr = c"t";

unsafe extern "C-unwind" {
    fn luaL_newstate() -> State;
    fn lua_close(state: State);
    fn luaL_requiref(state: State, name: *const c_char, open: OpenLibrary, global: c_int);
    fn lua_settop(state: State, index: c_int);
    fn lua_pushlstring(state: State, text: *const c_char, length: usize) -> *const c_char;
    fn lua_sethook(state: State, hook: Hook, mask: c_int, count: c_int);
    #[link_name = "luaL_loadbufferx"]
    fn pluto_loadbufferx(
        state: State,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_pushstring(state: State, text: *const c_char) -> *const c_char;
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
    fn luaopen_url(state: State) -> c_int;
    fn luaopen_xml(state: State) -> c_int;
    fn luaopen_bigint(state: State) -> c_int;
    fn luaopen_buffer(state: State) -> c_int;
}

#[allow(non_snake_case)]
unsafe fn luaL_loadbufferx(
    state: State,
    buffer: *const c_char,
    size: usize,
    name: *const c_char,
    mode: *const c_char,
) -> c_int {
    let source = unsafe { core::slice::from_raw_parts(buffer.cast::<u8>(), size) };
    if let Err(message) = astral_lua::bytecode_check::check(source) {
        unsafe { lua_pushlstring(state, message.as_ptr().cast(), message.len()) };
        return astral_lua::bytecode_check::ERRSYNTAX;
    }
    let name_text = unsafe { CStr::from_ptr(name) };
    let mode_text = unsafe { CStr::from_ptr(mode) };
    if let Some(bytecode) = astral_lua::compiler::compile_text(source, name_text, mode_text) {
        return unsafe {
            pluto_loadbufferx(
                state,
                bytecode.as_ptr().cast(),
                bytecode.len(),
                name,
                BINARY_MODE.as_ptr(),
            )
        };
    }
    let desugared = astral_lua::fn_keyword::desugar(source);

    let status = unsafe {
        pluto_loadbufferx(
            state,
            desugared.as_ptr().cast(),
            desugared.len(),
            name,
            mode,
        )
    };

    if status != 0 && matches!(desugared, std::borrow::Cow::Owned(_)) {
        unsafe { restore_error(state, source) };
    }

    status
}

unsafe fn restore_error(state: State, source: &[u8]) {
    let mut length = 0;
    let text = unsafe { lua_tolstring(state, -1, &mut length) };
    if text.is_null() {
        return;
    }
    let message = unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) };
    let restored =
        astral_lua::fn_keyword::restore_message(&String::from_utf8_lossy(message), source);
    unsafe {
        lua_settop(state, -2);
        lua_pushlstring(state, restored.as_ptr().cast(), restored.len());
    }
}

unsafe extern "C-unwind" fn open_base64(state: State) -> c_int {
    unsafe { astral_lua::codecs::open_base64(state.cast()) }
}

unsafe extern "C-unwind" fn open_base32(state: State) -> c_int {
    unsafe { astral_lua::codecs::open_base32(state.cast()) }
}

unsafe extern "C-unwind" fn open_crypto(state: State) -> c_int {
    unsafe { astral_lua::codecs::crypto::open_crypto(state.cast()) }
}

const LIBRARIES: [(&CStr, OpenLibrary); 13] = [
    (c"_G", luaopen_base),
    (c"table", luaopen_table),
    (c"string", luaopen_string),
    (c"math", luaopen_math),
    (c"utf8", luaopen_utf8),
    (c"coroutine", luaopen_coroutine),
    (c"base64", open_base64),
    (c"base32", open_base32),
    (c"crypto", open_crypto),
    (c"url", luaopen_url),
    (c"xml", luaopen_xml),
    (c"bigint", luaopen_bigint),
    (c"buffer", luaopen_buffer),
];

static mut REPLY: Option<CString> = None;

unsafe extern "C-unwind" fn stop_runaway(state: State, _: *mut c_void) {
    unsafe {
        lua_pushstring(state, TEST_RUNAWAY.as_ptr());
        lua_error(state);
    }
}

static EXECUTED: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);
unsafe extern "C-unwind" fn count_instructions(state: State, record: *mut c_void) {
    let grain = COST_GRAIN as u64;
    let executed = EXECUTED.fetch_add(grain, Ordering::Relaxed) + grain;

    if executed >= BUDGET.load(Ordering::Relaxed) {
        unsafe { stop_runaway(state, record) };
    }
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

unsafe fn run(state: State, harness: &CStr, source: *const c_char) -> String {
    unsafe {
        for (name, open) in LIBRARIES {
            luaL_requiref(state, name.as_ptr(), open, 1);
            lua_settop(state, -2);
        }

        astral_lua::host::test_globals::install(state.cast());

        EXECUTED.store(0, Ordering::Relaxed);
        BUDGET.store(TEST_BUDGET as u64, Ordering::Relaxed);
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

#[unsafe(no_mangle)]
unsafe extern "C" fn studio_test(harness: *const c_char, source: *const c_char) -> *const c_char {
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
extern "C" fn studio_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
unsafe extern "C" fn studio_free(pointer: *mut u8, size: usize) {
    unsafe { drop(Vec::from_raw_parts(pointer, 0, size)) };
}

#[derive(serde::Deserialize)]
struct PlaceRequest {
    source: String,
    offset: usize,
    wants: Vec<Want>,
}

fn place_edit(input: &str) -> Result<Value, String> {
    let request: PlaceRequest = serde_json::from_str(input).map_err(|error| error.to_string())?;

    Ok(
        match place(&request.source, request.offset, &request.wants) {
            Ok(placed) => json!(placed),
            Err(refusal) => json!({ "refused": refusal.to_string() }),
        },
    )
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

#[derive(Deserialize)]
struct CostRequest {
    source: String,
    costs: Vec<astral_lint::costs::StageCost>,
}

fn cost_hints(input: &str) -> Result<Value, String> {
    let request: CostRequest = read(input)?;
    let hints = astral_lint::costs::cost_hints(&request.source, &request.costs);
    Ok(Value::Array(hints.iter().map(Problem::to_json).collect()))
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
#[derive(serde::Deserialize)]
struct ScreenRequest {
    name: String,
    through: usize,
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
    phone::add_screen(name, bytes)?;
    Ok(summary)
}

#[cfg(feature = "preview")]
#[unsafe(no_mangle)]
unsafe extern "C" fn studio_load_screen(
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
fn screen_components(input: &str) -> Result<Value, String> {
    let request: ScreenRequest = read(input)?;
    let screen = loaded_screen(&request.name)?;
    let through = request.through.min(screen.batches.len());
    let rendered = astral_core::wire::replay::render_batches(
        screen.properties.clone(),
        &screen.batches[..through],
    );

    Ok(astral_core::wire::gallery::components(
        &rendered["tree"],
        &request.name,
    ))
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
#[derive(serde::Deserialize)]
struct TouchTargetsRequest {
    tree: astral_layout::Tree,
    frames: std::collections::BTreeMap<String, astral_layout::Frame>,
    minimum: f32,
}

#[cfg(feature = "preview")]
fn touch_targets(input: &str) -> Result<Value, String> {
    let request: TouchTargetsRequest = read(input)?;
    let found =
        astral_layout::targets::small_targets(&request.tree, &request.frames, request.minimum);
    serde_json::to_value(found).map_err(|error| error.to_string())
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
    #[serde(default)]
    inspected: bool,
}

#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct LayersRequest {
    #[serde(flatten)]
    drawn: DrawRequest,
    offsets: Vec<[f32; 2]>,
}

#[cfg(feature = "preview")]
fn phoenix_layers(input: &str) -> Result<Value, String> {
    let LayersRequest { drawn, offsets } = read(input)?;
    let drawing = astral_layout::draw::draw(&drawn.tree, &drawn.frames);
    let [_, _, width, height] = drawn.frames.get("").copied().unwrap_or_default();

    json_value(&astral_layout::layers::layers(
        &drawing,
        [width, height],
        &offsets,
    ))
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
            MAIN_CHUNK.as_ptr(),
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

const API_SOURCE: &str = include_str!("../../lua/src/lib.rs");
const API_VERSION_START: &str = "ApiVersion::new(";

fn api_version() -> Option<String> {
    let (_, rest) = API_SOURCE.split_once(API_VERSION_START)?;
    let (numbers, _) = rest.split_once(')')?;

    Some(
        numbers
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("."),
    )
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

    let mut problems = manifest_problems(kind, &request.folder, &request.text);
    problems.extend(astral_lua::plugins::capability::manifest_problems(
        &request.text,
    ));

    json_value(&problems)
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

    astral_lint::syntax::concrete::highlight(source)
        .into_iter()
        .map(|span| (offsets[span.start], offsets[span.end], span.name))
        .collect()
}

fn tool(name: &str, input: &str) -> Result<Value, String> {
    match name {
        "format" => Ok(Value::String(format::format(&astral_lint::consts::fix(
            input,
        )))),
        "place_edit" => place_edit(input),
        "api_versions" => Ok(json!(astral_lsp::introduced::versions())),
        "api_needed" => Ok(json!(astral_lsp::introduced::needed(input))),
        "api_version" => Ok(json!(api_version())),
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
        "cost_hints" => cost_hints(input),
        "selector_calls" => read::<selector::Clicked>(input).and_then(|clicked| json_value(&selector::calls(&clicked))),
        "highlight" => json_value(&highlight(input)),
        "text_measure" => text::measure(input),
        "text_wrap" => text::wrap(input),
        "text_pack_font" => text::pack_font(input),
        "text_glyphs" => text::glyphs(input),
        "glyph_field" => text::field(input),
        "clip_start" => read(input).and_then(|start| clip::start(&start)),
        "clip_frame" => read(input).and_then(|frame| clip::frame(&frame)),
        "clip_finish" => clip::finish(),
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
        "touch_targets" => touch_targets(input),
        #[cfg(feature = "preview")]
        "phoenix_sheet" => {
            read::<Value>(input).map(|spec| astral_core::app::phoenix_preview::sheet_json(&spec))
        }
        #[cfg(feature = "preview")]
        "phoenix_layout" => read::<astral_layout::Request>(input)
            .and_then(|request| json_value(&astral_layout::layout(&request))),
        #[cfg(feature = "preview")]
        "phoenix_shown" => read::<Value>(input).and_then(|node| {
            serde_json::from_value::<astral_layout::Tree>(node.clone())
                .map(|tree| astral_layout::shown::shown(&tree, &node))
                .map_err(|error| error.to_string())
        }),
        #[cfg(feature = "preview")]
        "phoenix_styles" => read::<astral_layout::Tree>(input)
            .and_then(|tree| json_value(&astral_layout::css::styles(&tree))),
        #[cfg(feature = "preview")]
        "phoenix_labels" => read::<astral_layout::Tree>(input)
            .and_then(|tree| serde_json::to_value(astral_layout::draw::labels(&tree)).map_err(|error| error.to_string())),
        #[cfg(feature = "preview")]
        "phoenix_draw" => read::<DrawRequest>(input).and_then(|request| {
            let draw = if request.inspected {
                astral_layout::draw::draw_inspected
            } else {
                astral_layout::draw::draw
            };

            json_value(&draw(&request.tree, &request.frames))
        }),
        #[cfg(feature = "preview")]
        "phoenix_layers" => phoenix_layers(input),
        #[cfg(feature = "preview")]
        "lottie_load" => lottie_load(input),
        #[cfg(feature = "preview")]
        "lottie_frame" => lottie_frame(input),
        #[cfg(feature = "preview")]
        "wire_replay" => wire_replay(input),
        #[cfg(feature = "preview")]
        "screen_components" => screen_components(input),
        #[cfg(feature = "preview")]
        "wire_diff" => wire_diff(input),
        #[cfg(feature = "preview")]
        "phone_start" => phone::start(input),
        #[cfg(feature = "preview")]
        "phone_boot" => phone::boot(),
        #[cfg(feature = "preview")]
        "phone_style" => phone::style(input),
        #[cfg(feature = "preview")]
        "phone_build_palette" => phone::build_palette(input),
        #[cfg(feature = "preview")]
        "phone_act" => phone::act(input),
        #[cfg(feature = "preview")]
        "phone_facts" => phone::facts(),
        #[cfg(feature = "preview")]
        "phone_crawl" => phone::crawl(input),
        #[cfg(feature = "preview")]
        "phone_hunt" => phone::hunt(input),
        #[cfg(feature = "preview")]
        "phone_silence" => phone::silence(input),
        #[cfg(feature = "preview")]
        "phone_contrast" => phone::contrast(),
        #[cfg(feature = "preview")]
        "net_answer" => phone::net_answer(input),
        #[cfg(feature = "preview")]
        "phone_view_as" => phone::view_as(input),
        #[cfg(feature = "preview")]
        "phone_journal" => phone::journal(input),
        #[cfg(feature = "preview")]
        "phone_bridge" => phone::bridge(input),
        #[cfg(feature = "preview")]
        "phone_keyboard" => phone::keyboard(input),
        #[cfg(feature = "preview")]
        "phone_why" => phone::why(input),
        #[cfg(feature = "preview")]
        "phone_event" => phone::event(input),
        #[cfg(feature = "preview")]
        "phone_tick" => phone::tick(input),
        #[cfg(feature = "preview")]
        "phone_complete" => phone::complete(input),
        #[cfg(feature = "preview")]
        "phone_dev" => phone::dev(input),
        #[cfg(feature = "preview")]
        "phone_data_package" => phone::data_package(input),
        #[cfg(feature = "preview")]
        "phone_har" => phone::har(input),
        #[cfg(feature = "preview")]
        "phone_chaos" => phone::chaos(input),
        #[cfg(feature = "preview")]
        "phone_crowd" => phone::crowd(input),
        #[cfg(feature = "preview")]
        "phone_line" => phone::line(input),
        #[cfg(feature = "preview")]
        "drive_steps" => read::<Value>(input).map(|recording| Value::from(astral_core::app::drive::steps(&recording))),
        "api_entries" => Ok(Value::Array(
            astral_lsp::api_entries(input)
                .into_values()
                .map(|entry| {
                    json!({ "path": entry.path, "kind": entry.kind, "detail": entry.detail, "doc": entry.doc })
                })
                .collect(),
        )),
        "outline" => Ok(Value::Array(astral_lsp::document_symbols(input))),
        "language_server" => language_server::answer(input),
        "enum_literals" => Ok(Value::Array(
            enums::sdk_literals(input, enums::LITERAL_ENUMS)
                .into_iter()
                .map(|literal| json!([literal.value, literal.member]))
                .collect(),
        )),
        "addon_signature_message" => addon_signing::signature_message(input),
        "addon_signature_document" => addon_signing::signature_document(input),
        "catalog_with_addon" => addon_signing::catalog_with_addon(input),
        "toml_parse" => toml_json::parse(input),
        "toml_stringify" => toml_stringify(input),
        "flow_read" => json_value(&astral_lint::flow::read(input)?),
        "flow_apply" => flow_apply(input),
        "flow_palette" => json_value(&astral_lint::flow::palette()),
        _ => Err(format!("unknown tool {name}")),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn studio_tool(name: *const c_char, input: *const c_char) -> *const c_char {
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

mod addon_signing;
mod ask;
#[cfg(feature = "bench")]
mod bench;
mod clip;
#[cfg_attr(not(feature = "preview"), allow(dead_code))]
mod held_request;
mod language_server;
#[cfg(feature = "preview")]
mod phone;
#[cfg_attr(not(feature = "preview"), allow(dead_code))]
mod phone_effects;
mod qr;
mod selector;
mod tap_macro;
mod text;

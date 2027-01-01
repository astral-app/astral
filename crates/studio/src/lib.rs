use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

use astral_addon_rules::{AddonKind, bundle, manifest_problems};
use astral_lint::enums::{self, EnumLiteral};

#[cfg(feature = "preview")]
use astral_lint::lint::Severity;

use astral_lint::lint::{ApiEntries, LintInput, Problem};
use astral_lint::place::{Placed, Want, place};
use astral_lint::syntax;
use astral_lua::api::{Flow, HookMask, HostFunction, Mode};
use astral_lua::handle::{Lua, OwnedLua};
use astral_lua::{codecs, libraries};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const COST_GRAIN: u32 = 100;
const TEST_BUDGET: u64 = 1_000_000_000;
const TEST_RUNAWAY: &str = "stopped after 1000000000 instructions; does the test loop forever?";
const CHUNK_NAME: &str = "=studio";
const MAIN_CHUNK: &str = "=main.lua";

const LIBRARIES: [(&str, HostFunction); 7] = [
    ("base64", codecs::open_base64),
    ("base32", codecs::open_base32),
    ("crypto", codecs::crypto::open_crypto),
    ("url", codecs::url::open_url),
    ("xml", codecs::xml::open_xml),
    ("bigint", codecs::bigint::open_bigint),
    ("buffer", codecs::buffer::open_buffer),
];

static mut REPLY: Option<CString> = None;

static EXECUTED: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);

fn count_instructions() -> Result<Flow, String> {
    let grain = u64::from(COST_GRAIN);
    let executed = EXECUTED.fetch_add(grain, Ordering::Relaxed) + grain;

    if executed >= BUDGET.load(Ordering::Relaxed) {
        return Err(TEST_RUNAWAY.to_owned());
    }

    Ok(Flow::Continue)
}

fn error_text(lua: &Lua) -> String {
    lua.text(-1).unwrap_or_else(|| "unknown error".to_owned())
}

fn run(harness: &[u8], source: &[u8]) -> String {
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);
    lua.open_libraries(&LIBRARIES);
    astral_lua::host::test_globals::install(&mut lua);

    EXECUTED.store(0, Ordering::Relaxed);
    BUDGET.store(TEST_BUDGET, Ordering::Relaxed);
    let hook = lua.hook(|_, _| count_instructions());

    let mask = HookMask {
        count: COST_GRAIN,
        lines: false,
    };

    lua.set_hook(&hook, mask);

    if !lua.load(harness, CHUNK_NAME, Mode::Text) {
        return json!({ "error": error_text(&lua) }).to_string();
    }

    lua.push_bytes(source);

    if !lua.pcall(1, 1) {
        return json!({ "error": error_text(&lua) }).to_string();
    }

    lua.text(-1).unwrap_or_else(|| "{}".to_owned())
}

/// Hands the engine what it cannot load by itself.
fn prepare() {
    astral_data::give_to_tools();

    #[cfg(all(target_arch = "wasm32", feature = "preview"))]
    astral_text::faces_from(ask::page_face);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn studio_test(harness: *const c_char, source: *const c_char) -> *const c_char {
    prepare();
    let (harness, source) = unsafe { (CStr::from_ptr(harness), CStr::from_ptr(source)) };
    let reply = run(harness.to_bytes(), source.to_bytes());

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

#[derive(Serialize)]
#[serde(untagged)]
enum PlaceReply {
    Placed(Placed),
    Refused { refused: String },
}

fn place_edit(request: &PlaceRequest) -> PlaceReply {
    match place(&request.source, request.offset, &request.wants) {
        Ok(placed) => PlaceReply::Placed(placed),
        Err(refusal) => PlaceReply::Refused {
            refused: refusal.to_string(),
        },
    }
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
    /// The other files of the plugin, by their paths.
    #[serde(default)]
    files: BTreeMap<String, String>,
}

fn translations_in(files: &BTreeMap<String, String>) -> astral_lsp::toast_checks::Translations {
    files
        .iter()
        .filter(|(path, _)| Path::new(path).parent() == Some(Path::new("i18n")))
        .filter_map(|(path, text)| {
            Some((
                astral_lsp::workspace::locale_of(Path::new(path))?,
                text.clone(),
            ))
        })
        .collect()
}

fn lint(request: LintRequest) -> Vec<Problem> {
    let entries = request.entries.map(|entries| {
        ApiEntries::new(entries)
            .with_signatures(astral_lint::signatures::parse(astral_lsp::sdk_source()))
    });
    let literals: Vec<EnumLiteral> = request
        .literals
        .into_iter()
        .map(|(value, member)| EnumLiteral { value, member })
        .collect();

    let mut problems = astral_lint::lint::lint(&LintInput {
        source: &request.source,
        entries: entries.as_ref(),
        literals: &literals,
        warnings: &request.warnings,
        error: request.error.as_deref(),
    });
    problems.extend(astral_lsp::warnings::problems(
        &request.source,
        &astral_lua::compiler::editor_warnings(&request.source, false),
    ));

    if request.error.is_none() {
        let modules = |module: &str| {
            let path = astral_lsp::workspace::module_file(Path::new(""), module);
            request.files.get(path.to_str()?).cloned()
        };

        problems.extend(astral_lsp::types::type_problems(&request.source, &modules));
        problems.extend(astral_lsp::toast_checks::problems(
            &request.source,
            &translations_in(&request.files),
        ));
        problems.extend(
            astral_function_finder::twins(&request.source)
                .iter()
                .map(|twin| twin.problem(&request.source)),
        );
    }

    problems.sort_by_key(|problem| (problem.line, problem.severity));
    problems
}

#[derive(Deserialize)]
struct CostRequest {
    source: String,
    costs: Vec<astral_lint::costs::StageCost>,
}

#[derive(serde::Deserialize)]
struct PrintInput {
    tree: syntax::tree::Block,
    source: Option<String>,
}

fn print_expression(expression: Value) -> Result<String, String> {
    serde_json::from_value(expression)
        .map(|expression| syntax::print_expression(&expression))
        .map_err(|error| error.to_string())
}

fn json_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

#[derive(Deserialize)]
struct FlowEdits {
    source: String,
    edits: Vec<astral_lint::flow::Edit>,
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
fn wire_diff(request: &DiffRequest) -> Value {
    astral_core::wire::replay::diff(
        &request.before,
        request.before_through,
        &request.after,
        request.after_through,
    )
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
    prepare();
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
unsafe fn resolve_emoji(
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
fn screen_components(request: &ScreenRequest) -> Result<Value, String> {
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
fn ui_audit(request: &UiAuditRequest) -> Result<Vec<Problem>, String> {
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
                problems.push(Problem::new(
                    line,
                    Severity::Warning,
                    format!("accessibility: {}", finding.message),
                ));
            }
        }
    }

    Ok(problems)
}

#[cfg(feature = "preview")]
#[derive(serde::Deserialize)]
struct TouchTargetsRequest {
    tree: astral_layout::Tree,
    frames: std::collections::BTreeMap<String, astral_layout::Frame>,
    minimum: f32,
}

#[cfg(feature = "preview")]
fn touch_targets(request: &TouchTargetsRequest) -> Vec<astral_layout::targets::SmallTarget> {
    astral_layout::targets::small_targets(&request.tree, &request.frames, request.minimum)
}

#[cfg(feature = "preview")]
fn phoenix_preview(request: &PreviewRequest) -> Result<Value, String> {
    let node = astral_core::app::phoenix_preview::node(&request.kind, &request.spec)?;

    Ok(astral_core::app::phoenix_preview::to_json(&node))
}

#[cfg(feature = "preview")]
fn phoenix_shown(node: &Value) -> Result<Value, String> {
    serde_json::from_value::<astral_layout::Tree>(node.clone())
        .map(|tree| astral_layout::shown::shown(&tree, node))
        .map_err(|error| error.to_string())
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

/// Some frames of a film of a shader that begins after `begins_s` seconds, and whether a lot happens in the chat meanwhile.
#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct InputsRequest {
    begins_s: f64,
    first: usize,
    frames: usize,
    colors: Vec<u32>,
    speed: f64,
    busy: bool,
}

/// The numbers a shader reads in each frame.
#[cfg(feature = "preview")]
fn shader_inputs(request: &InputsRequest) -> Vec<Vec<f32>> {
    use astral_core::render::{flashing, shader};

    let still = shader::inputs(&request.colors, request.speed, false);
    let chat = still.len() - 4;

    (request.first..request.first + request.frames)
        .map(|frame| {
            let seconds = request.begins_s + flashing::moment(frame);
            let mut numbers = still.clone();
            numbers[0] = (seconds * request.speed) as f32;

            if request.busy {
                numbers[chat..chat + 3].copy_from_slice(&shader::busy_chat(seconds));
            }

            numbers
        })
        .collect()
}

/// Frames of a shader drawn small, each `width` by `height` points of red, green and blue.
#[cfg(feature = "preview")]
#[derive(Deserialize)]
struct ClipRequest {
    frames: String,
    width: usize,
    height: usize,
    begins_s: f64,
}

#[cfg(feature = "preview")]
fn shader_flashes(
    request: &ClipRequest,
) -> Result<Vec<astral_core::render::flashing::Flashing>, String> {
    use astral_core::render::flashing::{HIGH, WIDE, find};

    let frames = astral_core::support::base64::decode_base64(&request.frames)
        .ok_or("the frames are not base64")?;

    Ok(find(
        &frames,
        [request.width, request.height],
        [WIDE, HIGH],
        request.begins_s,
    ))
}

#[cfg(feature = "preview")]
fn phoenix_draw(request: &DrawRequest) -> astral_layout::draw::Drawing {
    let draw = if request.inspected {
        astral_layout::draw::draw_inspected
    } else {
        astral_layout::draw::draw
    };

    draw(&request.tree, &request.frames)
}

#[cfg(feature = "preview")]
fn phoenix_layers(request: &LayersRequest) -> astral_layout::layers::Layers {
    let LayersRequest { drawn, offsets } = request;
    let drawing = astral_layout::draw::draw(&drawn.tree, &drawn.frames);
    let [_, _, width, height] = drawn.frames.get("").copied().unwrap_or_default();

    astral_layout::layers::layers(&drawing, [width, height], offsets)
}

#[cfg(feature = "preview")]
#[derive(Serialize)]
struct LoadedLottie {
    id: usize,
    width: f64,
    height: f64,
    start: f64,
    end: f64,
    rate: f64,
}

#[cfg(feature = "preview")]
fn lottie_load(request: &LottieLoad) -> Result<LoadedLottie, String> {
    use base64::Engine;

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&request.bytes)
        .map_err(|error| format!("The Lottie bytes are not base64: {error}"))?;
    let animation = astral_graphics::lottie::Animation::load(&bytes)?;
    let (width, height) = animation.size();
    let frames = animation.frames();
    let rate = animation.frame_rate();
    let mut lotties = LOTTIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    lotties.push(animation);

    Ok(LoadedLottie {
        id: lotties.len() - 1,
        width: width as f64,
        height: height as f64,
        start: frames.start,
        end: frames.end,
        rate,
    })
}

#[cfg(feature = "preview")]
fn lottie_frame(request: &LottieFrame) -> Result<String, String> {
    use base64::Engine;

    let mut lotties = LOTTIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let animation = lotties
        .get_mut(request.id)
        .ok_or_else(|| format!("The Lottie animation {} is not loaded", request.id))?;
    let png = animation.png(request.frame, request.width, request.height)?;

    Ok(base64::engine::general_purpose::STANDARD.encode(png))
}

const MAX_BYTECODE_LOADS: u64 = 64;

fn load_chunk(lua: &mut Lua, bytes: &[u8], mode: Mode) -> Result<(), String> {
    if lua.load(bytes, MAIN_CHUNK, mode) {
        Ok(())
    } else {
        Err(error_text(lua))
    }
}

#[derive(Serialize)]
struct BytecodeSizes {
    source: usize,
    bytecode: usize,
}

fn compile_and_load(source: &str, loads: u64) -> Result<BytecodeSizes, String> {
    let mut lua = OwnedLua::new();
    load_chunk(&mut lua, source.as_bytes(), Mode::Text)?;
    let bytecode = lua.dump(true).unwrap_or_default();
    lua.set_top(0);

    for _ in 0..loads.min(MAX_BYTECODE_LOADS) {
        load_chunk(&mut lua, &bytecode, Mode::Bytecode)?;
        lua.set_top(0);
    }

    Ok(BytecodeSizes {
        source: source.len(),
        bytecode: bytecode.len(),
    })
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

fn api_versions() -> Vec<String> {
    astral_lsp::introduced::versions()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[derive(Deserialize)]
struct BytecodeRequest {
    source: String,
    #[serde(default)]
    loads: u64,
}

fn bytecode(request: &BytecodeRequest) -> Result<BytecodeSizes, String> {
    compile_and_load(&request.source, request.loads)
}

#[derive(Deserialize)]
struct ManifestRequest {
    kind: String,
    folder: String,
    text: String,
}

#[derive(Deserialize)]
struct BundleRequest {
    id: String,
    files: Vec<String>,
    manifests: std::collections::BTreeMap<String, String>,
}

fn bundle_lint(request: &BundleRequest) -> Vec<String> {
    let files: Vec<&str> = request.files.iter().map(String::as_str).collect();

    bundle::problems(&request.id, &files, &|path| {
        request.manifests.get(path).cloned()
    })
}

fn manifest_lint(request: &ManifestRequest) -> Vec<String> {
    let kind = match request.kind.as_str() {
        "plugin" => AddonKind::Plugin,
        "theme" => AddonKind::Theme,
        "bundle" => AddonKind::Bundle,
        _ => AddonKind::Pack,
    };

    let mut problems = manifest_problems(kind, &request.folder, &request.text);
    problems.extend(astral_lua::plugins::capability::manifest_problems(
        &request.text,
    ));

    problems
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

fn enum_literals(sdk: &str) -> Vec<(String, String)> {
    enums::sdk_literals(sdk, enums::LITERAL_ENUMS)
        .into_iter()
        .map(|literal| (literal.value, literal.member))
        .collect()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn studio_tool(name: *const c_char, input: *const c_char) -> *const c_char {
    prepare();

    let (name, input) = unsafe {
        (
            CStr::from_ptr(name).to_string_lossy(),
            CStr::from_ptr(input).to_string_lossy(),
        )
    };

    let reply =
        tools::run(&name, &input).unwrap_or_else(|error| json!({ "error": error }).to_string());

    store_reply(&reply)
}

mod addon_signing;
mod ask;

#[cfg(feature = "bench")]
mod bench;

mod bridge_jobs;

mod clip;

#[cfg_attr(not(feature = "preview"), allow(dead_code))]
mod held_request;

mod icon_recipe;
mod keyboard;
mod language_server;
mod motion;
mod palette;

#[cfg(feature = "preview")]
mod phone;

#[cfg_attr(not(feature = "preview"), allow(dead_code))]
mod phone_effects;

mod qr;
mod selector;
mod shader_layers;
mod tap_macro;
mod text;
mod theme;
mod tools;

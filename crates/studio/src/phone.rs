use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_core::network::http;
use astral_core::wire::replay::{Replay, read as read_batch};
use astral_guest::{Payload, Tree};
use astral_phone::{Phone, Start, property_names};
use serde::Deserialize;
use serde_json::{Value, json};

#[link(wasm_import_module = "studio")]
unsafe extern "C" {
    fn ask(question: *const c_char) -> *mut c_char;
}

static PHONE: Mutex<Option<Phone>> = Mutex::new(None);
static HTTP: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static SOURCES: Mutex<BTreeMap<String, Source>> = Mutex::new(BTreeMap::new());

struct Source {
    applied: usize,
    tree: Tree,
    replay: Replay,
}

#[derive(Deserialize)]
struct Show {
    name: String,
    through: usize,
    mirror: Option<astral_mirror::View>,
}

#[derive(Deserialize)]
struct Happened {
    node: i32,
    event: String,
    text: Option<String>,
    number: Option<f64>,
    row: Option<i32>,
}

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn parsed<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| error.to_string())
}

fn with_phone<T>(work: impl FnOnce(&mut Phone) -> T) -> Result<T, String> {
    locked(&PHONE)
        .as_mut()
        .map(work)
        .ok_or_else(|| "The phone has not started".to_owned())
}

fn ask_page(question: &Value) -> Value {
    let Ok(question) = CString::new(question.to_string()) else {
        return Value::Null;
    };
    let answer = unsafe { ask(question.as_ptr()) };

    if answer.is_null() {
        return Value::Null;
    }

    let text = unsafe { CStr::from_ptr(answer) }
        .to_string_lossy()
        .into_owned();
    unsafe { super::playground_free(answer.cast(), text.len() + 1) };

    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn connect_network() {
    http::set_host(http::Host {
        start: |request, options, streamed| {
            locked(&HTTP).push(json!({
                "kind": "http", "request": request, "options": options, "streamed": streamed,
            }));
        },
        cancel: |request| {
            locked(&HTTP).push(json!({ "kind": "cancelHttp", "request": request }));
        },
        perform: |options| ask_page(&json!({ "kind": "http", "options": options })),
    });
}

pub fn start(input: &str) -> Result<Value, String> {
    let start: Start = parsed(input)?;

    if locked(&PHONE).is_some() {
        return Err("The phone is already on; open a new engine to restart it".to_owned());
    }

    connect_network();
    let phone = Phone::start(start, &property_names(), ask_page);
    *locked(&PHONE) = Some(phone);

    Ok(astral_core::lua::host::plugin_list())
}

fn source_screen(request: &Show) -> Result<(Tree, Vec<Option<String>>), String> {
    let screen = super::loaded_screen(&request.name)?;
    let through = request.through.min(screen.batches.len());
    let mut sources = locked(&SOURCES);

    if sources
        .get(&request.name)
        .is_some_and(|source| source.applied > through)
    {
        sources.remove(&request.name);
    }

    let source = sources
        .entry(request.name.clone())
        .or_insert_with(|| Source {
            applied: 0,
            tree: Tree::default(),
            replay: Replay::with_names(screen.properties.clone()),
        });

    for bytes in &screen.batches[source.applied..through] {
        source.tree.apply(bytes);

        if let Some(batch) = read_batch(bytes) {
            source.replay.apply_batch(&batch);
        }
    }

    source.applied = through;
    let mut tree = source.tree.clone();

    if let Some(view) = &request.mirror {
        astral_core::wire::ids::wire_set_current_channel(view.channel.parse().unwrap_or_default());
        let mirrored = source
            .replay
            .tree()
            .and_then(|shown| super::mirror_batch(&shown, &screen.properties, view));

        if let Some(batch) = mirrored {
            tree.apply(&batch);
        }
    }

    Ok((tree, screen.properties.clone()))
}

pub fn forget_screen(name: &str) {
    locked(&SOURCES).remove(name);
}

pub fn show(input: &str) -> Result<Value, String> {
    let request: Show = parsed(input)?;
    let (tree, names) = source_screen(&request)?;

    with_phone(|phone| phone.show(&tree, &names)).map(Value::Bool)
}

pub fn event(input: &str) -> Result<Value, String> {
    let happened: Happened = parsed(input)?;
    let payload = match (happened.text, happened.number, happened.row) {
        (Some(text), _, _) => Payload::Text(text),
        (_, Some(number), _) => Payload::Number(number),
        (_, _, Some(row)) => Payload::Row(row),
        _ => Payload::Empty,
    };

    with_phone(|phone| phone.event(happened.node, &happened.event, &payload)).map(|pressed| {
        pressed.map_or(Value::Null, |pressed| {
            json!({
                "handled": pressed.handled,
                "closeMenu": pressed.close_menu,
                "source": pressed.source,
            })
        })
    })
}

pub fn pump(input: &str) -> Result<Value, String> {
    let now_ms: f64 = parsed(input)?;
    let (pumped, tree) = with_phone(|phone| {
        let pumped = phone.pump(now_ms);
        let tree = pumped.changed.then(|| phone.tree()).flatten();
        (pumped, tree)
    })?;
    let mut effects = pumped.effects;
    effects.append(&mut locked(&HTTP));

    Ok(json!({
        "tree": tree,
        "effects": effects,
        "inbound": pumped.inbound,
        "next": pumped.next_ms,
    }))
}

pub fn complete(input: &str) -> Result<Value, String> {
    let answer: Value = parsed(input)?;
    let request = answer["request"].as_u64().unwrap_or_default();

    match answer["kind"].as_str() {
        Some("http") => http::completed(request, &answer["response"]),
        Some("streamed") => http::streamed(request, &answer["event"]),
        _ => with_phone(|phone| phone.complete(&answer))?,
    }

    Ok(Value::Null)
}

pub fn dev(input: &str) -> Result<Value, String> {
    let job: Value = parsed(input)?;

    with_phone(|phone| phone.dev(&job))
}

pub fn gateway(input: &str) -> Result<Value, String> {
    Ok(json!(
        astral_core::app::process_gateway_message(input).map_or_else(
            || Value::String(input.to_owned()),
            |changed| if changed.is_empty() {
                Value::Null
            } else {
                Value::String(changed)
            }
        )
    ))
}

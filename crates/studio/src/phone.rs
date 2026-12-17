use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_core::network::event_stream::Parser;
use astral_core::network::http;
use astral_core::support::base64::decode_base64;
use astral_phone::{Network, Setup, Simulator, Touch};
use serde::Deserialize;
use serde_json::{Value, json};

#[link(wasm_import_module = "studio")]
unsafe extern "C" {
    fn ask(question: *const c_char) -> *mut c_char;
}

const VERSION: &str = include_str!("../../../version.txt");

static PHONE: Mutex<Option<Simulator>> = Mutex::new(None);
static HTTP: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static STREAMS: Mutex<Option<HashMap<u64, Parser>>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Happened {
    Tap {
        nodes: Vec<i32>,
    },
    Link {
        node: i32,
        link: String,
        text: String,
    },
    Hold {
        nodes: Vec<i32>,
    },
    Type {
        node: i32,
        text: String,
    },
    Submit {
        node: i32,
    },
    Slide {
        node: i32,
        value: f64,
    },
    Dismiss {
        node: i32,
    },
    Back,
    Reply {
        message: String,
    },
    Open {
        route: String,
    },
    Capture {
        cut: usize,
    },
    Network {
        mode: Network,
    },
    Theme {
        theme: String,
    },
}

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn parsed<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| error.to_string())
}

fn with_phone<T>(work: impl FnOnce(&mut Simulator) -> T) -> Result<T, String> {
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
    let mut setup: Setup = parsed(input)?;

    if setup.start.version.is_empty() {
        VERSION.trim().clone_into(&mut setup.start.version);
    }

    if locked(&PHONE).is_some() {
        return Err("The phone is already on; open a new engine to restart it".to_owned());
    }

    connect_network();
    astral_core::lua::host::activity::record(true);
    let simulator = Simulator::start(setup, ask_page)?;
    *locked(&PHONE) = Some(simulator);

    Ok(astral_core::lua::host::plugin_list())
}

pub fn boot() -> Result<Value, String> {
    with_phone(Simulator::boot).map(|()| Value::Null)
}

pub fn add_screen(name: &str, bytes: &[u8]) -> Result<(), String> {
    match locked(&PHONE).as_mut() {
        Some(simulator) => simulator.add_screen(name, bytes).map(|_| ()),
        None => Ok(()),
    }
}

fn happen(simulator: &mut Simulator, happened: Happened) -> bool {
    match happened {
        Happened::Tap { nodes } => simulator.touch(&nodes, Touch::Tap),
        Happened::Hold { nodes } => simulator.touch(&nodes, Touch::Hold),
        Happened::Link { node, link, text } => simulator.tap_link(node, &link, &text),
        Happened::Type { node, text } => {
            simulator.type_into(node, &text);
            true
        }
        Happened::Submit { node } => {
            simulator.submit(node);
            true
        }
        Happened::Slide { node, value } => simulator.slide(node, value),
        Happened::Dismiss { node } => {
            simulator.dismiss(node);
            true
        }
        Happened::Back => simulator.back(),
        Happened::Reply { message } => {
            simulator.reply_to(&message);
            true
        }
        Happened::Open { route } => simulator.visit(&route),
        Happened::Capture { cut } => {
            simulator.open_captured(cut);
            true
        }
        Happened::Theme { theme } => {
            simulator.set_theme(&theme);
            true
        }
        Happened::Network { mode } => {
            simulator.set_network(mode);
            true
        }
    }
}

pub fn event(input: &str) -> Result<Value, String> {
    let happened: Happened = parsed(input)?;

    with_phone(|simulator| happen(simulator, happened)).map(Value::Bool)
}

pub fn tick(input: &str) -> Result<Value, String> {
    let now_ms: f64 = parsed(input)?;
    let mut tick = with_phone(|simulator| simulator.tick(now_ms))?;
    tick.effects.append(&mut locked(&HTTP));

    serde_json::to_value(tick).map_err(|error| error.to_string())
}

fn stream_chunk(request: u64, data: &str) {
    let Some(bytes) = decode_base64(data) else {
        return;
    };
    let events = locked(&STREAMS)
        .get_or_insert_with(HashMap::new)
        .entry(request)
        .or_default()
        .feed(&bytes)
        .unwrap_or_default();

    for event in events {
        http::streamed(request, &event.to_json());
    }
}

pub fn complete(input: &str) -> Result<Value, String> {
    let answer: Value = parsed(input)?;
    let request = answer["request"].as_u64().unwrap_or_default();

    match answer["kind"].as_str() {
        Some("http") => {
            if let Some(streams) = locked(&STREAMS).as_mut() {
                streams.remove(&request);
            }

            http::completed(request, &answer["response"]);
        }
        Some("chunk") => stream_chunk(request, answer["data"].as_str().unwrap_or_default()),
        _ => with_phone(|simulator| simulator.complete(&answer))?,
    }

    Ok(Value::Null)
}

#[derive(Deserialize)]
struct Style {
    theme: String,
    emoji: String,
}

pub fn style(input: &str) -> Result<Value, String> {
    let style: Style = parsed(input)?;
    super::apply_screen_theme(&style.theme);
    super::apply_screen_emoji(&style.emoji);

    with_phone(|simulator| simulator.phone().repaint()).map(|()| Value::Null)
}

pub fn dev(input: &str) -> Result<Value, String> {
    let job: Value = parsed(input)?;

    with_phone(|simulator| simulator.dev(&job))
}

pub fn gateway(input: &str) -> Result<Value, String> {
    let event: Value = parsed(input)?;

    with_phone(|simulator| simulator.gateway(event)).map(|()| Value::Null)
}

pub fn act(input: &str) -> Result<Value, String> {
    let command: Value = parsed(input)?;

    with_phone(|simulator| simulator.act_as(&command))?
}

pub fn facts() -> Result<Value, String> {
    with_phone(|simulator| simulator.facts())
}

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_core::lua::host::sockets::{self, Outgoing};
use astral_core::network::event_stream::Parser;
use astral_core::network::http;
use astral_core::support::base64::{decode_base64, encode_base64};
use astral_core::support::bridge::epoch_ms;
use astral_phone::hunt::{Deed, Hunt};
use astral_phone::silence;
use astral_phone::{
    Chaos, Har, Input, ObservedCall, Pace, Setup, Simulator, write_hunted_test, write_plugin_test,
    write_scenario,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ask::ask_page;
use crate::held_request::{Held, claim};

const VERSION: &str = include_str!("../../../version.txt");

static PHONE: Mutex<Option<Simulator>> = Mutex::new(None);
static HTTP: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static STREAMS: Mutex<Option<HashMap<u64, Parser>>> = Mutex::new(None);
static RECORDED: Mutex<Option<Har>> = Mutex::new(None);
static REPLAYED: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());
static HUNT: Mutex<Option<Hunt>> = Mutex::new(None);
static CHAOS: Mutex<Option<Chaos>> = Mutex::new(None);

fn mischief(options: &Value) -> Option<Value> {
    locked(&CHAOS).as_mut()?.request(options)
}

fn with_har<T>(work: impl FnOnce(&mut Har) -> T) -> T {
    work(locked(&RECORDED).get_or_insert_with(Har::default))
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

fn answer_page(question: &Value) -> Value {
    if question["kind"] == "measure" {
        return crate::text::phone_width(question);
    }

    ask_page(question)
}

fn connect_network() {
    http::set_host(http::Host {
        start: |request, options, streamed| {
            let replayed = with_har(|har| {
                har.started(request, options, epoch_ms());
                har.answer(options)
            })
            .or_else(|| mischief(options));

            match replayed {
                Some(response) if !streamed => locked(&REPLAYED).push((request, response)),
                _ => locked(&HTTP).push(json!({
                    "kind": "http", "request": request, "options": options, "streamed": streamed,
                })),
            }
        },
        cancel: |request| {
            with_har(|har| har.cancelled(request));
            locked(&HTTP).push(json!({ "kind": "cancelHttp", "request": request }));
        },
        finish: finish_held,
        perform: |options| ask_page(&json!({ "kind": "http", "options": options })),
    });
    sockets::set_host(sockets::Host {
        open: |request, url| {
            locked(&HTTP).push(json!({ "kind": "socket", "request": request, "url": url }));
        },
        send: |request, message| {
            locked(&HTTP).push(match message {
                Outgoing::Text(data) => {
                    json!({ "kind": "socketSend", "request": request, "data": data })
                }
                Outgoing::Binary(data) => json!({
                    "kind": "socketSend",
                    "request": request,
                    "data": encode_base64(&data),
                    "binary": true,
                }),
                Outgoing::Close => json!({ "kind": "socketClose", "request": request }),
            });
        },
    });
}

fn finish_held(request: u64, options: &Value) -> Option<Value> {
    let held = claim(&mut locked(&HTTP), &mut locked(&REPLAYED), request, options);

    let response = match held {
        Held::Answered(response) => response,
        Held::Unsent => ask_page(&json!({ "kind": "http", "options": options })),
        Held::Sent => return None,
    };

    with_har(|har| har.completed(request, &response, epoch_ms()));

    Some(response)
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
    let mut simulator = Simulator::start(setup, answer_page)?;
    simulator.keep_journal(true);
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

pub fn event(input: &str) -> Result<Value, String> {
    let input: Input = parsed(input)?;

    with_phone(|simulator| simulator.happen(input)).map(Value::Bool)
}

pub fn tick(input: &str) -> Result<Value, String> {
    let now_ms: f64 = parsed(input)?;
    answer_replayed();
    stir_system(now_ms)?;
    let mut tick = with_phone(|simulator| simulator.tick(now_ms))?;
    tick.effects.append(&mut locked(&HTTP));
    tick.effects = std::mem::take(&mut tick.effects)
        .into_iter()
        .map(crate::phone_effects::present)
        .collect();

    serde_json::to_value(astral_phone::delivery::delivered(tick)).map_err(|error| error.to_string())
}

fn finish_http(request: u64, response: &Value) {
    with_har(|har| har.completed(request, response, epoch_ms()));
    http::completed(request, response);
}

fn stir_system(now_ms: f64) -> Result<(), String> {
    let Some(event) = locked(&CHAOS)
        .as_mut()
        .and_then(|chaos| chaos.system_event(now_ms))
    else {
        return Ok(());
    };

    with_phone(|simulator| {
        simulator.happen(Input::System {
            event: event.to_owned(),
        })
    })
    .map(|_| ())
}

#[derive(Deserialize)]
struct ChaosJob {
    seed: Option<u64>,
}

pub fn chaos(input: &str) -> Result<Value, String> {
    let job: ChaosJob = parsed(input)?;
    let mut chaos = locked(&CHAOS);
    *chaos = job.seed.map(Chaos::new);

    Ok(chaos
        .as_ref()
        .map_or(Value::Null, |chaos| Value::from(chaos.seed())))
}

#[derive(Deserialize)]
struct CrowdJob {
    seed: Option<u64>,
    #[serde(default)]
    pace: Pace,
    #[serde(default)]
    model: bool,
}

pub fn crowd(input: &str) -> Result<Value, String> {
    let CrowdJob { seed, pace, model } = parsed(input)?;

    with_phone(|simulator| simulator.gather(seed.map(|seed| (seed, pace, model))))
        .map(|()| Value::Null)
}

#[derive(Deserialize)]
struct LineJob {
    request: u64,
    text: Option<String>,
}

pub fn line(input: &str) -> Result<Value, String> {
    let LineJob { request, text } = parsed(input)?;

    with_phone(|simulator| simulator.say_line(request, text.as_deref())).map(|()| Value::Null)
}

fn answer_replayed() {
    let replayed = std::mem::take(&mut *locked(&REPLAYED));

    for (request, response) in replayed {
        finish_http(request, &response);
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum HarJob {
    Export,
    Clear,
    Load { har: Value },
    StopReplay,
}

pub fn har(input: &str) -> Result<Value, String> {
    let job: HarJob = parsed(input)?;

    Ok(with_har(|har| match job {
        HarJob::Export => har.export(VERSION.trim()),
        HarJob::Clear => {
            har.clear();
            Value::Null
        }
        HarJob::Load { har: file } => json!({ "answers": har.load(&file) }),
        HarJob::StopReplay => {
            har.stop_replay();
            Value::Null
        }
    }))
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

            finish_http(request, &answer["response"]);
        }
        Some("chunk") => stream_chunk(request, answer["data"].as_str().unwrap_or_default()),
        Some("socket") => {
            sockets::host_event(request, &answer["happened"], answer["finished"] == true);
        }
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

    with_phone(|simulator| simulator.phone().restyle()).map(|()| Value::Null)
}

#[derive(Deserialize)]
struct BuildPalette {
    palette: Option<String>,
}

pub fn build_palette(input: &str) -> Result<Value, String> {
    let chosen: BuildPalette = parsed(input)?;

    with_phone(|simulator| {
        let tokens = simulator
            .phone()
            .use_build_palette(chosen.palette.as_deref());
        json!({ "tokens": tokens })
    })
}

#[derive(Deserialize)]
struct DataPackage {
    files: astral_phone::data_package::Files,
    server: Option<String>,
}

pub fn data_package(input: &str) -> Result<Value, String> {
    let DataPackage { files, server } = parsed(input)?;

    Ok(astral_phone::data_package::snapshot(
        &files,
        server.as_deref(),
    ))
}

pub fn dev(input: &str) -> Result<Value, String> {
    let job: Value = parsed(input)?;

    with_phone(|simulator| simulator.dev(&job))
}

pub fn act(input: &str) -> Result<Value, String> {
    let command: Value = parsed(input)?;

    with_phone(|simulator| simulator.act_as(&command))?
}

#[derive(Deserialize)]
struct ViewAs {
    roles: Option<Vec<String>>,
}

pub fn view_as(input: &str) -> Result<Value, String> {
    let ViewAs { roles } = parsed(input)?;

    with_phone(|simulator| simulator.view_as(roles)).map(|()| Value::Null)
}

#[derive(Deserialize)]
struct Crawl {
    now: f64,
}

pub fn crawl(input: &str) -> Result<Value, String> {
    let Crawl { now } = parsed(input)?;

    with_phone(|simulator| simulator.crawl(now))
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum HuntCommand {
    Screens,
    Begin { plugin: String, seed: u64 },
    Step { trials: usize },
    Replay { plugin: String, deeds: Vec<Deed> },
    Test { deeds: Vec<Deed>, problem: String },
}

pub fn hunt(input: &str) -> Result<Value, String> {
    match parsed(input)? {
        HuntCommand::Screens => Ok(json!(astral_phone::hunt::captures())),
        HuntCommand::Begin { plugin, seed } => {
            let begun = with_phone(|simulator| Hunt::begin(simulator, &plugin, seed))??;
            let report = begun.report();
            *locked(&HUNT) = Some(begun);

            Ok(report)
        }
        HuntCommand::Step { trials } => with_phone(|simulator| {
            let mut hunt = locked(&HUNT);
            let hunt = hunt.as_mut().ok_or("Nothing is being hunted")?;
            hunt.step(simulator, trials);

            Ok(hunt.report())
        })?,
        HuntCommand::Replay { plugin, deeds } => with_phone(|simulator| {
            astral_phone::hunt::replay(simulator, &plugin, &deeds);
            Value::Null
        }),
        HuntCommand::Test { deeds, problem } => Ok(json!(write_hunted_test(&deeds, &problem))),
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum SilenceCommand {
    Callbacks { source: String },
    Leading { moment: u64 },
    Explain { question: silence::Question },
}

pub fn silence(input: &str) -> Result<Value, String> {
    match parsed(input)? {
        SilenceCommand::Callbacks { source } => {
            Ok(json!(astral_core::lua::callbacks::handlers(&source)))
        }
        SilenceCommand::Leading { moment } => {
            with_phone(|simulator| silence::leading_to(simulator.journal(), moment))?
                .map(|replay| json!(replay))
        }
        SilenceCommand::Explain { question } => {
            with_phone(|simulator| silence::explain(simulator, &question))?
                .map(|explained| json!(explained))
        }
    }
}

pub fn contrast() -> Result<Value, String> {
    with_phone(|simulator| {
        let failures = simulator
            .phone()
            .tree()
            .map(|tree| astral_core::app::ui_audit::screen_contrast(&tree))
            .unwrap_or_default();
        json!(failures)
    })
}

#[derive(Deserialize)]
struct NetAnswer {
    url: String,
    #[serde(default)]
    status: u16,
    #[serde(default)]
    headers: Value,
    #[serde(default)]
    body_base64: String,
    #[serde(default)]
    protocol: String,
    error: Option<String>,
}

pub fn net_answer(input: &str) -> Result<Value, String> {
    let answer: NetAnswer = parsed(input)?;

    if let Some(error) = answer.error {
        return Ok(astral_core::discord::http_answer::failure(
            &answer.url,
            &error,
        ));
    }

    let body = decode_base64(&answer.body_base64)
        .ok_or_else(|| format!("Failed to decode the answer body of {}", answer.url))?;
    let headers = if answer.headers.is_object() {
        answer.headers
    } else {
        Value::Object(Default::default())
    };

    Ok(astral_core::discord::http_answer::answer(
        &answer.url,
        answer.status,
        &headers,
        body,
        &answer.protocol,
    ))
}

pub fn facts() -> Result<Value, String> {
    with_phone(|simulator| simulator.facts())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Recall {
    List {
        after: u64,
    },
    Look {
        moment: u64,
    },
    Scenario {
        name: String,
        folder: String,
        from: u64,
        to: u64,
    },
    PluginTest {
        plugin: String,
        from: u64,
        to: u64,
    },
}

fn observed_calls() -> Vec<ObservedCall> {
    let report = astral_core::lua::host::activity::handle(&json!({}));

    report["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["kind"] == "call")
        .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
        .collect()
}

pub fn keyboard(input: &str) -> Result<Value, String> {
    let height: f64 = parsed(input)?;

    with_phone(|simulator| simulator.set_keyboard(height)).map(|()| Value::Null)
}

pub fn bridge(input: &str) -> Result<Value, String> {
    let after = serde_json::from_str::<Value>(input)
        .ok()
        .and_then(|request| request["after"].as_u64())
        .unwrap_or(0);

    with_phone(|simulator| Value::Array(simulator.phone().bridge().calls_after(after)))
}

pub fn journal(input: &str) -> Result<Value, String> {
    let recall: Recall = parsed(input)?;

    with_phone(|simulator| {
        let journal = simulator.journal();

        match recall {
            Recall::List { after } => journal.list(after),
            Recall::Look { moment } => journal.look(moment).unwrap_or_default(),
            Recall::Scenario {
                name,
                folder,
                from,
                to,
            } => json!(write_scenario(journal, &name, &folder, from, to)),
            Recall::PluginTest { plugin, from, to } => {
                json!(write_plugin_test(
                    journal,
                    &plugin,
                    &observed_calls(),
                    from,
                    to
                ))
            }
        }
    })
}

pub fn why(input: &str) -> Result<Value, String> {
    let node: i64 = parsed(input)?;

    with_phone(|simulator| json!(simulator.why(node)))
}

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_core::app::ui_audit::ContrastFailure;
use astral_core::lua::callbacks::{self, Handler};
use astral_core::lua::host::sockets::{self, Outgoing};
use astral_core::lua::host::worker::{self, Carrier, Order};
use astral_core::lua::pins;
use astral_core::network::event_stream::Parser;
use astral_core::network::http;
use astral_core::support::base64::{decode_base64, encode_base64};
use astral_core::support::bridge::epoch_ms;
use astral_phone::addon_test::{AddonTest, Progress, TestStep};
use astral_phone::came_from::{Question, Trail};
use astral_phone::chain::{Chain, chain};
use astral_phone::delivery::Delivery;
use astral_phone::hunt::effect::{Contrast, outlined};
use astral_phone::hunt::place::{Place, moved};
use astral_phone::hunt::shorten::{Shortened, Shortening};
use astral_phone::hunt::{Attempt, Deed, Hunt, Report};
use astral_phone::judge;
use astral_phone::judge::catch_up::CatchUp;
use astral_phone::judge::guard::{self, Guarded};
use astral_phone::judge::look_alike::LookAlike;
use astral_phone::judge::movement::Movements;
use astral_phone::judge::trial::{Trial, Tried, Trying};
use astral_phone::page_loop::{PageLoop, Painter, Shown, Turn, is_kept};
use astral_phone::pinned;
use astral_phone::requests::{Arrived, Failed, Leaving, Next, Requests};
use astral_phone::silence;
use astral_phone::timeline::{self, Edit, Playing, Timeline};
use astral_phone::together::{self, Added, Difference, Step};
use astral_phone::walk;
use astral_phone::web_answers::{self, Known};

use astral_phone::{
    App, Chaos, Exchange, Frame, Har, Input, KeptAnswer, Listed, Look, Object, ObjectChange,
    ObjectPlace, ObservedCall, Pace, Setup, Simulator, Why, Written, write_hunted_phone_test,
    write_hunted_test, write_plugin_test, write_scenario,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ask::ask_page;
use crate::held_request::{Held, claim};

static PHONE: Mutex<Option<Simulator>> = Mutex::new(None);
static HTTP: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static STREAMS: Mutex<Option<HashMap<u64, Parser>>> = Mutex::new(None);
static RECORDED: Mutex<Option<Har>> = Mutex::new(None);
static REPLAYED: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());
static REQUESTS: Mutex<Option<Requests>> = Mutex::new(None);

/// Where every attempt starts.
const FIRST_SCREEN: &str = "chat";

static LOOP: Mutex<PageLoop<Frame>> = Mutex::new(PageLoop::new());
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);
static WAITING: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());
static CHAOS: Mutex<Option<Chaos>> = Mutex::new(None);
static VERSION: Mutex<String> = Mutex::new(String::new());

const TEST_TICK_MS: f64 = 5.0;
const TIMELINE_TICK_MS: f64 = 30.0;

thread_local! {
    static HUNT: RefCell<Option<Hunt>> = const { RefCell::new(None) };
    static SHORTENING: RefCell<Option<Shortening>> = const { RefCell::new(None) };
    static TRYING: RefCell<Option<Trying>> = const { RefCell::new(None) };
    static TEST: RefCell<Option<RunningTest>> = const { RefCell::new(None) };
}

fn mischief(options: &Value) -> Option<Value> {
    locked(&CHAOS).as_mut()?.request(options)
}

fn with_har<T>(work: impl FnOnce(&mut Har) -> T) -> T {
    work(locked(&RECORDED).get_or_insert_with(Har::default))
}

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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

            let planned = if streamed {
                Known::Nothing
            } else {
                web_answers::find(options)
            };

            if planned == Known::Later {
                locked(&WAITING).push((request, options.clone()));
                return;
            }

            let replayed = match planned {
                Known::Now(response) => Some(response),
                _ => replayed,
            };

            match replayed {
                Some(response) if !streamed => locked(&REPLAYED).push((request, response)),
                _ => locked(&HTTP).push(json!({
                    "kind": "http", "request": request, "options": options, "streamed": streamed,
                })),
            }
        },
        cancel: |request| {
            locked(&WAITING).retain(|(waiting, _)| *waiting != request);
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

/// Hands a planned answer to the requests that waited for it. Without a test nothing is planned, and they leave the phone.
fn answer_waiting() {
    let waiting = std::mem::take(&mut *locked(&WAITING));

    for (request, options) in waiting {
        match web_answers::find(&options) {
            Known::Now(response) => finish_http(request, &response),
            Known::Later => locked(&WAITING).push((request, options)),
            Known::Nothing => locked(&HTTP).push(json!({
                "kind": "http", "request": request, "options": options, "streamed": false,
            })),
        }
    }
}

fn finish_planned(request: u64, options: &Value) -> Option<Value> {
    let mut waiting = locked(&WAITING);
    let place = waiting.iter().position(|(held, _)| *held == request)?;
    waiting.remove(place);

    web_answers::at_once(options)
}

fn finish_held(request: u64, options: &Value) -> Option<Value> {
    if let Some(response) = finish_planned(request, options) {
        with_har(|har| har.completed(request, &response, epoch_ms()));

        return Some(response);
    }

    let held = claim(&mut locked(&HTTP), &mut locked(&REPLAYED), request, options);

    let response = match held {
        Held::Answered(response) => response,
        Held::Unsent => ask_page(&json!({ "kind": "http", "options": options })),
        Held::Sent => return None,
    };

    with_har(|har| har.completed(request, &response, epoch_ms()));

    Some(response)
}

pub fn start(setup: Setup) -> Result<Value, String> {
    if locked(&PHONE).is_some() {
        return Err("The phone is already on; open a new engine to restart it".to_owned());
    }

    setup.start.version.clone_into(&mut locked(&VERSION));
    connect_network();
    worker::carry_with(setup.jobs_elsewhere.then_some(send_job as Carrier));
    astral_core::lua::host::activity::record(true);
    let mut simulator = Simulator::start(setup, answer_page)?;
    simulator.keep_journal(true);
    *locked(&PHONE) = Some(simulator);

    Ok(astral_core::lua::host::plugin_list())
}

pub fn boot() -> Result<(), String> {
    with_phone(Simulator::boot)
}

pub fn add_screen(name: &str, bytes: &[u8]) -> Result<(), String> {
    match locked(&PHONE).as_mut() {
        Some(simulator) => simulator.add_screen(name, bytes).map(|_| ()),
        None => Ok(()),
    }
}

pub fn event(input: Input) -> Result<bool, String> {
    with_phone(|simulator| simulator.happen(input))
}

/// Wakes the phone, and decides what the page does with what came of it.
pub fn turn(now_ms: f64) -> Result<Turn, String> {
    tick(now_ms).map(|delivery| locked(&LOOP).woke(delivery))
}

pub fn show(painter: Painter) -> Option<Shown> {
    locked(&LOOP).show(painter).map(Shown::from)
}

pub fn drawn() {
    locked(&LOOP).drawn();
}

pub fn did_not_fit() -> Option<Shown> {
    locked(&LOOP).did_not_fit().map(Shown::from)
}

/// Ends the wait for a save, and picks the files worth keeping.
pub fn saving(paths: Vec<String>) -> Vec<String> {
    locked(&LOOP).saved();

    paths.into_iter().filter(|path| is_kept(path)).collect()
}

pub fn tick(now_ms: f64) -> Result<Delivery, String> {
    answer_replayed();
    answer_waiting();
    stir_system(now_ms)?;
    let plays = go_on_playing(now_ms)?;
    let mut tick = with_phone(|simulator| simulator.tick(now_ms))?;

    if plays {
        tick.next = tick
            .next
            .into_iter()
            .chain([TIMELINE_TICK_MS])
            .reduce(f64::min);
    }

    if let Some(report) = go_on_testing()? {
        let is_running = matches!(report.progress, Progress::Running { .. });
        tick.next = tick
            .next
            .into_iter()
            .chain(is_running.then_some(TEST_TICK_MS))
            .reduce(f64::min);
        tick.effects.extend(report.effect());
    }

    tick.effects.append(&mut locked(&HTTP));
    tick.effects = std::mem::take(&mut tick.effects)
        .into_iter()
        .map(crate::phone_effects::present)
        .collect();

    Ok(astral_phone::delivery::delivered(tick))
}

struct RunningTest {
    test: AddonTest,
    line: usize,
}

/// How far a test got on the phone that is shown.
#[derive(Serialize)]
pub struct TestReport {
    steps: Vec<TestStep>,
    progress: Progress,
    #[serde(skip)]
    is_news: bool,
}

impl TestReport {
    fn effect(self) -> Option<Value> {
        self.is_news.then(|| {
            let mut effect = json!(self);
            effect["kind"] = "addonTest".into();
            effect
        })
    }
}

impl RunningTest {
    fn go_on(&mut self, simulator: &mut Simulator) -> TestReport {
        let progress = self.test.advance(simulator);
        let steps = self.test.take_steps();

        let is_news = match progress {
            Progress::Running { line } => {
                line != std::mem::replace(&mut self.line, line) || !steps.is_empty()
            }
            Progress::Passed | Progress::Failed { .. } => true,
        };

        TestReport {
            steps,
            progress,
            is_news,
        }
    }
}

fn go_on_testing() -> Result<Option<TestReport>, String> {
    let Some(mut running) = TEST.take() else {
        return Ok(None);
    };

    let report = with_phone(|simulator| running.go_on(simulator))?;

    if matches!(report.progress, Progress::Running { .. }) {
        TEST.set(Some(running));
    }

    Ok(Some(report))
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum AddonTestCommand {
    Begin {
        addon: String,
        file: String,
        source: String,
    },
    Stop,
}

pub fn addon_test(command: AddonTestCommand) -> Result<(), String> {
    match command {
        AddonTestCommand::Begin {
            addon,
            file,
            source,
        } => {
            with_phone(Simulator::lift_rate_limits)?;
            let test = AddonTest::load(&addon, &file, &source)?;
            TEST.set(Some(RunningTest { test, line: 0 }));
        }
        AddonTestCommand::Stop => TEST.set(None),
    }

    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum TogetherCommand {
    Lead { on: bool },
    Follow { step: Step, same_language: bool },
    Added { plugin: String },
}

/// Lets the phone lead others, follow one, or tell what an addon shows on it.
pub fn lead_or_follow(command: &TogetherCommand) -> Result<Option<Added>, String> {
    with_phone(|simulator| match command {
        TogetherCommand::Lead { on } => {
            simulator.lead(*on);

            Ok(None)
        }
        TogetherCommand::Follow {
            step,
            same_language,
        } => simulator.repeat(step, *same_language).map(|()| None),
        TogetherCommand::Added { plugin } => Ok(Some(simulator.added_by(plugin))),
    })?
}

/// What an addon shows on two phones.
#[derive(Deserialize)]
pub struct BothPhones {
    left: Added,
    right: Added,
    same_language: bool,
}

impl BothPhones {
    pub fn compare(&self) -> Option<Difference> {
        together::compare(&self.left, &self.right, self.same_language)
    }
}

fn send_job(order: Order) {
    let mut effect = json!(order);
    effect["kind"] = "job".into();
    locked(&HTTP).push(effect);
}

/// Keeps `astral.worker` jobs in this engine while it lives, for work that can't wait for the page.
struct JobsAtHome(Option<Carrier>);

impl JobsAtHome {
    fn new() -> Self {
        Self(worker::carry_with(None))
    }
}

impl Drop for JobsAtHome {
    fn drop(&mut self) {
        worker::carry_with(self.0);
    }
}

pub fn run_job(order: &Order) -> Result<Value, String> {
    worker::fulfil(order)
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
pub struct ChaosJob {
    seed: Option<u64>,
}

pub fn chaos(job: &ChaosJob) -> Option<u64> {
    let mut chaos = locked(&CHAOS);
    *chaos = job.seed.map(Chaos::new);

    chaos.as_ref().map(Chaos::seed)
}

#[derive(Deserialize)]
pub struct CrowdJob {
    seed: Option<u64>,
    #[serde(default)]
    pace: Pace,
    #[serde(default)]
    model: bool,
}

pub fn crowd(job: CrowdJob) -> Result<(), String> {
    let CrowdJob { seed, pace, model } = job;

    with_phone(|simulator| simulator.gather(seed.map(|seed| (seed, pace, model))))
}

#[derive(Deserialize)]
pub struct LineJob {
    request: u64,
    text: Option<String>,
}

pub fn line(job: &LineJob) -> Result<(), String> {
    with_phone(|simulator| simulator.say_line(job.request, job.text.as_deref()))
}

fn answer_replayed() {
    let replayed = std::mem::take(&mut *locked(&REPLAYED));

    for (request, response) in replayed {
        finish_http(request, &response);
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HarJob {
    Export,
    Clear,
    Load { har: Value },
    StopReplay,
    List,
    Body { id: u64 },
    Keep { answers: Vec<KeptAnswer> },
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum HarReply {
    Exported(Value),
    Loaded { answers: usize },
    Listed(Vec<Exchange>),
    Body(Option<String>),
    Done(()),
}

pub fn har(job: HarJob) -> HarReply {
    with_har(|har| match job {
        HarJob::Export => HarReply::Exported(har.export(&locked(&VERSION))),
        HarJob::Clear => HarReply::Done(har.clear()),
        HarJob::Load { har: file } => HarReply::Loaded {
            answers: har.load(&file),
        },
        HarJob::StopReplay => HarReply::Done(har.stop_replay()),
        HarJob::List => HarReply::Listed(har.list()),
        HarJob::Body { id } => HarReply::Body(har.body(id)),
        HarJob::Keep { answers } => HarReply::Done(har.keep(&answers)),
    })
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

pub fn complete(answer: &Value) -> Result<(), String> {
    if with_phone(|simulator| simulator.takes_lookup(answer))? {
        return Ok(());
    }

    let request = answer["request"].as_u64().unwrap_or_default();

    match answer["kind"].as_str() {
        Some("http") => {
            if let Some(streams) = locked(&STREAMS).as_mut() {
                streams.remove(&request);
            }

            finish_http(request, &answer["response"]);
        }
        Some("job") => worker::fulfilled(
            request,
            answer["owner"].as_str().unwrap_or_default(),
            match answer["error"].as_str() {
                Some(error) => Err(error.to_owned()),
                None => Ok(answer["value"].clone()),
            },
        ),
        Some("chunk") => stream_chunk(request, answer["data"].as_str().unwrap_or_default()),
        Some("socket") => {
            sockets::host_event(request, &answer["happened"], answer["finished"] == true);
        }
        _ => with_phone(|simulator| simulator.complete(answer))?,
    }

    Ok(())
}

#[derive(Deserialize)]
pub struct Style {
    theme: String,
    shader: String,
    emoji: String,
}

pub fn style(style: &Style) -> Result<(), String> {
    astral_core::app::living::try_on(serde_json::from_str(&style.shader).ok());
    super::apply_screen_theme(&style.theme);
    super::apply_screen_emoji(&style.emoji);

    with_phone(|simulator| simulator.phone().restyle())
}

#[derive(Deserialize)]
pub struct BuildPalette {
    palette: Option<String>,
}

#[derive(Serialize)]
pub struct PaletteTokens {
    tokens: usize,
}

pub fn build_palette(chosen: &BuildPalette) -> Result<PaletteTokens, String> {
    with_phone(|simulator| PaletteTokens {
        tokens: simulator
            .phone()
            .use_build_palette(chosen.palette.as_deref()),
    })
}

#[derive(Deserialize)]
pub struct DataPackage {
    files: astral_phone::data_package::Files,
    server: Option<String>,
}

pub fn data_package(package: &DataPackage) -> Value {
    astral_phone::data_package::snapshot(&package.files, package.server.as_deref())
}

pub fn dev(job: &Value) -> Result<Value, String> {
    with_phone(|simulator| simulator.dev(job))
}

pub fn act(command: &Value) -> Result<Value, String> {
    with_phone(|simulator| simulator.act_as(command))?
}

#[derive(Deserialize)]
pub struct ViewAs {
    roles: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum ObjectCommand {
    At { nodes: Vec<i32> },
    Read { places: Vec<ObjectPlace> },
    Edit { change: ObjectChange },
    Undo,
    Showing { place: ObjectPlace },
}

#[derive(Serialize)]
pub struct ReadObjects {
    objects: Vec<Object>,
    can_undo: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum ObjectReply {
    Objects(ReadObjects),
    Nodes(BTreeSet<i32>),
    Undone(bool),
    Done(()),
}

/// Reads and changes what the simulated Discord holds.
pub fn object(command: ObjectCommand) -> Result<ObjectReply, String> {
    with_phone(|simulator| match command {
        ObjectCommand::At { nodes } => Ok(ObjectReply::Objects(ReadObjects {
            objects: simulator.objects_at(&nodes),
            can_undo: simulator.can_undo_object(),
        })),
        ObjectCommand::Read { places } => Ok(ObjectReply::Objects(ReadObjects {
            objects: simulator.objects(&places),
            can_undo: simulator.can_undo_object(),
        })),
        ObjectCommand::Edit { change } => simulator.edit_object(&change).map(ObjectReply::Done),
        ObjectCommand::Undo => Ok(ObjectReply::Undone(simulator.undo_object())),
        ObjectCommand::Showing { place } => Ok(ObjectReply::Nodes(simulator.nodes_showing(&place))),
    })?
}

pub fn view_as(view: ViewAs) -> Result<(), String> {
    with_phone(|simulator| simulator.view_as(view.roles))
}

#[derive(Deserialize)]
pub struct InstalledApps {
    apps: Vec<App>,
}

pub fn install_apps(installed: InstalledApps) -> Result<(), String> {
    with_phone(|simulator| simulator.install_apps(installed.apps))
}

#[derive(Deserialize)]
pub struct Crawl {
    now: f64,
}

pub fn crawl(crawl: &Crawl) -> Result<Value, String> {
    with_phone(|simulator| simulator.crawl(crawl.now))
}

#[derive(Deserialize)]
pub struct TestFile {
    file: String,
    source: String,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum HuntCommand {
    Screens,
    Begin {
        plugin: String,
        seed: u64,
        /// What earlier hunts learned about the addon.
        #[serde(default, deserialize_with = "still_readable")]
        known: Vec<Attempt>,
        /// The addon's phone tests, for the rules they state.
        #[serde(default)]
        tests: Vec<TestFile>,
    },
    Learned,
    Step {
        trials: usize,
    },
    Replay {
        plugin: String,
        attempt: Attempt,
    },
    /// Gets the phone ready to do an attempt one deed at a time.
    Prepare {
        plugin: String,
        attempt: Attempt,
        /// Where the attempt was found.
        place: Place,
    },
    Act {
        plugin: String,
        deed: Deed,
    },
    Finish,
    /// The parts of the screen an effect is about.
    Outline {
        plugin: String,
        contrasts: Vec<Contrast>,
    },
    Test {
        attempt: Attempt,
        problem: String,
    },
    /// Starts to leave code out of the addon as long as the attempt still makes it fail the same way.
    Shorten {
        plugin: String,
        attempt: Attempt,
    },
    /// Tries to leave out some more.
    ShortenMore {
        tries: usize,
    },
}

#[derive(Serialize)]
pub struct HuntedTest {
    /// Whether it belongs in `tests/phone`, because its steps need a whole phone.
    on_phone: bool,
    text: String,
    missed: Vec<String>,
}

fn hunted_test(attempt: &Attempt, problem: &str) -> HuntedTest {
    let on_phone = attempt
        .deeds
        .iter()
        .any(|deed| matches!(deed, Deed::Answer(_)));

    let Written { text, missed } = if on_phone {
        write_hunted_phone_test(attempt, problem)
    } else {
        write_hunted_test(attempt, problem)
    };

    HuntedTest {
        on_phone,
        text,
        missed,
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum HuntReply {
    Screens(BTreeSet<&'static str>),
    Report(Report),
    Learned(Vec<Attempt>),
    Test(HuntedTest),
    Shortened(Shortened),
    Nodes(Vec<i64>),
    /// The attempt as this phone can do it.
    Ready(Attempt),
    Done(()),
}

/// Reads the attempts an earlier studio kept, without those this one no longer understands.
fn still_readable<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Attempt>, D::Error> {
    let kept = Vec::<Value>::deserialize(deserializer)?;

    Ok(kept
        .into_iter()
        .filter_map(|attempt| serde_json::from_value(attempt).ok())
        .collect())
}

pub fn hunt(command: HuntCommand) -> Result<HuntReply, String> {
    let _jobs = JobsAtHome::new();

    match command {
        HuntCommand::Screens => Ok(HuntReply::Screens(astral_phone::hunt::captures())),
        HuntCommand::Begin {
            plugin,
            seed,
            known,
            tests,
        } => {
            let mut begun = with_phone(|simulator| {
                let mut hunt = Hunt::begin(simulator, &plugin, seed)?;

                for test in &tests {
                    hunt.watch(simulator, &test.file, &test.source)?;
                }

                Ok::<_, String>(hunt)
            })??;
            begun.remember(known);
            let report = begun.report();
            HUNT.set(Some(begun));

            Ok(HuntReply::Report(report))
        }
        HuntCommand::Step { trials } => with_phone(|simulator| {
            HUNT.with_borrow_mut(|hunt| {
                let hunt = hunt.as_mut().ok_or("Nothing is being hunted")?;
                hunt.step(simulator, trials);

                Ok(HuntReply::Report(hunt.report()))
            })
        })?,
        HuntCommand::Learned => HUNT.with_borrow(|hunt| {
            let hunt = hunt.as_ref().ok_or("Nothing is being hunted")?;

            Ok(HuntReply::Learned(hunt.learned()))
        }),
        HuntCommand::Replay { plugin, attempt } => with_phone(|simulator| {
            astral_phone::hunt::replay(simulator, &plugin, &attempt);
            HuntReply::Done(())
        }),
        HuntCommand::Prepare {
            plugin,
            attempt,
            place,
        } => with_phone(|simulator| {
            simulator.visit(FIRST_SCREEN);
            let attempt = moved(&attempt, &place, &Place::of(simulator));
            astral_phone::hunt::prepare(simulator, &plugin, &attempt);
            HuntReply::Ready(attempt)
        }),
        HuntCommand::Act { plugin, deed } => with_phone(|simulator| {
            astral_phone::hunt::act(simulator, &plugin, &deed);
            HuntReply::Done(())
        }),
        HuntCommand::Finish => with_phone(|simulator| {
            astral_phone::hunt::finish(simulator);
            HuntReply::Done(())
        }),
        HuntCommand::Outline { plugin, contrasts } => {
            with_phone(|simulator| HuntReply::Nodes(outlined(simulator, &plugin, &contrasts)))
        }
        HuntCommand::Test { attempt, problem } => {
            Ok(HuntReply::Test(hunted_test(&attempt, &problem)))
        }
        HuntCommand::Shorten { plugin, attempt } => {
            let (begun, shortened) = with_phone(|simulator| {
                let mut begun = Shortening::begin(simulator, &plugin, attempt)?;
                let shortened = begun.step(simulator, 1);

                Ok::<_, String>((begun, shortened))
            })??;
            SHORTENING.set(Some(begun));

            Ok(HuntReply::Shortened(shortened))
        }
        HuntCommand::ShortenMore { tries } => with_phone(|simulator| {
            SHORTENING.with_borrow_mut(|begun| {
                let begun = begun.as_mut().ok_or("Nothing is being shortened")?;

                Ok(HuntReply::Shortened(begun.step(simulator, tries)))
            })
        })?,
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum SilenceCommand {
    Callbacks { source: String },
    Leading { moment: u64 },
    Explain { question: silence::Question },
    Walk { way: walk::Way },
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum SilenceReply {
    Callbacks(Vec<Handler>),
    Leading(silence::Replay),
    Explained(silence::Silence),
    Walked(walk::Walk),
}

pub fn silence(command: SilenceCommand) -> Result<SilenceReply, String> {
    let _jobs = JobsAtHome::new();

    match command {
        SilenceCommand::Callbacks { source } => {
            Ok(SilenceReply::Callbacks(callbacks::handlers(&source)))
        }
        SilenceCommand::Leading { moment } => {
            with_phone(|simulator| silence::leading_to(simulator.journal(), moment))?
                .map(SilenceReply::Leading)
        }
        SilenceCommand::Explain { question } => {
            with_phone(|simulator| silence::explain(simulator, &question))?
                .map(SilenceReply::Explained)
        }
        SilenceCommand::Walk { way } => {
            with_phone(|simulator| walk::walk(simulator, &way))?.map(SilenceReply::Walked)
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum PinCommand {
    Functions {
        source: String,
    },
    Wait {
        chunk: String,
        line: usize,
        parameters: Vec<String>,
    },
    Caught,
    Forget,
    Make {
        pinned: pinned::Pinned,
    },
    Test {
        pinned: pinned::Pinned,
    },
}

/// The next call of a function: still to come, copied, or one that can't be pinned.
#[derive(Serialize)]
pub struct CaughtCall {
    call: Option<pins::Call>,
    problem: Option<String>,
    /// Whether the phone still knows which call to copy.
    is_waiting: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum PinReply {
    Functions(Vec<pins::Function>),
    Caught(CaughtCall),
    Made(pinned::Made),
    Test(String),
    Done(()),
}

fn caught_call() -> CaughtCall {
    let (call, problem) = match pins::caught() {
        None => (None, None),
        Some(Ok(call)) => (Some(call), None),
        Some(Err(problem)) => (None, Some(problem)),
    };

    CaughtCall {
        call,
        problem,
        is_waiting: pins::waiting(),
    }
}

pub fn pin(command: PinCommand) -> Result<PinReply, String> {
    let _jobs = JobsAtHome::new();

    match command {
        PinCommand::Functions { source } => Ok(PinReply::Functions(pins::functions(&source))),
        PinCommand::Wait {
            chunk,
            line,
            parameters,
        } => {
            pins::wait_for(chunk, line, parameters);
            Ok(PinReply::Done(()))
        }
        PinCommand::Caught => Ok(PinReply::Caught(caught_call())),
        PinCommand::Forget => {
            pins::stop_waiting();
            Ok(PinReply::Done(()))
        }
        PinCommand::Make { pinned } => with_phone(|_| pinned::make(&pinned))?.map(PinReply::Made),
        PinCommand::Test { pinned } => {
            with_phone(|_| pinned::write_test(&pinned))?.map(PinReply::Test)
        }
    }
}

pub fn contrast() -> Result<Vec<ContrastFailure>, String> {
    with_phone(|simulator| {
        simulator
            .phone()
            .tree()
            .map(|tree| astral_core::app::ui_audit::screen_contrast(&tree))
            .unwrap_or_default()
    })
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum JudgeCommand {
    ExpectRest,
    EndRest,
    RestingTimers {
        source: String,
    },
    FallBehind,
    CatchUp,
    LookAlike,
    MadeAt {
        addon: String,
        offset: usize,
    },
    Makers {
        nodes: Vec<i32>,
    },
    Try {
        addon: String,
        trial: Trial,
    },
    GoOn {
        steps: usize,
    },
    TapOnce {
        source: String,
        line: usize,
    },
    SpaceOut {
        source: String,
        line: usize,
        minutes: u32,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum JudgeReply {
    Movements(Option<Movements>),
    Guarded(Vec<Guarded>),
    CatchUp(Option<CatchUp>),
    LookAlike(Vec<LookAlike>),
    Nodes(Vec<i64>),
    Makers(Vec<judge::Maker>),
    Tried(Tried),
    Rewritten(Option<Guarded>),
    Done(()),
}

pub fn judge(command: JudgeCommand) -> Result<JudgeReply, String> {
    match command {
        JudgeCommand::ExpectRest => with_phone(Simulator::expect_rest).map(JudgeReply::Done),
        JudgeCommand::EndRest => with_phone(Simulator::end_rest).map(JudgeReply::Movements),
        JudgeCommand::RestingTimers { source } => {
            Ok(JudgeReply::Guarded(guard::resting_timers(&source)))
        }
        JudgeCommand::FallBehind => with_phone(Simulator::fall_behind)?.map(JudgeReply::Done),
        JudgeCommand::CatchUp => with_phone(Simulator::catch_up).map(JudgeReply::CatchUp),
        JudgeCommand::LookAlike => {
            with_phone(|simulator| simulator.look_alike()).map(JudgeReply::LookAlike)
        }
        JudgeCommand::MadeAt { addon, offset } => with_phone(|simulator| {
            let screen = simulator.phone().tree().unwrap_or_default();

            JudgeReply::Nodes(judge::made_at(&screen, &addon, offset))
        }),
        JudgeCommand::Makers { nodes } => Ok(JudgeReply::Makers(judge::makers(&nodes))),
        JudgeCommand::Try { addon, trial } => {
            let trying = with_phone(|simulator| Trying::begin(simulator, &addon, &trial))??;
            let report = trying.report();
            TRYING.set(Some(trying));

            Ok(JudgeReply::Tried(report))
        }
        JudgeCommand::GoOn { steps } => with_phone(|simulator| {
            TRYING.with_borrow_mut(|trying| {
                let trying = trying.as_mut().ok_or("Nothing is being tried.")?;

                for _ in 0..steps {
                    trying.step(simulator);
                }

                Ok(JudgeReply::Tried(trying.report()))
            })
        })?,
        JudgeCommand::TapOnce { source, line } => {
            Ok(JudgeReply::Rewritten(guard::tapped_once(&source, line)))
        }
        JudgeCommand::SpaceOut {
            source,
            line,
            minutes,
        } => Ok(JudgeReply::Rewritten(guard::spaced_out(
            &source, line, minutes,
        ))),
    }
}

fn with_requests<T>(work: impl FnOnce(&mut Requests) -> T) -> T {
    work(locked(&REQUESTS).get_or_insert_with(Requests::default))
}

pub fn net_leave(leaving: &Leaving) -> Next {
    with_requests(|requests| requests.leave(leaving))
}

pub fn net_fail(failed: &Failed) -> Next {
    with_requests(|requests| requests.fail(failed))
}

pub fn net_arrive(arrived: Arrived) -> Result<Next, String> {
    with_requests(|requests| requests.arrive(arrived))
}

pub fn facts() -> Result<Value, String> {
    with_phone(|simulator| simulator.facts())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Recall {
    List {
        after: u64,
    },
    Look {
        moment: u64,
    },
    Chain {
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

pub fn keyboard(height: f64) -> Result<(), String> {
    with_phone(|simulator| simulator.set_keyboard(height))
}

#[derive(Deserialize)]
pub struct BridgeRequest {
    #[serde(default)]
    after: u64,
}

pub fn bridge(request: &BridgeRequest) -> Result<Vec<Value>, String> {
    with_phone(|simulator| simulator.phone().bridge().calls_after(request.after))
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum JournalReply {
    Moments(Vec<Listed>),
    Look(Option<Look>),
    Chain(Chain),
    Written(Written),
}

pub fn journal(recall: Recall) -> Result<JournalReply, String> {
    with_phone(|simulator| {
        let journal = simulator.journal();

        match recall {
            Recall::List { after } => JournalReply::Moments(journal.list(after)),
            Recall::Look { moment } => JournalReply::Look(journal.look(moment)),
            Recall::Chain { moment } => JournalReply::Chain(chain(journal, moment)),
            Recall::Scenario {
                name,
                folder,
                from,
                to,
            } => JournalReply::Written(write_scenario(
                journal,
                &with_har(|har| har.heard()),
                &name,
                &folder,
                from,
                to,
            )),
            Recall::PluginTest { plugin, from, to } => JournalReply::Written(write_plugin_test(
                journal,
                &plugin,
                &observed_calls(),
                from,
                to,
            )),
        }
    })
}

fn go_on_playing(now_ms: f64) -> Result<bool, String> {
    let mut playing = locked(&PLAYING);

    let Some(playing) = playing
        .as_mut()
        .filter(|playing| playing.progress().playing)
    else {
        return Ok(false);
    };

    with_phone(|simulator| playing.advance(simulator, now_ms))?;

    Ok(true)
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum TimelineCommand {
    Read { text: String },
    Edit { text: String, edit: Edit },
    Play { text: String, plugin: String },
    Progress,
    Stop,
}

#[derive(Serialize)]
pub struct Edited {
    text: String,
    timeline: Timeline,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum TimelineReply {
    Read(Edited),
    Progress(Option<timeline::Progress>),
}

fn read_timeline(text: String) -> Result<TimelineReply, String> {
    let timeline = timeline::read(&text)?;

    Ok(TimelineReply::Read(Edited { text, timeline }))
}

pub fn timeline(command: TimelineCommand) -> Result<TimelineReply, String> {
    match command {
        TimelineCommand::Read { text } => return read_timeline(text),
        TimelineCommand::Edit { text, edit } => {
            return read_timeline(timeline::edited(&text, &edit)?);
        }
        TimelineCommand::Play { text, plugin } => {
            *locked(&PLAYING) = Some(Playing::new(&text, &plugin)?);
        }
        TimelineCommand::Stop => {
            web_answers::plan([]);
            *locked(&PLAYING) = None;
        }
        TimelineCommand::Progress => {}
    }

    Ok(TimelineReply::Progress(
        locked(&PLAYING).as_ref().map(Playing::progress),
    ))
}

pub fn came_from(question: &Question) -> Result<Option<Trail>, String> {
    with_phone(|simulator| simulator.came_from(question))
}

pub fn why(node: i64) -> Result<Why, String> {
    with_phone(|simulator| simulator.why(node))
}

use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_core::lua::host::{self, activity};
use astral_core::network::http;
use serde::Serialize;
use serde_json::{Value, json};

use crate::hunt::{self, Deed};
use crate::simulator::{Moment, Simulator};

pub const STEP_MS: f64 = 50.0;
const SETTLING_TICKS: usize = 4;
const SETTLING_MS: f64 = 10.0;
const HOME: &str = "home";
const UNREACHABLE: &str = "The Internet connection appears to be offline.";
const NONCE: &str = "nonce";

/// A request that left the phone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sent {
    pub method: String,
    pub address: String,
    pub body: Value,
}

impl Sent {
    pub fn new(method: &str, address: &str, mut body: Value) -> Self {
        if let Some(fields) = body.as_object_mut() {
            fields.remove(NONCE);
        }

        Self {
            method: method.to_uppercase(),
            address: address.to_owned(),
            body,
        }
    }

    pub fn only_reads(&self) -> bool {
        matches!(self.method.as_str(), "GET" | "HEAD" | "OPTIONS")
    }
}

/// What left the simulated phone for Discord while someone counts.
#[derive(Clone, Debug, Default)]
pub struct Outbox {
    pub sent: Vec<Sent>,
    /// How much longer Discord takes to answer an addon.
    pub late_ms: f64,
}

struct Asked {
    request: u64,
    options: Value,
    is_new: bool,
}

static ASKED: Mutex<Vec<Asked>> = Mutex::new(Vec::new());

fn asked() -> MutexGuard<'static, Vec<Asked>> {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failure(options: &Value) -> Value {
    json!({
        "ok": false, "status": 0, "url": options["url"], "headers": {}, "body": "", "error": UNREACHABLE,
    })
}

/// Keeps every request an addon sends on the phone, so trying an addon never reaches a real server.
fn keep_requests() {
    asked().clear();
    http::set_host(http::Host {
        start: |request, options, _| {
            asked().push(Asked {
                request,
                options: options.clone(),
                is_new: true,
            });
        },
        cancel: |request| asked().retain(|asked| asked.request != request),
        finish: |_, options| Some(failure(options)),
        perform: failure,
    });
}

fn body_of(options: &Value) -> Value {
    let text = options["body"].as_str().unwrap_or_default();

    serde_json::from_str(text).unwrap_or_else(|_| {
        options
            .get("form")
            .or_else(|| options.get("body_base64"))
            .cloned()
            .unwrap_or_else(|| json!(text))
    })
}

/// A phone on which one addon is tried again and again from the same moment.
pub struct Stage {
    plugin: String,
    now_ms: f64,
    start: Moment,
    changed: Vec<(String, Value)>,
    fallbacks: Vec<(String, Value)>,
    effects: Vec<Value>,
    sent: Vec<Sent>,
    answers: bool,
}

impl Stage {
    pub fn new(simulator: &mut Simulator, plugin: &str) -> Result<Self, String> {
        {
            let _held = host::lock();
            host::find(plugin).ok_or_else(|| format!("{plugin} is not installed"))?;
        }

        keep_requests();
        activity::record(true);
        simulator.count_requests(Some(Outbox::default()));

        Ok(Self {
            plugin: plugin.to_owned(),
            now_ms: simulator.now_ms(),
            start: simulator.save_moment(),
            changed: Vec::new(),
            fallbacks: hunt::fallbacks(plugin),
            effects: Vec::new(),
            sent: Vec::new(),
            answers: true,
        })
    }

    pub fn plugin(&self) -> &str {
        &self.plugin
    }

    /// Puts Discord and the addon back to how they were at first, with some settings changed.
    pub fn begin_again(&mut self, simulator: &mut Simulator, settings: &[(String, Value)]) {
        asked().clear();
        simulator.visit(HOME);
        simulator.put_back(&self.start, true);

        for (key, _) in std::mem::take(&mut self.changed) {
            if let Some((_, value)) = self.fallbacks.iter().find(|(known, _)| *known == key) {
                hunt::set(&self.plugin, &key, value);
            }
        }

        for (key, value) in settings {
            hunt::set(&self.plugin, key, value);
        }

        self.changed = settings.to_vec();
        self.set_answers(simulator, true, 0.0);
        host::api::remove_storage(&self.plugin);
        host::set_enabled(&self.plugin, false);
        host::set_enabled(&self.plugin, true);
        self.settle(simulator);
        activity::clear();
        self.effects.clear();
        self.take_sent(simulator);
    }

    /// Whether servers answer at once, saying they cannot be reached, or stay silent; and how late Discord answers.
    pub fn set_answers(&mut self, simulator: &mut Simulator, on: bool, late_ms: f64) {
        self.answers = on;
        simulator.count_requests(Some(Outbox {
            sent: Vec::new(),
            late_ms,
        }));
    }

    fn collect_asked(&mut self) {
        let mut answered = Vec::new();

        for one in asked().iter_mut() {
            if std::mem::take(&mut one.is_new) {
                self.sent.push(Sent::new(
                    one.options["method"].as_str().unwrap_or("GET"),
                    one.options["url"].as_str().unwrap_or_default(),
                    body_of(&one.options),
                ));
            }

            if self.answers {
                answered.push((one.request, failure(&one.options)));
            }
        }

        if self.answers {
            asked().clear();
        }

        for (request, answer) in answered {
            http::completed(request, &answer);
        }
    }

    /// Lets some time pass at once, and returns when the phone wants to go on by itself.
    pub fn pass(&mut self, simulator: &mut Simulator, length_ms: f64) -> Option<f64> {
        simulator.phone().skip(length_ms);
        self.now_ms += length_ms;
        let ticked = simulator.tick(self.now_ms);
        self.effects.extend(ticked.effects);
        self.collect_asked();

        ticked.next
    }

    /// Lets what was just done play out, without waiting for timers.
    pub fn settle(&mut self, simulator: &mut Simulator) {
        for _ in 0..SETTLING_TICKS {
            self.pass(simulator, SETTLING_MS);
        }
    }

    /// Lets time pass until `is_over` says so, and returns how much passed, or nothing when it never did.
    pub fn wait(
        &mut self,
        simulator: &mut Simulator,
        length_ms: f64,
        mut is_over: impl FnMut(&mut Self, &mut Simulator) -> bool,
    ) -> Option<f64> {
        let begin = self.now_ms;

        while self.now_ms - begin < length_ms {
            self.pass(simulator, STEP_MS);

            if is_over(self, simulator) {
                return Some(self.now_ms - begin);
            }
        }

        None
    }

    pub fn act(&mut self, simulator: &mut Simulator, deed: &Deed) {
        hunt::act(simulator, &self.plugin, deed);
    }

    pub fn act_all(&mut self, simulator: &mut Simulator, deeds: &[Deed]) {
        for deed in deeds {
            self.act(simulator, deed);
            self.settle(simulator);
        }
    }

    pub fn take_effects(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.effects)
    }

    /// What left the phone since the last call, for Discord and for other servers.
    pub fn take_sent(&mut self, simulator: &mut Simulator) -> Vec<Sent> {
        self.collect_asked();
        let mut sent = simulator.take_sent();
        sent.append(&mut self.sent);

        sent
    }
}

//! Runs a script from an addon's `tests/phone` against a simulated phone, one piece per tick, so that the page
//! that shows the phone can follow it.

mod enums;
mod rules;
mod values;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use astral_core::lua::fn_keyword::desugar;
use astral_core::lua::host as lua_host;
use astral_core::lua::host::http::HttpResponse;
use astral_lint::assert_values;
use astral_pluto_vm::{Error, Kind, Value as LuaValue, Vm, randomness};
use serde::Serialize;
use serde_json::{Value, json};

use crate::hunt::restart;
use crate::routes::Touch;
use crate::simulator::Simulator;
use crate::web::WebAnswer;
pub use enums::{enum_blocks, lua_table};
pub use rules::{Rules, Standing};
use values::{from_json, text_of, to_json};

const LIBRARY: &str = include_str!("library.lua");
const NOT_RUNNING: &str = "the addon is not running";
const START_WITHIN_MS: f64 = 20_000.0;
const TICK: &str = "tick";
const SECOND_MS: f64 = 1000.0;
const LONGEST_ABOUT: usize = 80;
const ANSWERED: u16 = 200;

/// The calls that only look, which a list of a test's steps leaves out.
const LOOKS: [&str; 9] = [
    TICK, "clock", "time", "facts", "answer", "messages", "shows", "count", "eval",
];

type Answer = Arc<Mutex<Option<Option<HttpResponse>>>>;
type Act = fn(&mut Bench, &mut Simulator, &[Value]) -> Result<Value, String>;

/// Something a test did on the phone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TestStep {
    pub line: usize,
    pub act: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Progress {
    /// The test goes on after the phone's next tick.
    Running {
        line: usize,
    },
    Passed,
    Failed {
        line: usize,
        message: String,
    },
}

struct Bench {
    identifier: String,
    answers: Vec<Answer>,
}

/// A test that is running on a phone.
pub struct AddonTest {
    vm: Vm,
    body: LuaValue,
    file: String,
    bench: Bench,
    steps: Vec<TestStep>,
    line: usize,
    reply: Vec<LuaValue>,
    start_by: Option<f64>,
    is_started: bool,
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn text(arguments: &[Value], index: usize) -> &str {
    arguments
        .get(index)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn body_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|_| Value::from(String::from_utf8_lossy(bytes).into_owned()))
}

fn path_to<'a>(node: &'a Value, wanted: &str, above: &mut Vec<&'a Value>) -> bool {
    above.push(node);

    for child in node["children"].as_array().into_iter().flatten().rev() {
        if path_to(child, wanted, above) {
            return true;
        }
    }

    let is_wanted = node["props"]
        .as_object()
        .is_some_and(|props| props.values().any(|value| value == wanted));

    if !is_wanted {
        above.pop();
    }

    is_wanted
}

/// Why an addon does not run, when it does not.
fn addon_problem(identifier: &str) -> Option<String> {
    let addons = lua_host::plugins_json();
    let addon = addons
        .as_array()
        .into_iter()
        .flatten()
        .find(|addon| addon["id"] == identifier);

    match addon.and_then(|addon| addon["error"].as_str()) {
        Some(error) if !error.is_empty() => Some(error.to_owned()),
        _ if addon.is_some_and(|addon| addon["running"] == true) => None,
        _ => Some(NOT_RUNNING.to_owned()),
    }
}

impl Bench {
    fn of(identifier: &str) -> Self {
        Self {
            identifier: identifier.to_owned(),
            answers: Vec::new(),
        }
    }

    fn request(&mut self, simulator: &mut Simulator, arguments: &[Value]) -> Value {
        let body = arguments.get(2).cloned().unwrap_or_default();
        let slot = Answer::default();
        self.answers.push(slot.clone());
        simulator.request_then(
            text(arguments, 0),
            text(arguments, 1),
            &body,
            move |_, answer| *locked(&slot) = Some(answer),
        );

        json!(self.answers.len())
    }

    fn answer(&self, arguments: &[Value]) -> Value {
        let sent = arguments
            .first()
            .and_then(Value::as_u64)
            .and_then(|id| self.answers.get(usize::try_from(id).ok()?.checked_sub(1)?))
            .and_then(|answer| locked(answer).clone());

        match sent {
            None => Value::Null,
            Some(None) => json!({ "blocked": true }),
            Some(Some(response)) => {
                json!({ "status": response.status, "body": body_of(&response.body) })
            }
        }
    }

    fn set(&self, key: &str, value: &Value) -> Result<(), String> {
        let identifier = &self.identifier;

        match value {
            Value::Bool(on) => lua_host::ui::set_switch(identifier, key, *on),
            Value::Number(number) => {
                lua_host::ui::set_number(identifier, key, number.as_f64().unwrap_or_default());
            }
            Value::String(chosen) => {
                lua_host::ui::set_choice(identifier, key, chosen);
                lua_host::ui::set_text(identifier, key, chosen);
            }
            _ => {
                return Err(format!(
                    "phone.set: {key} takes a switch, a number or a text"
                ));
            }
        }

        Ok(())
    }
}

fn press(simulator: &mut Simulator, label: &str) -> bool {
    let Some(tree) = simulator.phone().tree() else {
        return false;
    };

    let mut above = Vec::new();

    if !path_to(&tree, label, &mut above) {
        return false;
    }

    let nodes: Vec<i32> = above
        .iter()
        .rev()
        .filter_map(|node| i32::try_from(node["id"].as_i64()?).ok())
        .collect();

    simulator.touch(&nodes, Touch::Tap)
}

fn shows(simulator: &mut Simulator, wanted: &str) -> bool {
    let tree = simulator.phone().tree().unwrap_or_default();

    path_to(&tree, wanted, &mut Vec::new())
}

/// How many views show `wanted`.
fn count(node: &Value, wanted: &str) -> usize {
    let shown = node["props"]
        .as_object()
        .is_some_and(|props| props.values().any(|value| value == wanted));
    let below: usize = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|child| count(child, wanted))
        .sum();

    usize::from(shown) + below
}

fn messages(simulator: &Simulator, side: &str, channel: &str) -> Value {
    let world = if side == "server" {
        simulator.server()
    } else {
        simulator.client()
    };

    world
        .messages
        .get(channel)
        .into_iter()
        .flat_map(|messages| messages.values().cloned())
        .collect()
}

fn answer_for(url: &str, answer: &Value) -> Result<WebAnswer, String> {
    let status = match &answer["status"] {
        Value::Null => json!(ANSWERED),
        status => status.clone(),
    };

    serde_json::from_value(json!({ "url": url, "status": status, "body": answer["body"] }))
        .map_err(|_| "phone.web: an answer has a status and a body".to_owned())
}

const ACTS: [(&str, Act); 20] = [
    ("clock", |_, simulator, _| {
        Ok(json!(simulator.now_ms() / SECOND_MS))
    }),
    ("time", |_, simulator, _| {
        Ok(json!((simulator.now_ms() / SECOND_MS) as i64))
    }),
    ("request", |bench, simulator, arguments| {
        Ok(bench.request(simulator, arguments))
    }),
    ("answer", |bench, _, arguments| Ok(bench.answer(arguments))),
    ("act", |_, simulator, arguments| {
        simulator.act_as(arguments.first().unwrap_or(&Value::Null))
    }),
    ("gateway", |_, simulator, arguments| {
        simulator.gateway(json!({
            "op": 0,
            "s": 1,
            "t": text(arguments, 0),
            "d": arguments.get(1),
        }));
        Ok(Value::Null)
    }),
    ("network", |_, simulator, arguments| {
        let mode = serde_json::from_value(json!(text(arguments, 0)))
            .map_err(|_| "phone.network: unknown network".to_owned())?;
        simulator.set_network(mode);
        Ok(Value::Null)
    }),
    ("change_channel", |_, simulator, arguments| {
        simulator.change_channel(text(arguments, 0), arguments.get(1).unwrap_or(&Value::Null));
        Ok(Value::Null)
    }),
    ("fall_behind", |_, simulator, _| {
        simulator.fall_behind().map(|()| Value::Null)
    }),
    ("catch_up", |_, simulator, _| {
        Ok(json!(simulator.catch_up()))
    }),
    ("facts", |_, simulator, _| Ok(simulator.facts())),
    ("messages", |_, simulator, arguments| {
        Ok(messages(simulator, text(arguments, 0), text(arguments, 1)))
    }),
    ("shows", |_, simulator, arguments| {
        Ok(json!(shows(simulator, text(arguments, 0))))
    }),
    ("count", |_, simulator, arguments| {
        let tree = simulator.phone().tree().unwrap_or_default();

        Ok(json!(count(&tree, text(arguments, 0))))
    }),
    ("press", |_, simulator, arguments| {
        Ok(json!(press(simulator, text(arguments, 0))))
    }),
    ("set", |bench, _, arguments| {
        bench
            .set(text(arguments, 0), arguments.get(1).unwrap_or(&Value::Null))
            .map(|()| Value::Null)
    }),
    ("web", |_, simulator, arguments| {
        let answer = arguments.get(1).unwrap_or(&Value::Null);
        let answer = answer_for(text(arguments, 0), answer)?;
        simulator.web.give(answer);
        Ok(Value::Null)
    }),
    ("restart", |bench, _, arguments| {
        let start = arguments
            .first()
            .and_then(Value::as_u64)
            .and_then(|start| u32::try_from(start).ok());
        randomness::choose(start);
        restart(&bench.identifier);
        Ok(Value::Null)
    }),
    ("view_as", |_, simulator, arguments| {
        let roles = arguments.first().and_then(Value::as_array).map(|roles| {
            roles
                .iter()
                .filter_map(|role| role.as_str().map(str::to_owned))
                .collect()
        });
        simulator.view_as(roles);
        Ok(Value::Null)
    }),
    ("eval", |bench, _, arguments| {
        Ok(Value::from(lua_host::eval(
            &bench.identifier,
            text(arguments, 0),
        )))
    }),
];

fn act(
    bench: &mut Bench,
    simulator: &mut Simulator,
    name: &str,
    arguments: &[Value],
) -> Result<Value, String> {
    let (_, act) = ACTS
        .iter()
        .find(|(known, _)| *known == name)
        .ok_or_else(|| format!("phone.{name} does not exist"))?;

    act(bench, simulator, arguments)
}

fn message_of(error: &Error) -> String {
    text_of(&error.value())
}

fn about(arguments: &[Value]) -> String {
    let words: Vec<String> = arguments
        .iter()
        .filter(|argument| !argument.is_null())
        .map(|argument| {
            argument
                .as_str()
                .map_or_else(|| argument.to_string(), str::to_owned)
        })
        .collect();

    words.join(" ").chars().take(LONGEST_ABOUT).collect()
}

fn line_of(value: Option<&LuaValue>) -> Option<usize> {
    value
        .and_then(LuaValue::to_integer)
        .and_then(|line| usize::try_from(line).ok())
}

/// The line a failed test's message starts with, as `line 4: ...` or `file.lua:4: ...`.
fn named_line(message: &str, file: &str) -> Option<usize> {
    let rest = message
        .strip_prefix("line ")
        .or_else(|| message.strip_prefix(file)?.strip_prefix(':'))?;

    rest.split(':').next()?.parse().ok()
}

impl Drop for AddonTest {
    fn drop(&mut self) {
        randomness::choose(None);
    }
}

/// A test file with the functions it may use, before anything of it ran.
struct Loaded {
    vm: Vm,
    test: LuaValue,
    library: Vec<LuaValue>,
}

impl Loaded {
    fn new(file: &str, source: &str) -> Result<Loaded, String> {
        let mut vm = Vm::new();
        let chunk = format!("@{file}");
        let library = vm
            .load(LIBRARY.as_bytes(), "=phone")
            .map_err(|error| message_of(&error))?;
        let debug = LuaValue::Table(vm.debug_library());
        let library = vm
            .call(
                library,
                vec![LuaValue::str(&lua_table()), LuaValue::str(&chunk), debug],
            )
            .map_err(|error| message_of(&error))?;

        vm.run(assert_values::RUNTIME.as_bytes(), "=assert-values")
            .map_err(|error| message_of(&error))?;

        let written = assert_values::with_values(source);
        let test = vm
            .load(&desugar(written.as_bytes()), &chunk)
            .map_err(|error| message_of(&error))?;

        Ok(Loaded { vm, test, library })
    }
}

impl AddonTest {
    /// Loads the test `source` of the addon `identifier`. `file` names it in messages.
    pub fn load(identifier: &str, file: &str, source: &str) -> Result<AddonTest, String> {
        let Loaded {
            mut vm,
            test,
            library,
        } = Loaded::new(file, source)?;
        let body = vm.create_coroutine(library.into_iter().next().unwrap_or(LuaValue::Nil));

        Ok(AddonTest {
            vm,
            body,
            file: file.to_owned(),
            bench: Bench::of(identifier),
            steps: Vec::new(),
            line: 0,
            reply: vec![test],
            start_by: None,
            is_started: false,
        })
    }

    /// What the test did since the last call.
    pub fn take_steps(&mut self) -> Vec<TestStep> {
        std::mem::take(&mut self.steps)
    }

    /// Runs the test until it waits for the phone's next tick or ends. It begins once the addon runs.
    pub fn advance(&mut self, simulator: &mut Simulator) -> Progress {
        if !self.is_started {
            if let Some(waiting) = self.wait_for_addon(simulator.now_ms()) {
                return waiting;
            }

            self.is_started = true;
        }

        loop {
            let asked = match self.resume() {
                Ok(asked) => asked,
                Err(error) => return self.failed(message_of(&error)),
            };

            let act = match asked.first().map(LuaValue::kind) {
                Some(Kind::Bool(true)) => return self.passed(),
                Some(Kind::Str(_)) => text_of(&asked[0]),
                _ => {
                    let message = asked.get(1).map(text_of).unwrap_or_default();
                    self.line = named_line(&message, &self.file).unwrap_or(self.line);
                    return self.failed(message);
                }
            };

            self.line = line_of(asked.get(1)).unwrap_or(self.line);

            if act == TICK {
                self.reply = vec![LuaValue::Bool(true)];
                return Progress::Running { line: self.line };
            }

            let answer = asked
                .get(2)
                .map_or(Ok(Value::Null), to_json)
                .and_then(|arguments| self.perform(simulator, &act, &arguments));

            self.reply = match answer {
                Ok(answer) => vec![LuaValue::Bool(true), from_json(&mut self.vm, &answer)],
                Err(problem) => vec![LuaValue::Bool(false), LuaValue::str(&problem)],
            };
        }
    }

    fn wait_for_addon(&mut self, now_ms: f64) -> Option<Progress> {
        let problem = addon_problem(&self.bench.identifier)?;
        let start_by = *self.start_by.get_or_insert(now_ms + START_WITHIN_MS);

        Some(if problem == NOT_RUNNING && now_ms < start_by {
            Progress::Running { line: self.line }
        } else {
            Progress::Failed {
                line: self.line,
                message: problem,
            }
        })
    }

    fn resume(&mut self) -> Result<Vec<LuaValue>, Error> {
        let reply = std::mem::take(&mut self.reply);
        let body = self.body.clone();

        match body.kind() {
            Kind::Thread(body) => self.vm.resume(&body, reply),
            _ => Ok(Vec::new()),
        }
    }

    fn perform(
        &mut self,
        simulator: &mut Simulator,
        name: &str,
        arguments: &Value,
    ) -> Result<Value, String> {
        let arguments = arguments.as_array().map(Vec::as_slice).unwrap_or_default();
        let answer = act(&mut self.bench, simulator, name, arguments)?;
        let is_repeated = name == "press" && answer == false;

        if !LOOKS.contains(&name) && !is_repeated {
            self.steps.push(TestStep {
                line: self.line,
                act: name.to_owned(),
                about: about(arguments),
            });
        }

        Ok(answer)
    }

    fn passed(&self) -> Progress {
        match addon_problem(&self.bench.identifier) {
            None => Progress::Passed,
            Some(problem) => Progress::Failed {
                line: self.line,
                message: format!("the addon stopped: {problem}"),
            },
        }
    }

    fn failed(&self, message: String) -> Progress {
        let message = match addon_problem(&self.bench.identifier) {
            None => message,
            Some(problem) => format!("{message}\nthe addon stopped: {problem}"),
        };

        Progress::Failed {
            line: self.line,
            message,
        }
    }
}

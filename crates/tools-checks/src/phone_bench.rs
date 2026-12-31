use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astral_core::lua::fn_keyword::desugar;
use astral_core::lua::host as lua_host;
use astral_core::lua::host::http::HttpResponse;
use astral_lint::assert_values;
use astral_phone::{Simulator, Touch};
use astral_pluto_vm::{Error, Value as LuaValue, Vm};
use serde_json::{Value, json};

use astral_tools_build::flags::Flags;
use astral_tools_build::{files, repo, signing};

use crate::vm_json::{from_json, to_json};
use crate::vm_runner;

const LIBRARY: &str = include_str!("../../tools/support/phone-bench.lua");
const START_TIMEOUT: Duration = Duration::from_secs(20);
const TICK: Duration = Duration::from_millis(5);
const FIRST_SCREEN: &str = "flow";
const ANDROID: &str = "android";

type Answer = Arc<Mutex<Option<Option<HttpResponse>>>>;
type Act = fn(&mut Bench, &[Value]) -> Result<Value, String>;

struct Bench {
    simulator: Simulator,
    identifier: String,
    answers: Vec<Answer>,
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn text(arguments: &[Value], index: usize) -> &str {
    arguments
        .get(index)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let mut failure = None;

    files::walk(
        from,
        &|path| path.components().any(|part| part.as_os_str() == "tests"),
        &mut |path| {
            if let Ok(relative) = path.strip_prefix(from)
                && path.is_file()
                && let Err(error) = files::copy(path, &to.join(relative))
            {
                failure = Some(error);
            }
        },
    );

    failure.map_or(Ok(()), Err)
}

fn add_screen(simulator: &mut Simulator, name: &str) -> Result<(), String> {
    let path = repo::path(&["apps", "web", "public", "screens", &format!("{name}.bin")]);

    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(());
    };

    simulator.add_screen(name, &bytes).map(|_| ())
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

fn body_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|_| Value::from(String::from_utf8_lossy(bytes).into_owned()))
}

fn listed(identifier: &str) -> Value {
    lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == identifier)
        .cloned()
        .unwrap_or_default()
}

fn problem_of(plugin: &Value) -> Option<String> {
    match plugin["error"].as_str().unwrap_or_default() {
        "" if plugin["running"] == true => None,
        "" => Some("the addon is not running".to_owned()),
        error => Some(error.to_owned()),
    }
}

impl Bench {
    fn start(folder: &Path, platform: &str, work: &Path) -> Result<Bench, String> {
        let manifest = signing::read_manifest(folder)?;
        copy_folder(folder, &work.join("plugins").join(signing::name_of(folder)))?;
        std::fs::write(
            work.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .map_err(|error| format!("Failed to write the bench's settings: {error}"))?;

        let setup = serde_json::from_value(json!({
            "root": repo::text(work),
            "version": "9.0.0",
            "now_ms": now_ms(),
            "scene": "usual",
            "device": { "android": platform == ANDROID },
        }))
        .map_err(|error| format!("Failed to describe the bench's phone: {error}"))?;
        let mut simulator = Simulator::start(setup, |_| Value::Null)?;
        add_screen(&mut simulator, FIRST_SCREEN)?;
        simulator.boot();
        simulator.lift_rate_limits();

        let mut bench = Bench {
            simulator,
            identifier: manifest.id,
            answers: Vec::new(),
        };

        bench.wait_for_start()?;

        Ok(bench)
    }

    fn wait_for_start(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + START_TIMEOUT;

        loop {
            self.tick()?;
            let plugin = listed(&self.identifier);
            let problem = problem_of(&plugin);

            if problem.is_none() {
                return Ok(());
            }

            if Instant::now() > deadline || !plugin["error"].as_str().unwrap_or_default().is_empty()
            {
                return Err(problem.unwrap_or_default());
            }
        }
    }

    fn tick(&mut self) -> Result<(), String> {
        std::thread::sleep(TICK);
        let ticked = self.simulator.tick(now_ms());

        for load in ticked
            .effects
            .iter()
            .filter(|effect| effect["kind"] == "load")
        {
            add_screen(
                &mut self.simulator,
                load["name"].as_str().unwrap_or_default(),
            )?;
        }

        Ok(())
    }

    fn request(&mut self, arguments: &[Value]) -> Value {
        let body = arguments.get(2).cloned().unwrap_or_default();
        let slot = Answer::default();
        self.answers.push(slot.clone());
        self.simulator.request_then(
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

    fn press(&mut self, label: &str) -> bool {
        let Some(tree) = self.simulator.phone().tree() else {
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

        self.simulator.touch(&nodes, Touch::Tap)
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

    fn messages(&self, side: &str, channel: &str) -> Value {
        let world = if side == "server" {
            self.simulator.server()
        } else {
            self.simulator.client()
        };

        world
            .messages
            .get(channel)
            .into_iter()
            .flat_map(|messages| messages.values().cloned())
            .collect()
    }
}

const ACTS: [(&str, Act); 16] = [
    ("tick", |bench, _| bench.tick().map(|()| Value::Null)),
    ("request", |bench, arguments| Ok(bench.request(arguments))),
    ("answer", |bench, arguments| Ok(bench.answer(arguments))),
    ("act", |bench, arguments| {
        bench
            .simulator
            .act_as(arguments.first().unwrap_or(&Value::Null))
    }),
    ("gateway", |bench, arguments| {
        bench.simulator.gateway(json!({
            "op": 0,
            "s": 1,
            "t": text(arguments, 0),
            "d": arguments.get(1),
        }));
        Ok(Value::Null)
    }),
    ("network", |bench, arguments| {
        let mode = serde_json::from_value(json!(text(arguments, 0)))
            .map_err(|_| "phone.network: unknown network".to_owned())?;
        bench.simulator.set_network(mode);
        Ok(Value::Null)
    }),
    ("change_channel", |bench, arguments| {
        bench
            .simulator
            .change_channel(text(arguments, 0), arguments.get(1).unwrap_or(&Value::Null));
        Ok(Value::Null)
    }),
    ("fall_behind", |bench, _| {
        bench.simulator.fall_behind().map(|()| Value::Null)
    }),
    ("catch_up", |bench, _| Ok(json!(bench.simulator.catch_up()))),
    ("facts", |bench, _| Ok(bench.simulator.facts())),
    ("messages", |bench, arguments| {
        Ok(bench.messages(text(arguments, 0), text(arguments, 1)))
    }),
    ("shows", |bench, arguments| {
        let tree = bench.simulator.phone().tree().unwrap_or_default();
        Ok(json!(path_to(&tree, text(arguments, 0), &mut Vec::new())))
    }),
    ("press", |bench, arguments| {
        Ok(json!(bench.press(text(arguments, 0))))
    }),
    ("set", |bench, arguments| {
        bench
            .set(text(arguments, 0), arguments.get(1).unwrap_or(&Value::Null))
            .map(|()| Value::Null)
    }),
    ("view_as", |bench, arguments| {
        let roles = arguments.first().and_then(Value::as_array).map(|roles| {
            roles
                .iter()
                .filter_map(|role| role.as_str().map(str::to_owned))
                .collect()
        });
        bench.simulator.view_as(roles);
        Ok(Value::Null)
    }),
    ("eval", |bench, arguments| {
        Ok(Value::from(lua_host::eval(
            &bench.identifier,
            text(arguments, 0),
        )))
    }),
];

fn native(name: &'static str, bench: &Rc<RefCell<Bench>>, act: Act) -> LuaValue {
    let bench = bench.clone();

    LuaValue::native(name, move |vm: &mut Vm, arguments: Vec<LuaValue>| {
        let arguments = arguments
            .iter()
            .map(to_json)
            .collect::<Result<Vec<_>, Error>>()?;
        let answer = act(&mut bench.borrow_mut(), &arguments).map_err(Error::message)?;

        Ok(vec![from_json(vm, &answer)])
    })
}

fn run_script(bench: &Rc<RefCell<Bench>>, test: &Path) -> Result<(), String> {
    let mut vm = vm_runner::prepared(&[])?;
    let acts = ACTS
        .iter()
        .map(|(name, act)| (*name, native(name, bench, *act)))
        .collect();
    let acts = vm_runner::library(&mut vm, acts);
    let library = vm_runner::load(&mut vm, LIBRARY.as_bytes(), "=phone-bench")?;
    let enums = LuaValue::str(&crate::lua_enums::lua_table());
    vm.call(library, vec![LuaValue::Table(acts), enums])
        .map_err(|error| vm_runner::message_of(&error))?;

    let shows_values =
        vm_runner::load(&mut vm, assert_values::RUNTIME.as_bytes(), "=assert-values")?;
    vm.call(shows_values, Vec::new())
        .map_err(|error| vm_runner::message_of(&error))?;

    let source = std::fs::read_to_string(test)
        .map_err(|error| format!("Failed to read {}: {error}", test.display()))?;
    let source = assert_values::with_values(&source);

    let script = vm_runner::load(
        &mut vm,
        &desugar(source.as_bytes()),
        &format!("@{}", test.display()),
    )?;
    vm.call(script, Vec::new())
        .map(|_| ())
        .map_err(|error| vm_runner::message_of(&error))
}

/// The tests of `folder` that run against the simulated phone and the real addon system.
pub fn tests_of(folder: &Path) -> Vec<PathBuf> {
    let mut tests: Vec<PathBuf> = std::fs::read_dir(folder.join("tests").join("phone"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    tests.sort();
    tests
}

pub fn run_test(folder: &Path, test: &Path, platform: &str) -> Result<(), String> {
    let work = repo::scratch()?;
    let bench = Rc::new(RefCell::new(Bench::start(folder, platform, &work.0)?));
    let outcome = run_script(&bench, test);
    let problem = problem_of(&listed(&bench.borrow().identifier));
    lua_host::stop();

    match (outcome, problem) {
        (Err(error), Some(problem)) => Err(format!("{error}\nthe addon stopped: {problem}")),
        (Err(error), None) => Err(error),
        (Ok(()), Some(problem)) => Err(format!("the addon stopped: {problem}")),
        (Ok(()), None) => Ok(()),
    }
}

/// Runs each phone test in a process of its own, because the addon system lives once per process.
pub fn run_folder(folder: &Path, platform: &str) -> Result<usize, String> {
    let tests = tests_of(folder);

    if tests.is_empty() {
        return Ok(0);
    }

    let program = std::env::current_exe()
        .map_err(|error| format!("Failed to find the astral command: {error}"))?;

    for test in &tests {
        let output = std::process::Command::new(&program)
            .arg("phone-test")
            .args([folder, test.as_path()])
            .args(["--platform", platform])
            .output()
            .map_err(|error| format!("Failed to run {}: {error}", test.display()))?;

        if !output.status.success() {
            return Err(format!(
                "{} ({platform}): {}{}",
                test.display(),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }

    Ok(tests.len())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("phone-test")
        .string("platform", "ios")
        .parse(arguments)?;

    let [folder, test] = flags.rest.as_slice() else {
        return Err("phone-test needs a plugin folder and a test file".into());
    };

    run_test(Path::new(folder), Path::new(test), &flags.get("platform"))?;
    println!("{test} ok");

    Ok(())
}

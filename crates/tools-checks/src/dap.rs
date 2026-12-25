use std::collections::BTreeSet;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::framing::{frame, read_message};
use astral_devices::dev::{Dev, DevClient};
use astral_tools_build::signing;

const THREAD: i64 = 1;
const STATE_EVERY: Duration = Duration::from_millis(150);
const LOGS_EVERY: Duration = Duration::from_secs(1);
const SOURCE_EXTENSIONS: [&str; 2] = ["pluto", "lua"];

pub struct Plugin {
    pub folder: PathBuf,
    pub id: String,
    pub main: String,
}

impl Plugin {
    pub fn open(folder: &Path) -> Result<Plugin, String> {
        let manifest = signing::read_manifest(folder)?;

        Ok(Plugin {
            folder: folder.to_path_buf(),
            id: manifest.id,
            main: manifest.main,
        })
    }

    pub fn chunk_for(&self, file: &Path) -> Option<String> {
        let relative = file.strip_prefix(&self.folder).ok()?;

        if relative == Path::new(&self.main) {
            return Some(self.id.clone());
        }

        let module: Vec<String> = relative
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();

        Some(format!("{}/{}", self.id, module.join(".")))
    }

    pub fn file_for(&self, chunk: &str) -> Option<PathBuf> {
        if chunk == self.id {
            return Some(self.folder.join(&self.main));
        }

        let module = chunk.strip_prefix(&format!("{}/", self.id))?;
        let base = self.folder.join(module.replace('.', "/"));

        SOURCE_EXTENSIONS
            .iter()
            .map(|extension| base.with_extension(extension))
            .find(|path| path.is_file())
    }
}

#[derive(Clone)]
struct Output {
    sequence: Arc<AtomicI64>,
    stream: Arc<Mutex<std::io::Stdout>>,
}

impl Output {
    fn send(&self, mut message: Value) {
        message["seq"] = json!(self.sequence.fetch_add(1, Ordering::Relaxed));
        let mut stream = self
            .stream
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = stream.write_all(&frame(&message));
        let _ = stream.flush();
    }

    fn event(&self, event: &str, body: &Value) {
        self.send(json!({ "type": "event", "event": event, "body": body.clone() }));
    }

    fn respond(&self, request: &Value, result: Result<Value, String>) {
        let mut response = json!({
            "type": "response",
            "request_seq": request["seq"],
            "command": request["command"],
            "success": result.is_ok(),
        });

        match result {
            Ok(body) => response["body"] = body,
            Err(message) => response["message"] = json!(message),
        }

        self.send(response);
    }
}

fn debug(client: &DevClient, request: &Value) -> Result<Value, String> {
    let reply = client.json("POST", "/debug", request)?;
    let parsed: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the debugger reply: {error}"))?;

    match parsed["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(parsed),
    }
}

/// The event for a pause, with what went wrong when the condition of a breakpoint failed.
pub fn stopped(state: &Value) -> Value {
    let mut event =
        json!({ "reason": state["reason"], "threadId": THREAD, "allThreadsStopped": true });

    if let Some(problem) = state["problem"].as_str() {
        event["description"] = json!(if state["reason"] == "exception" {
            "Paused on an error"
        } else {
            "Paused because the condition failed"
        });
        event["text"] = json!(problem);
    }

    event
}

/// What an editor shows for each breakpoint it asked for. `lines` are those with code.
pub fn checked_breakpoints(
    wanted: &[Value],
    lines: &Result<BTreeSet<i32>, String>,
    problems: &[Value],
) -> Vec<Value> {
    wanted
        .iter()
        .map(|breakpoint| {
            let line = &breakpoint["line"];
            let refused = problems.iter().find(|problem| problem["line"] == *line);

            let has_code = |lines: &BTreeSet<i32>| {
                line.as_i64()
                    .and_then(|line| i32::try_from(line).ok())
                    .is_some_and(|line| lines.contains(&line))
            };

            let problem = match (refused, lines) {
                (Some(refused), _) => refused["error"].as_str(),
                (None, Err(error)) => Some(error.as_str()),
                (None, Ok(lines)) if !has_code(lines) => Some("This line has no code to stop at"),
                _ => None,
            };

            match problem {
                Some(problem) => json!({ "verified": false, "line": line, "message": problem }),
                None => json!({ "verified": true, "line": line }),
            }
        })
        .collect()
}

fn watch_state(client: &DevClient, output: &Output, running: &AtomicBool) {
    let mut seen: Option<u64> = None;

    while running.load(Ordering::Relaxed) {
        if let Ok(state) = debug(client, &json!({ "command": "state" })) {
            let pause = state["pause"]
                .as_u64()
                .filter(|_| state["paused"] == json!(true));

            match (seen, pause) {
                (_, Some(number)) if seen != Some(number) => {
                    output.event("stopped", &stopped(&state));
                }
                (Some(_), None) => output.event(
                    "continued",
                    &json!({ "threadId": THREAD, "allThreadsContinued": true }),
                ),
                _ => {}
            }

            seen = pause;
        }

        std::thread::sleep(STATE_EVERY);
    }
}

fn watch_logs(client: &DevClient, output: &Output, running: &AtomicBool) {
    let mut since = 0;

    while running.load(Ordering::Relaxed) {
        if let Ok(reply) = client.request("GET", &format!("/logs?since={since}"), None) {
            let entries: Vec<Value> = serde_json::from_str(&reply).unwrap_or_default();

            for entry in entries {
                since = entry["id"].as_i64().unwrap_or(since);
                let line = entry["line"].as_str().unwrap_or_default();
                output.event(
                    "output",
                    &json!({ "category": "console", "output": format!("{line}\n") }),
                );
            }
        }

        std::thread::sleep(LOGS_EVERY);
    }
}

fn exception_filters() -> Value {
    json!([
        {
            "filter": "uncaught",
            "label": "Uncaught errors",
            "description": "Pauses where an error is raised that the addon doesn't catch",
            "default": true,
        },
        {
            "filter": "all",
            "label": "All errors",
            "description": "Also pauses on errors that pcall, xpcall or try catch",
            "default": false,
        },
    ])
}

struct Session {
    output: Output,
    plugin: Option<Plugin>,
    client: Option<DevClient>,
    device: Option<Dev>,
    running: Arc<AtomicBool>,
}

impl Session {
    fn client(&self) -> Result<&DevClient, String> {
        self.client
            .as_ref()
            .ok_or_else(|| "launch or attach first".to_owned())
    }

    fn plugin(&self) -> Result<&Plugin, String> {
        self.plugin
            .as_ref()
            .ok_or_else(|| "launch or attach first".to_owned())
    }

    fn start(&mut self, arguments: &Value, push: bool) -> Result<Value, String> {
        let folder = arguments["plugin"]
            .as_str()
            .filter(|folder| !folder.is_empty())
            .ok_or("set plugin to the plugin folder in launch.json")?;
        let plugin = Plugin::open(Path::new(folder))?;
        let mut device = Dev::new();
        device.forward()?;
        let client = device.client();

        if push && arguments["push"].as_bool() != Some(false) {
            device.upload(&plugin.folder)?;
        }

        debug(&client, &json!({ "command": "attach" }))?;

        for watcher in [watch_state, watch_logs] {
            let (client, output, running) = (
                client.clone(),
                self.output.clone(),
                Arc::clone(&self.running),
            );
            std::thread::spawn(move || watcher(&client, &output, &running));
        }

        self.plugin = Some(plugin);
        self.client = Some(client);
        self.device = Some(device);

        Ok(json!({}))
    }

    fn breakpoints(&self, arguments: &Value) -> Result<Value, String> {
        let path = arguments["source"]["path"].as_str().unwrap_or_default();
        let wanted = arguments["breakpoints"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        let Some(chunk) = self.plugin()?.chunk_for(Path::new(path)) else {
            let outside = Err("This file is not part of the plugin".to_owned());
            return Ok(json!({ "breakpoints": checked_breakpoints(&wanted, &outside, &[]) }));
        };

        let lines = std::fs::read_to_string(path)
            .map_err(|error| format!("Failed to read {path}: {error}"))
            .and_then(|source| astral_core::lua::compiler::lines_with_code(&source));
        let numbers: Vec<&Value> = wanted.iter().map(|wanted| &wanted["line"]).collect();
        let reply = debug(
            self.client()?,
            &json!({
                "command": "breakpoints",
                "chunk": chunk,
                "breakpoints": wanted,
                "lines": numbers,
            }),
        )?;
        let problems = reply["problems"].as_array().cloned().unwrap_or_default();

        Ok(json!({ "breakpoints": checked_breakpoints(&wanted, &lines, &problems) }))
    }

    fn stack(&self) -> Result<Value, String> {
        let plugin = self.plugin()?;
        let frames: Vec<Value> = debug(self.client()?, &json!({ "command": "stack" }))?
            .as_array()
            .into_iter()
            .flatten()
            .map(|frame| {
                let source = frame["chunk"]
                    .as_str()
                    .and_then(|chunk| plugin.file_for(chunk))
                    .map(|path| json!({ "name": path.file_name().map(|name| name.to_string_lossy().into_owned()), "path": path }));
                json!({
                    "id": frame["id"],
                    "name": frame["name"],
                    "line": frame["line"],
                    "column": 1,
                    "source": source,
                })
            })
            .collect();

        Ok(json!({ "stackFrames": frames, "totalFrames": frames.len() }))
    }

    fn scopes(&self, arguments: &Value) -> Result<Value, String> {
        let scopes: Vec<Value> = debug(self.client()?, &json!({ "command": "scopes", "frame": arguments["frameId"] }))?
            .as_array()
            .into_iter()
            .flatten()
            .map(|scope| json!({ "name": scope["name"], "variablesReference": scope["reference"], "expensive": false }))
            .collect();

        Ok(json!({ "scopes": scopes }))
    }

    fn variables(&self, arguments: &Value) -> Result<Value, String> {
        let request =
            json!({ "command": "variables", "reference": arguments["variablesReference"] });
        let variables: Vec<Value> = debug(self.client()?, &request)?
            .as_array()
            .into_iter()
            .flatten()
            .map(|variable| {
                json!({
                    "name": variable["name"],
                    "value": variable["value"],
                    "type": variable["type"],
                    "variablesReference": variable["reference"],
                })
            })
            .collect();

        Ok(json!({ "variables": variables }))
    }

    fn evaluate(&self, arguments: &Value) -> Result<Value, String> {
        let request = json!({
            "command": "evaluate",
            "frame": arguments["frameId"].as_i64().unwrap_or(0),
            "expression": arguments["expression"],
        });
        let reply = debug(self.client()?, &request)?;

        Ok(
            json!({ "result": reply["value"], "type": reply["type"], "variablesReference": reply["reference"] }),
        )
    }

    fn exceptions(&self, arguments: &Value) -> Result<Value, String> {
        debug(
            self.client()?,
            &json!({ "command": "exceptions", "filters": arguments["filters"] }),
        )?;

        Ok(json!({}))
    }

    fn exception_info(&self) -> Result<Value, String> {
        let state = debug(self.client()?, &json!({ "command": "state" }))?;

        Ok(json!({
            "exceptionId": "error",
            "description": state["problem"],
            "breakMode": "always",
        }))
    }

    fn set_variable(&self, arguments: &Value) -> Result<Value, String> {
        let request = json!({
            "command": "set",
            "reference": arguments["variablesReference"],
            "name": arguments["name"],
            "value": arguments["value"],
        });
        let changed = debug(self.client()?, &request)?;

        Ok(json!({
            "value": changed["value"],
            "type": changed["type"],
            "variablesReference": changed["reference"],
        }))
    }

    fn control(&self, command: &str) -> Result<Value, String> {
        debug(self.client()?, &json!({ "command": command }))?;

        Ok(if command == "continue" {
            json!({ "allThreadsContinued": true })
        } else {
            json!({})
        })
    }

    fn disconnect(&mut self) -> Result<Value, String> {
        self.running.store(false, Ordering::Relaxed);

        if let Some(client) = &self.client {
            debug(client, &json!({ "command": "detach" }))?;
        }

        self.device = None;

        Ok(json!({}))
    }

    fn handle(&mut self, request: &Value) -> Option<Result<Value, String>> {
        let arguments = &request["arguments"];

        Some(match request["command"].as_str().unwrap_or_default() {
            "initialize" => Ok(json!({
                "supportsConfigurationDoneRequest": true,
                "supportsEvaluateForHovers": true,
                "supportsConditionalBreakpoints": true,
                "supportsHitConditionalBreakpoints": true,
                "supportsLogPoints": true,
                "supportsSetVariable": true,
                "supportsExceptionInfoRequest": true,
                "exceptionBreakpointFilters": exception_filters(),
            })),
            "launch" => self.start(arguments, true),
            "attach" => self.start(arguments, false),
            "setBreakpoints" => self.breakpoints(arguments),
            "configurationDone" => Ok(json!({})),
            "setExceptionBreakpoints" => self.exceptions(arguments),
            "exceptionInfo" => self.exception_info(),
            "setVariable" => self.set_variable(arguments),
            "threads" => Ok(json!({ "threads": [{ "id": THREAD, "name": "plugins" }] })),
            "stackTrace" => self.stack(),
            "scopes" => self.scopes(arguments),
            "variables" => self.variables(arguments),
            "evaluate" => self.evaluate(arguments),
            command @ ("continue" | "next" | "stepIn" | "stepOut" | "pause") => {
                self.control(command)
            }
            "disconnect" | "terminate" => self.disconnect(),
            other => Err(format!("astral does not support {other}")),
        })
    }
}

pub fn run() -> Result<(), String> {
    let output = Output {
        sequence: Arc::new(AtomicI64::new(1)),
        stream: Arc::new(Mutex::new(std::io::stdout())),
    };

    let mut session = Session {
        output: output.clone(),
        plugin: None,
        client: None,
        device: None,
        running: Arc::new(AtomicBool::new(true)),
    };

    let mut input = BufReader::new(std::io::stdin());

    while let Some(request) = read_message(&mut input) {
        let command = request["command"].as_str().unwrap_or_default().to_owned();

        let Some(result) = session.handle(&request) else {
            continue;
        };

        let started = result.is_ok() && (command == "launch" || command == "attach");
        output.respond(&request, result);

        if started {
            output.event("initialized", &json!({}));
        }

        if command == "disconnect" || command == "terminate" {
            break;
        }
    }

    Ok(())
}

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::dev::{Dev, DevClient};
use crate::signing;

const THREAD: i64 = 1;
const STATE_EVERY: Duration = Duration::from_millis(150);
const LOGS_EVERY: Duration = Duration::from_secs(1);
const LENGTH_HEADER: &str = "content-length:";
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

pub fn read_message(input: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix(LENGTH_HEADER) {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

pub fn frame(message: &Value) -> Vec<u8> {
    let body = message.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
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

fn watch_state(client: &DevClient, output: &Output, running: &AtomicBool) {
    let mut seen: Option<u64> = None;
    while running.load(Ordering::Relaxed) {
        if let Ok(state) = debug(client, &json!({ "command": "state" })) {
            let pause = state["pause"]
                .as_u64()
                .filter(|_| state["paused"] == json!(true));
            match (seen, pause) {
                (_, Some(number)) if seen != Some(number) => output.event(
                    "stopped",
                    &json!({ "reason": state["reason"], "threadId": THREAD, "allThreadsStopped": true }),
                ),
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
        let lines: Vec<i64> = arguments["breakpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|breakpoint| breakpoint["line"].as_i64())
            .collect();
        let chunk = self.plugin()?.chunk_for(Path::new(path));
        let verified = match &chunk {
            Some(chunk) => {
                debug(
                    self.client()?,
                    &json!({ "command": "breakpoints", "chunk": chunk, "lines": lines }),
                )?;
                true
            }
            None => false,
        };
        let breakpoints: Vec<Value> = lines
            .iter()
            .map(|line| json!({ "verified": verified, "line": line }))
            .collect();
        Ok(json!({ "breakpoints": breakpoints }))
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
            })),
            "launch" => self.start(arguments, true),
            "attach" => self.start(arguments, false),
            "setBreakpoints" => self.breakpoints(arguments),
            "configurationDone" | "setExceptionBreakpoints" => Ok(json!({})),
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

use std::io::ErrorKind;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use astral_phone::web_answers::{self, WebReply};
use astral_phone::{ANDROID_CAPTURE, SCREENS, Setup, Simulator};
use serde_json::{Map, Value, json};

use crate::dev::studio_port;
use crate::dev_bridge::{self, Request};
use crate::flags::Flags;
use crate::{files, plugin_traces, repo, studio, studio_hand};

const IDLE: Duration = Duration::from_millis(4);
const BOOT_LIMIT: Duration = Duration::from_secs(60);
const BOOT_POLL: Duration = Duration::from_millis(50);
const CAPTURES: &str = "apps/web/screens";
const DEVELOPER_MODE: &str = "[astral]\ndeveloper-mode = true\n";
const OK: &str = "200 OK";
const HAND: &str = "/studio/hand/";
const ATTACHED: &str = "attached";

pub fn now_ms() -> f64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

pub(crate) fn copy_plugin(folder: &Path, state: &Path) -> Result<(), String> {
    let name = folder
        .file_name()
        .ok_or_else(|| format!("{} is not a plugin folder", folder.display()))?;
    let into = state.join("plugins").join(name);
    let mut failure = None;

    files::walk(folder, &|_| false, &mut |file| {
        let Ok(relative) = file.strip_prefix(folder) else {
            return;
        };

        let copy = into.join(relative);
        let copied = copy
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::copy(file, &copy).map(|_| ()));

        if let Err(error) = copied {
            failure = Some(format!("Failed to copy {}: {error}", file.display()));
        }
    });

    failure.map_or(Ok(()), Err)
}

#[derive(Clone, Default)]
pub struct Look {
    pub scene: String,
    pub android: bool,
    pub theme: String,
    pub language: String,
    /// Changes every text of Discord's own, as a phone in another language would.
    pub reworded: bool,
    /// When the phone starts, or now. Phones that are compared start together, since made-up IDs hold the time.
    pub started_ms: Option<f64>,
}

impl Look {
    fn arguments(&self) -> Vec<&str> {
        let platform = if self.android { "android" } else { "ios" };
        let mut arguments = vec!["--scene", &self.scene, "--platform", platform];

        if !self.theme.is_empty() {
            arguments.extend(["--theme", &self.theme]);
        }

        arguments
    }

    fn device(&self) -> Value {
        let mut device = json!({ "android": self.android });

        if !self.theme.is_empty() {
            device["theme"] = json!(self.theme);
            device["appearance"] = json!(if self.theme == "light" {
                "light"
            } else {
                "dark"
            });
        }

        if !self.language.is_empty() {
            device["locale"] = json!(self.language);
        }

        device
    }
}

pub fn start_phone(state: &Path, look: &Look, plugins: &[String]) -> Result<Simulator, String> {
    std::fs::create_dir_all(state)
        .and_then(|()| std::fs::write(state.join("settings.toml"), DEVELOPER_MODE))
        .map_err(|error| format!("{}: {error}", state.display()))?;

    for folder in plugins {
        copy_plugin(Path::new(folder), state)?;
    }

    let setup: Setup = serde_json::from_value(json!({
        "root": state.to_string_lossy(),
        "version": repo::version(),
        "now_ms": look.started_ms.unwrap_or_else(now_ms),
        "scene": (!look.scene.is_empty()).then_some(&look.scene),
        "device": look.device(),
    }))
    .map_err(|error| error.to_string())?;
    astral_core::lua::host::activity::record(true);
    let mut simulator = Simulator::start(setup, |_| Value::Null)?;

    if look.reworded {
        simulator.reword(plugin_traces::reworded);
    }

    let mut captures: Vec<&str> = SCREENS
        .iter()
        .map(|screen| screen.capture)
        .chain([ANDROID_CAPTURE])
        .collect();
    captures.sort_unstable();
    captures.dedup();

    for name in captures {
        let file = repo::path(&[CAPTURES, &format!("{name}.bin")]);
        let bytes = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        simulator.add_screen(name, &bytes)?;
    }

    simulator.boot();
    simulator.tick(look.started_ms.unwrap_or_else(now_ms));

    Ok(simulator)
}

fn query_of(path: &str) -> (&str, Map<String, Value>) {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let pairs = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_owned(), json!(value)))
        .collect();

    (route, pairs)
}

fn answer(simulator: &mut Simulator, request: &Request) -> (String, Value) {
    let (route, query) = query_of(&request.path);
    let body = String::from_utf8_lossy(&request.body);
    let number = |name: &str| query.get(name)?.as_str()?.parse().ok();

    let outcome = match (request.method.as_str(), route) {
        ("POST", _) if route.starts_with(HAND) => {
            studio_hand::answer(simulator, &route[HAND.len()..], &body)
        }
        ("GET", "/studio/history") => studio_hand::recall(
            simulator,
            number("moment"),
            number("after").unwrap_or_default(),
        ),
        ("POST", "/studio/open") => simulator.go_to(&body).map(|()| simulator.facts()),
        ("POST", "/studio/act") => serde_json::from_str(&body)
            .map_err(|error| error.to_string())
            .and_then(|command| simulator.act_as(&command)),
        ("POST", "/studio/receive") => serde_json::from_str(&body)
            .map_err(|error| error.to_string())
            .map(|event| {
                simulator.gateway(event);
                simulator.facts()
            }),
        ("POST", "/studio/answers") => serde_json::from_str::<Vec<WebReply>>(&body)
            .map_err(|error| error.to_string())
            .map(|replies| {
                web_answers::plan(replies);
                simulator.facts()
            }),
        ("POST", "/studio/answer") => serde_json::from_str::<String>(&body)
            .map_err(|error| error.to_string())
            .and_then(|url| {
                web_answers::arrive(&url)
                    .then(|| simulator.facts())
                    .ok_or_else(|| format!("no answer is planned for {url}"))
            }),
        ("GET", "/studio/facts") => Ok(simulator.facts()),
        _ => {
            let reply = simulator.dev(&json!({
                "method": request.method, "route": route, "query": query, "body": body,
            }));
            return (
                format!("{} Answered", reply["status"]),
                reply["body"].clone(),
            );
        }
    };

    match outcome {
        Ok(body) => (OK.to_owned(), body),
        Err(error) => ("400 Bad Request".to_owned(), json!({ "error": error })),
    }
}

fn serve_one(simulator: &mut Simulator, stream: &TcpStream) -> Result<(), String> {
    stream
        .set_nonblocking(false)
        .map_err(|error| error.to_string())?;
    let request = dev_bridge::read_request(stream)?;
    let (status, body) = answer(simulator, &request);
    simulator.tick(now_ms());
    dev_bridge::respond(stream, &status, &request.origin, &body.to_string());

    Ok(())
}

fn serve(simulator: &mut Simulator, port: u16) -> Result<(), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| format!("port {port}: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    println!("a simulated phone is running; reach it with DEVICE=studio astral dev <command>");

    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Err(error) = serve_one(simulator, &stream) {
                    eprintln!("Failed to answer a request: {error}");
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(IDLE),
            Err(error) => return Err(error.to_string()),
        }

        for effect in simulator.tick(now_ms()).effects {
            if matches!(effect["kind"].as_str(), Some("unsimulated" | "unsupported")) {
                eprintln!(
                    "not simulated: {}",
                    effect["name"].as_str().unwrap_or_default()
                );
            }

            if effect["kind"] == "unusedPermissions" {
                report_unused_permissions(&effect["plugins"]);
            }
        }
    }
}

fn report_unused_permissions(plugins: &serde_json::Value) {
    for plugin in plugins.as_array().into_iter().flatten() {
        let unused: Vec<&str> = plugin["unused"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .collect();

        eprintln!(
            "{} has not used: {}",
            plugin["name"].as_str().unwrap_or_default(),
            unused.join(", ")
        );
    }
}

fn stop_with_parent() {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        std::process::exit(0);
    });
}

fn phone(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("studio phone")
        .string("port", &studio_port())
        .string("scene", "")
        .string("state", "")
        .string("platform", "ios")
        .string("theme", "")
        .boolean(ATTACHED)
        .parse(arguments)?;
    let port = flags
        .get("port")
        .parse()
        .map_err(|_| "--port is a port number")?;

    let look = Look {
        scene: flags.get("scene"),
        android: flags.get("platform") == "android",
        theme: flags.get("theme"),
        ..Look::default()
    };

    if flags.flag(ATTACHED) {
        stop_with_parent();
    }

    let scratch = repo::scratch()?;
    let state = Some(flags.get("state"))
        .filter(|state| !state.is_empty())
        .map_or_else(|| scratch.0.clone(), PathBuf::from);
    let mut simulator = start_phone(&state, &look, &flags.rest)?;
    simulator.keep_journal(true);

    serve(&mut simulator, port)
}

fn request(path: &str, body: &str) -> Result<String, String> {
    let reply =
        crate::dev::Dev::studio()
            .client()
            .request("POST", path, Some(body.as_bytes().to_vec()))?;
    let failure = serde_json::from_str::<Value>(&reply)
        .ok()
        .and_then(|reply| reply["error"].as_str().map(str::to_owned));

    failure.map_or(Ok(reply), Err)
}

pub struct RunningPhone {
    child: Child,
    _state: repo::Scratch,
}

impl Drop for RunningPhone {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl RunningPhone {
    pub fn start(look: &Look, plugins: &[String]) -> Result<RunningPhone, String> {
        if crate::dev::Dev::studio().reachable() {
            return Err("another simulated phone is already running; stop it first".into());
        }

        let binary = std::env::current_exe()
            .map_err(|error| format!("Failed to find the astral binary: {error}"))?;
        let state = repo::scratch()?;
        let child = Command::new(binary)
            .args(["studio", "phone"])
            .args(look.arguments())
            .arg(format!("--{ATTACHED}"))
            .arg("--state")
            .arg(&state.0)
            .args(plugins)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|error| format!("Failed to start the simulated phone: {error}"))?;

        let mut running = RunningPhone {
            child,
            _state: state,
        };

        let deadline = Instant::now() + BOOT_LIMIT;

        while !crate::dev::Dev::studio().reachable() {
            if let Ok(Some(status)) = running.child.try_wait() {
                return Err(format!("the simulated phone stopped with {status}"));
            }

            if Instant::now() >= deadline {
                return Err("the simulated phone did not start".into());
            }

            std::thread::sleep(BOOT_POLL);
        }

        Ok(running)
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("phone") => phone(&arguments[1..]),
        Some("open") if arguments.len() > 1 => {
            request("/studio/open", &arguments[1..].join(" ")).map(|_| ())
        }
        Some("act") if arguments.len() == 2 => {
            println!("{}", request("/studio/act", &arguments[1])?);
            Ok(())
        }
        Some("serve") => crate::pretend_discord::run(&arguments[1..]),
        Some("frames") => crate::studio_frames::run(&arguments[1..]),
        Some("screenshot") => crate::studio_screenshot::run(&arguments[1..]),
        Some("lessons") => crate::studio_lessons::run(&arguments[1..]),
        Some("refresh") => crate::studio_refresh::run(&arguments[1..]),
        _ => studio::run(arguments),
    }
}

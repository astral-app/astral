//! Discord as the studio pretends it, over real HTTP and WebSocket, for a real Discord app that was told to talk to it.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_world::{Scene, World};
use serde_json::{Map, Value, json};
use tungstenite::{Message, WebSocket};

use crate::flags::Flags;
use crate::studio_phone::now_ms;

const PORT: &str = "9327";
const LARGEST_BODY: usize = 8 * 1024 * 1024;
const LARGEST_HEAD: usize = 16 * 1024;
const TURN: Duration = Duration::from_millis(25);
const HEARTBEAT_MS: u64 = 41_250;
const LEVEL: i32 = 3;
const API: &str = "/api/";
const GATEWAY: &str = "/gateway";
const ACT: &str = "/pretend/act";
const EVENT: &str = "/pretend/event";
const MISSING: &str = "/pretend/missing";
/// Where the app says which of Discord's hosts it meant.
const HOST: &str = "x-pretend-host";
const API_HOST: &str = "discord.com";
const ME: &str = "80351110224678912";

const OK: u16 = 200;
const NO_CONTENT: u16 = 204;
const BAD_REQUEST: u16 = 400;
const NOT_FOUND: u16 = 404;

const DISPATCH: u64 = 0;
const HEARTBEAT: u64 = 1;
const IDENTIFY: u64 = 2;
const PRESENCE_UPDATE: u64 = 3;
const VOICE_STATE: u64 = 4;
const RESUME: u64 = 6;
const REQUEST_MEMBERS: u64 = 8;
const INVALID_SESSION: u64 = 9;
const HELLO: u64 = 10;
const HEARTBEAT_ACK: u64 = 11;
const CALL_CONNECT: u64 = 13;

pub struct Pretend {
    world: Mutex<World>,
    missing: Mutex<BTreeSet<String>>,
    /// Live events somebody wrote by hand.
    written: Mutex<Vec<Value>>,
    connections: AtomicU64,
    /// Whether an app got a start event, so it may pick up where it was.
    began: AtomicBool,
}

pub struct Answer {
    pub status: u16,
    pub headers: Map<String, Value>,
    pub body: Value,
}

struct Asked {
    method: String,
    path: String,
    host: String,
    body: Vec<u8>,
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn json_answer(status: u16, body: Value) -> Answer {
    Answer {
        status,
        headers: Map::new(),
        body,
    }
}

impl Pretend {
    pub fn new(scene: &str) -> Result<Pretend, String> {
        let mut world = World::lounge(ME, None, now_ms() as i64);
        world.unhurried = true;

        if !scene.is_empty() {
            Scene::parse(scene)
                .ok_or_else(|| format!("{scene} is not a scene"))?
                .set(&mut world);
        }

        if let Some(me) = world.users.get_mut(ME) {
            me["email"] = json!("nova@example.com");
            me["verified"] = json!(true);
        }

        Ok(Pretend {
            world: Mutex::new(world),
            missing: Mutex::default(),
            written: Mutex::default(),
            connections: AtomicU64::new(0),
            began: AtomicBool::new(false),
        })
    }

    fn world(&self) -> MutexGuard<'_, World> {
        let mut world = locked(&self.world);
        world.now_ms = now_ms() as i64;
        world
    }

    fn miss(&self, what: &str) {
        if locked(&self.missing).insert(what.to_owned()) {
            println!("not pretended: {what}");
        }
    }

    pub fn missing(&self) -> Vec<String> {
        locked(&self.missing).iter().cloned().collect()
    }

    /// Lets someone on the pretend Discord do something, as the studio's own controls do.
    fn act(&self, body: &Value) -> Result<Value, String> {
        let text = |name: &str| body[name].as_str().unwrap_or_default();
        let act = serde_json::from_value(body["act"].clone()).map_err(|error| error.to_string())?;

        self.world()
            .act(text("user"), text("guild"), text("channel"), act)
    }

    pub fn answer(&self, host: &str, method: &str, path: &str, body: &Value) -> Answer {
        let route = path.split('?').next().unwrap_or(path);

        match (method, route) {
            ("POST", ACT) => {
                return match self.act(body) {
                    Ok(done) => json_answer(OK, done),
                    Err(error) => json_answer(BAD_REQUEST, json!({ "error": error })),
                };
            }
            ("POST", EVENT) => {
                locked(&self.written)
                    .push(json!({ "op": DISPATCH, "t": body["t"], "d": body["d"], "s": null }));
                return json_answer(OK, Value::Null);
            }
            ("GET", MISSING) => return json_answer(OK, json!(self.missing())),
            _ => {}
        }

        if host != API_HOST || !path.starts_with(API) {
            self.miss(&format!("{method} {host}{route}"));
            return json_answer(NOT_FOUND, json!({}));
        }

        if let Some(answer) = sign_in(method, route) {
            return json_answer(OK, answer);
        }

        let mut world = self.world();
        let response = world.request(method, path, body);
        let missing = std::mem::take(&mut world.unsimulated);
        drop(world);
        missing.iter().for_each(|what| self.miss(what));

        Answer {
            status: response.status,
            headers: response.headers,
            body: response.body,
        }
    }

    /// What Discord says to a live frame. `None` closes nothing and says nothing.
    fn hear(&self, frame: &Value) -> Vec<Value> {
        let data = &frame["d"];
        let mut world = self.world();

        match frame["op"].as_u64() {
            Some(HEARTBEAT) => return vec![json!({ "op": HEARTBEAT_ACK })],
            Some(IDENTIFY) => {
                self.began.store(true, Ordering::Relaxed);
                world.take_events();
                world.restart();
            }
            Some(RESUME) if self.began.load(Ordering::Relaxed) => world.resume(),
            Some(RESUME) => return vec![json!({ "op": INVALID_SESSION, "d": false })],
            Some(PRESENCE_UPDATE) => {
                let me = world.me.clone();
                let status = data["status"].as_str().unwrap_or("online").to_owned();
                world.set_presence(&me, &status, &data["activities"]);
            }
            Some(VOICE_STATE) => {
                world.ask_voice(data);
            }
            Some(REQUEST_MEMBERS) => world.ask_members(data),
            Some(CALL_CONNECT) => {
                world.ask_call(data["channel_id"].as_str().unwrap_or_default());
            }
            other => {
                drop(world);
                self.miss(&format!("live frame {}", other.unwrap_or(DISPATCH)));
            }
        }

        Vec::new()
    }
}

/// Any name and password signs in, since there is nothing behind them.
fn sign_in(method: &str, route: &str) -> Option<Value> {
    let route = route.trim_start_matches(API);
    let route = route.split_once('/').map_or(route, |(_, rest)| rest);

    Some(match (method, route) {
        ("POST", "auth/login") => json!({
            "user_id": ME,
            "token": "pretend.pretend.pretend",
            "user_settings": { "locale": "en-US", "theme": "dark" },
        }),
        ("GET", "experiments") => json!({
            "fingerprint": format!("{ME}.pretend"), "assignments": [], "guild_experiments": [],
        }),
        ("POST", "auth/fingerprint") => json!({ "fingerprint": format!("{ME}.pretend") }),
        ("GET", "auth/location-metadata") => json!({
            "consent_required": false, "country_code": "US", "promotional_email_opt_in": { "required": false, "pre_checked": false },
        }),
        ("POST", "science" | "metrics" | "auth/logout" | "users/@me/devices") => Value::Null,
        _ => return None,
    })
}

fn read_asked(stream: &TcpStream) -> Result<Asked, String> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    let mut words = line.split_whitespace();
    let mut asked = Asked {
        method: words.next().unwrap_or_default().to_owned(),
        path: words.next().unwrap_or_default().to_owned(),
        host: API_HOST.to_owned(),
        body: Vec::new(),
    };
    let mut length = 0;

    loop {
        let mut header = String::new();
        reader
            .read_line(&mut header)
            .map_err(|error| error.to_string())?;

        let Some((name, value)) = header.trim_end().split_once(':') else {
            break;
        };

        match name.to_ascii_lowercase().as_str() {
            HOST => value.trim().clone_into(&mut asked.host),
            "content-length" => length = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }

    if length > LARGEST_BODY {
        return Err(format!("a request is at most {LARGEST_BODY} bytes"));
    }

    asked.body.resize(length, 0);
    reader
        .read_exact(&mut asked.body)
        .map_err(|error| error.to_string())?;
    Ok(asked)
}

fn write_answer(mut stream: &TcpStream, answer: &Answer) -> std::io::Result<()> {
    let body = if answer.body.is_null() {
        String::new()
    } else {
        answer.body.to_string()
    };
    let status = if body.is_empty() && answer.status == OK {
        NO_CONTENT
    } else {
        answer.status
    };
    let headers: String = answer
        .headers
        .iter()
        .map(|(name, value)| match value.as_str() {
            Some(value) => format!("{name}: {value}\r\n"),
            None => format!("{name}: {value}\r\n"),
        })
        .collect();

    write!(
        stream,
        "HTTP/1.1 {status} Pretended\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Writes live frames as one zstd stream, or as text for a client that asked for none.
struct Frames {
    stream: Option<zstd::stream::write::Encoder<'static, Vec<u8>>>,
}

impl Frames {
    fn new(compressed: bool) -> std::io::Result<Frames> {
        let stream = compressed
            .then(|| zstd::stream::write::Encoder::new(Vec::new(), LEVEL))
            .transpose()?;
        Ok(Frames { stream })
    }

    fn message(&mut self, frame: &Value) -> std::io::Result<Message> {
        let text = frame.to_string();

        let Some(stream) = &mut self.stream else {
            return Ok(Message::text(text));
        };

        stream.write_all(text.as_bytes())?;
        stream.flush()?;
        Ok(Message::binary(std::mem::take(stream.get_mut())))
    }
}

fn is_quiet(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

fn converse(
    pretend: &Pretend,
    socket: &mut WebSocket<TcpStream>,
    compressed: bool,
) -> Result<(), String> {
    let mine = pretend.connections.fetch_add(1, Ordering::Relaxed) + 1;
    let mut frames = Frames::new(compressed).map_err(|error| error.to_string())?;
    let mut signed_in = false;
    let mut waiting = vec![
        json!({ "op": HELLO, "d": { "heartbeat_interval": HEARTBEAT_MS, "_trace": [] }, "s": null, "t": null }),
    ];

    while pretend.connections.load(Ordering::Relaxed) == mine {
        for frame in waiting.drain(..) {
            let message = frames.message(&frame).map_err(|error| error.to_string())?;
            socket.send(message).map_err(|error| error.to_string())?;
        }

        match socket.read() {
            Ok(Message::Text(text)) => {
                let frame: Value =
                    serde_json::from_str(&text).map_err(|error| error.to_string())?;
                signed_in |= matches!(frame["op"].as_u64(), Some(IDENTIFY | RESUME));
                waiting = pretend.hear(&frame);
            }
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => {}
            Err(error) if is_quiet(&error) => {}
            Err(error) => return Err(error.to_string()),
        }

        if signed_in {
            waiting.extend(pretend.world().take_events());
            waiting.append(&mut locked(&pretend.written));
        }
    }

    Ok(())
}

fn head_of(stream: &TcpStream) -> String {
    let mut head = vec![0; LARGEST_HEAD];
    let read = stream.peek(&mut head).unwrap_or(0);
    String::from_utf8_lossy(&head[..read]).into_owned()
}

fn handle(pretend: &Pretend, stream: TcpStream) -> Result<(), String> {
    let head = head_of(&stream);
    let address = head.split_whitespace().nth(1).unwrap_or_default();

    if address.starts_with(GATEWAY) {
        if address.contains("encoding=etf") {
            pretend.miss("live events in Erlang's format");
        }

        let compressed = address.contains("compress=zstd-stream");
        let mut socket = tungstenite::accept(stream).map_err(|error| error.to_string())?;
        socket
            .get_ref()
            .set_read_timeout(Some(TURN))
            .map_err(|error| error.to_string())?;
        println!("a Discord app connected");
        return converse(pretend, &mut socket, compressed);
    }

    let asked = read_asked(&stream)?;
    let body = serde_json::from_slice(&asked.body).unwrap_or_default();
    let answer = pretend.answer(&asked.host, &asked.method, &asked.path, &body);

    write_answer(&stream, &answer).map_err(|error| error.to_string())
}

/// Listens on this computer only and answers until the program ends.
pub fn listen(pretend: &Arc<Pretend>, listener: &TcpListener) {
    for stream in listener.incoming().flatten() {
        let pretend = Arc::clone(pretend);

        std::thread::spawn(move || {
            if let Err(error) = handle(&pretend, stream) {
                eprintln!("a connection ended: {error}");
            }
        });
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("studio serve")
        .string("port", PORT)
        .string("scene", "")
        .parse(arguments)?;
    let port: u16 = flags
        .get("port")
        .parse()
        .map_err(|_| "--port is a port number")?;
    let pretend = Arc::new(Pretend::new(&flags.get("scene"))?);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| format!("port {port}: {error}"))?;
    println!("a pretend Discord answers on 127.0.0.1:{port}; stop with Ctrl-C");
    listen(&pretend, &listener);

    Ok(())
}

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use qrcode::{Color, QrCode};
use serde_json::{Value, json};

use crate::dev::DevClient;

pub const BRIDGE_PORT: &str = "9325";
const MAXIMUM_BODY: usize = 8 * 1024 * 1024;
const STUDIO_ORIGIN: &str = "https://astral.llc";
const POLL_WAIT: Duration = Duration::from_secs(25);
const REPLY_WAIT: Duration = Duration::from_secs(30);
const CONNECTED_WITHIN: Duration = Duration::from_secs(60);
const ROUTE_PROBE: &str = "192.0.2.1:80";
const TOKEN_LENGTH: usize = 16;
const TOKEN_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_GROUP: usize = 4;

pub struct Request {
    pub method: String,
    pub path: String,
    pub origin: String,
    pub body: Vec<u8>,
}

pub fn allowed_origin(origin: &str) -> bool {
    origin == STUDIO_ORIGIN
        || ["http://localhost:", "http://127.0.0.1:"]
            .iter()
            .any(|prefix| {
                origin.strip_prefix(prefix).is_some_and(|port| {
                    !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
                })
            })
}

pub fn read_request(stream: &TcpStream) -> Result<Request, String> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let mut origin = String::new();
    let mut length = 0;

    loop {
        let mut header = String::new();
        reader
            .read_line(&mut header)
            .map_err(|error| error.to_string())?;
        let header = header.trim_end();

        if header.is_empty() {
            break;
        }

        let Some((name, value)) = header.split_once(':') else {
            continue;
        };

        match name.trim().to_ascii_lowercase().as_str() {
            "origin" => origin = value.trim().to_owned(),
            "content-length" => length = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }

    if length > MAXIMUM_BODY {
        return Err(format!("a push is at most {MAXIMUM_BODY} bytes"));
    }

    let mut body = vec![0; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(Request {
        method,
        path,
        origin,
        body,
    })
}

pub fn respond(mut stream: &TcpStream, status: &str, origin: &str, body: &str) {
    let cors = if allowed_origin(origin) {
        format!(
            "Access-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Methods: GET, POST\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Private-Network: true\r\nVary: Origin\r\n"
        )
    } else {
        String::new()
    };

    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{cors}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

#[derive(Default)]
struct RelayState {
    next_id: u64,
    queue: VecDeque<Value>,
    replies: HashMap<u64, Value>,
    last_poll: Option<Instant>,
}

pub struct Relay {
    pub token: String,
    pub link: String,
    state: Mutex<RelayState>,
    changed: Condvar,
}

impl Relay {
    pub fn new(address: &str, fallback: &str, token: &str) -> Relay {
        Relay {
            token: token.to_owned(),
            link: pairing_link(address, fallback, token),
            state: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RelayState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn connected(&self) -> bool {
        self.lock()
            .last_poll
            .is_some_and(|seen| seen.elapsed() < CONNECTED_WITHIN)
    }

    pub fn next(&self, wait: Duration) -> Option<Value> {
        let deadline = Instant::now() + wait;
        let mut state = self.lock();
        state.last_poll = Some(Instant::now());

        loop {
            if let Some(job) = state.queue.pop_front() {
                return Some(job);
            }

            let left = deadline.saturating_duration_since(Instant::now());

            if left.is_zero() {
                state.last_poll = Some(Instant::now());
                return None;
            }

            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }

    pub fn reply(&self, id: u64, reply: Value) {
        self.lock().replies.insert(id, reply);
        self.changed.notify_all();
    }

    pub fn call(
        &self,
        method: &str,
        route: &str,
        body: &str,
        wait: Duration,
    ) -> Result<String, String> {
        let id = {
            let mut state = self.lock();
            state.next_id += 1;
            let id = state.next_id;
            state
                .queue
                .push_back(json!({"id": id, "method": method, "route": route, "body": body}));
            id
        };

        self.changed.notify_all();
        let deadline = Instant::now() + wait;
        let mut state = self.lock();

        loop {
            if let Some(reply) = state.replies.remove(&id) {
                let body = reply.get("body").cloned().unwrap_or(Value::Null);

                return if reply.get("status").and_then(Value::as_u64) == Some(200) {
                    Ok(body.to_string())
                } else {
                    Err(body
                        .get("error")
                        .and_then(Value::as_str)
                        .map_or_else(|| body.to_string(), str::to_owned))
                };
            }

            let left = deadline.saturating_duration_since(Instant::now());

            if left.is_zero() {
                state
                    .queue
                    .retain(|job| job.get("id").and_then(Value::as_u64) != Some(id));
                return Err("the paired phone did not answer; is Discord open?".into());
            }

            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }
}

pub enum Target {
    Device(DevClient),
    Phone(Arc<Relay>),
}

impl Target {
    fn call(&self, method: &str, route: &str, body: &Value) -> Result<String, String> {
        match self {
            Target::Device(client) if body.is_null() => client.request(method, route, None),
            Target::Device(client) => client.json(method, route, body),
            Target::Phone(relay) => {
                let text = if body.is_null() {
                    String::new()
                } else {
                    body.to_string()
                };

                relay.call(method, route, &text, REPLY_WAIT)
            }
        }
    }
}

pub fn pairing_link(address: &str, fallback: &str, token: &str) -> String {
    if fallback.is_empty() || fallback == address {
        return format!("astral://dev/pair?bridge=http://{address}&token={token}");
    }

    format!("astral://dev/pair?bridge=http://{address}&fallback=http://{fallback}&token={token}")
}

pub fn local_host_name(name: &str) -> Option<String> {
    let name = name.trim().trim_end_matches('.');
    let name = name.strip_suffix(".local").unwrap_or(name);
    let valid = !name.is_empty()
        && name.len() <= 63
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');

    valid.then(|| format!("{}.local", name.to_ascii_lowercase()))
}

fn this_host_name() -> Option<String> {
    local_host_name(&crate::host_name::local_host_name()?)
}

pub fn query_value(path: &str, name: &str) -> Option<String> {
    path.split_once('?')?
        .1
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

pub fn log_route(path: &str) -> String {
    let since: u64 = query_value(path, "since")
        .and_then(|since| since.parse().ok())
        .unwrap_or(0);

    format!("/logs?since={since}")
}

pub fn presses_body(path: &str) -> Value {
    let after: u64 = query_value(path, "after")
        .and_then(|after| after.parse().ok())
        .unwrap_or(0);

    serde_json::json!({ "after": after })
}

fn route_of(path: &str) -> &str {
    path.split('?').next().unwrap_or_default()
}

fn push_body(body: &[u8]) -> Result<Value, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;

    let text = |key: &str| {
        parsed
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("the push has no {key}"))
    };

    let files = |key: &str| {
        parsed
            .get(key)
            .filter(|files| files.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}))
    };

    Ok(json!({
        "manifest": text("manifest")?,
        "main": text("main")?,
        "modules": files("modules"),
        "assets": files("assets"),
    }))
}

fn eval_body(body: &[u8]) -> Result<Value, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;

    let text = |key: &str| {
        parsed
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("the eval has no {key}"))
    };

    Ok(json!({"plugin": text("plugin")?, "code": text("code")?, "shapes": true}))
}

fn recording_body(body: &[u8]) -> Result<Value, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;
    let on = parsed
        .get("on")
        .and_then(Value::as_bool)
        .ok_or_else(|| "a recording body needs on: true or false".to_owned())?;

    Ok(json!({ "on": on }))
}

fn point_body(body: &[u8]) -> Result<Value, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;

    let fraction = |key: &str| {
        parsed
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| (0.0..=1.0).contains(value))
            .ok_or_else(|| format!("the point needs {key} as a fraction from 0 to 1"))
    };

    Ok(json!({"x": fraction("x")?, "y": fraction("y")?}))
}

fn typed_body(body: &[u8]) -> Result<Value, String> {
    let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;

    parsed
        .get("text")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(|text| json!({"text": text}))
        .ok_or_else(|| "the typing has no text".to_owned())
}

fn draft_body(body: &[u8]) -> Result<Value, String> {
    let mut parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;
    let sent = parsed
        .as_object_mut()
        .ok_or_else(|| "the draft is not an object".to_owned())?;
    sent.retain(|key, _| ["files", "wear", "stop"].contains(&key.as_str()));

    Ok(parsed)
}

fn relayed(relay: &Relay, request: &Request) -> (&'static str, String) {
    if query_value(&request.path, "token").as_deref() != Some(relay.token.as_str()) {
        return (
            "401 Unauthorized",
            json!({"error": "wrong pairing token"}).to_string(),
        );
    }

    match route_of(&request.path) {
        "/relay/next" => match relay.next(POLL_WAIT) {
            Some(job) => ("200 OK", job.to_string()),
            None => ("204 No Content", String::new()),
        },
        "/relay/reply" => {
            let id = query_value(&request.path, "id")
                .and_then(|id| id.parse().ok())
                .unwrap_or_default();
            let reply = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
            relay.reply(id, reply);
            ("200 OK", "{}".into())
        }
        _ => (
            "404 Not Found",
            json!({"error": "unknown route"}).to_string(),
        ),
    }
}

pub fn handle(target: &Target, request: &Request) -> (&'static str, String) {
    if let Target::Phone(relay) = target
        && route_of(&request.path).starts_with("/relay/")
    {
        return relayed(relay, request);
    }

    if !allowed_origin(&request.origin) {
        return (
            "403 Forbidden",
            json!({"error": "only the astral addon studio may use this bridge"}).to_string(),
        );
    }

    let outcome = match (request.method.as_str(), route_of(&request.path)) {
        ("OPTIONS", _) => return ("204 No Content", String::new()),
        ("GET", "/pairing") => match target {
            Target::Phone(relay) => Ok(json!({"link": relay.link, "connected": relay.connected()}).to_string()),
            Target::Device(_) => Err("this bridge forwards to a device over USB or SSH; start it with --wireless to pair by QR".into()),
        },
        ("GET", "/status") => target.call("GET", "/status", &Value::Null),
        ("GET", "/screenshot") => target.call("GET", "/screenshot", &Value::Null),
        ("GET", "/webtransport") => crate::bridge_stream::info()
            .map(|stream| json!({"url": stream.url, "certificate_hash": stream.certificate_hash}).to_string())
            .ok_or_else(|| "this bridge has no WebTransport endpoint".to_owned()),
        ("GET", "/logs") => target.call("GET", &log_route(&request.path), &Value::Null),
        ("GET", "/presses") => target.call("POST", "/presses", &presses_body(&request.path)),
        ("POST", "/push") => push_body(&request.body).and_then(|body| target.call("PUT", "/plugin", &body)),
        ("POST", "/eval") => eval_body(&request.body).and_then(|body| target.call("POST", "/eval", &body)),
        ("POST", "/at") => point_body(&request.body).and_then(|body| target.call("POST", "/at", &body)),
        ("POST", "/tap") => point_body(&request.body).and_then(|body| target.call("POST", "/tap", &body)),
        ("POST", "/type") => typed_body(&request.body).and_then(|body| target.call("POST", "/type", &body)),
        ("POST", "/draft") => draft_body(&request.body).and_then(|body| target.call("POST", "/draft", &body)),
        ("POST", "/tree") => target.call("POST", "/tree", &json!({})),
        ("POST", "/gateway/record") => recording_body(&request.body)
            .and_then(|body| target.call("POST", "/gateway/record", &body)),
        _ => {
            return (
                "404 Not Found",
                json!({"error": "unknown route"}).to_string(),
            );
        }
    };

    match outcome {
        Ok(reply) => ("200 OK", reply),
        Err(error) => ("502 Bad Gateway", json!({"error": error}).to_string()),
    }
}

pub fn terminal_qr(text: &str) -> Option<String> {
    let code = QrCode::new(text.as_bytes()).ok()?;
    let width = code.width();
    let colors = code.to_colors();

    let dark = |x: isize, y: isize| {
        x >= 0
            && y >= 0
            && (x as usize) < width
            && (y as usize) < width
            && colors[y as usize * width + x as usize] == Color::Dark
    };

    let margin = 2;
    let mut lines = Vec::new();

    for row in (-margin..width as isize + margin).step_by(2) {
        let line: String = (-margin..width as isize + margin)
            .map(|column| match (dark(column, row), dark(column, row + 1)) {
                (true, true) => ' ',
                (true, false) => '\u{2584}',
                (false, true) => '\u{2580}',
                (false, false) => '\u{2588}',
            })
            .collect();
        lines.push(line);
    }

    Some(lines.join("\n"))
}

fn local_address() -> Result<String, String> {
    let configured = astral_tools_build::flags::environment("ASTRAL_BRIDGE_HOST");

    if !configured.is_empty() {
        return Ok(configured);
    }

    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
    socket
        .connect(ROUTE_PROBE)
        .map_err(|error| error.to_string())?;

    Ok(socket
        .local_addr()
        .map_err(|error| error.to_string())?
        .ip()
        .to_string())
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_LENGTH];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|error| format!("read randomness: {error}"))?;

    Ok(bytes
        .iter()
        .map(|byte| char::from(TOKEN_ALPHABET[usize::from(byte & 31)]))
        .collect())
}

pub fn pairing_code(token: &str) -> String {
    token
        .as_bytes()
        .chunks(CODE_GROUP)
        .map(|group| String::from_utf8_lossy(group).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

fn listen(target: Target, address: &str) -> Result<(), String> {
    let listener = TcpListener::bind(address).map_err(|error| format!("{address}: {error}"))?;
    let target = Arc::new(target);
    let logs = Arc::clone(&target);
    let pushes = Arc::clone(&target);
    crate::bridge_stream::serve(crate::bridge_stream::Device {
        logs: Arc::new(move |since| {
            logs.call("GET", &format!("/logs?since={since}"), &Value::Null)
        }),
        push: Arc::new(move |body| {
            push_body(body).and_then(|body| pushes.call("PUT", "/plugin", &body))
        }),
    });

    for stream in listener.incoming().flatten() {
        let target = Arc::clone(&target);

        std::thread::spawn(move || match read_request(&stream) {
            Ok(request) => {
                let (status, body) = handle(&target, &request);

                if route_of(&request.path) == "/push" && status == "200 OK" {
                    println!("pushed a plugin from {}", request.origin);
                }

                respond(&stream, status, &request.origin, &body);
            }
            Err(error) => respond(
                &stream,
                "400 Bad Request",
                "",
                &json!({"error": error}).to_string(),
            ),
        });
    }

    Ok(())
}

pub fn serve(client: &DevClient) -> Result<(), String> {
    let address = format!("127.0.0.1:{BRIDGE_PORT}");
    println!("the addon studio can reach this device through http://{address}; stop with Ctrl-C");

    listen(Target::Device(client.clone()), &address)
}

pub fn serve_wireless() -> Result<(), String> {
    let fallback = format!("{}:{BRIDGE_PORT}", local_address()?);
    let address = this_host_name()
        .filter(|_| astral_tools_build::flags::environment("ASTRAL_BRIDGE_HOST").is_empty())
        .map_or_else(|| fallback.clone(), |name| format!("{name}:{BRIDGE_PORT}"));
    let relay = Arc::new(Relay::new(&address, &fallback, &random_token()?));

    if let Some(code) = terminal_qr(&relay.link) {
        println!("{code}");
    }

    println!(
        "scan this with the phone's camera (Developer mode on), or open {}",
        relay.link
    );
    let service_name = this_host_name().map_or_else(
        || "astral".to_owned(),
        |name| name.trim_end_matches(".local").to_owned(),
    );
    let port = BRIDGE_PORT.parse().unwrap_or_default();
    let text = crate::bonjour::txt_record(&[
        ("bridge", &format!("http://{address}")),
        ("fallback", &format!("http://{fallback}")),
    ]);
    let advertisement = crate::bonjour::advertise(&service_name, port, &text);

    if advertisement.is_some() {
        println!(
            "or pick {service_name} under Developer on the phone and enter the code {}",
            pairing_code(&relay.token)
        );
    }

    println!("the studio pushes through http://127.0.0.1:{BRIDGE_PORT}; stop with Ctrl-C");

    listen(Target::Phone(relay), &format!("0.0.0.0:{BRIDGE_PORT}"))
}

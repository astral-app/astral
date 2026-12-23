use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::api::Outcome;
use crate::api as lua;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

pub const MAX_PER_PLUGIN: usize = 4;
pub const MAX_MESSAGE: usize = 1 << 20;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);

pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

struct Open {
    plugin: String,
    url: String,
    outgoing: Sender<Outgoing>,
}

static OPEN: Mutex<Option<HashMap<u64, Open>>> = Mutex::new(None);

trait Transport: Read + Write + Send {
    fn set_timeout(&self, timeout: Duration);
}

impl Transport for TcpStream {
    fn set_timeout(&self, timeout: Duration) {
        let _ = self.set_read_timeout(Some(timeout));
    }
}

impl Transport for rustls::StreamOwned<rustls::ClientConnection, TcpStream> {
    fn set_timeout(&self, timeout: Duration) {
        let _ = self.sock.set_read_timeout(Some(timeout));
    }
}

fn with_open<T>(work: impl FnOnce(&mut HashMap<u64, Open>) -> T) -> T {
    work(
        OPEN.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(HashMap::new),
    )
}

#[allow(deprecated)]
fn tls_config() -> Arc<rustls::ClientConfig> {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();

    CONFIG
        .get_or_init(|| {
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            let config = rustls::ClientConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .expect("ring supports the default TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();

            Arc::new(config)
        })
        .clone()
}

pub struct Target {
    pub secure: bool,
    pub host: String,
    pub port: u16,
}

pub fn target(url: &str) -> Result<Target, String> {
    let (secure, rest) = if let Some(rest) = url.strip_prefix("wss://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("ws://") {
        (false, rest)
    } else {
        return Err("the URL must start with wss://".into());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();

    if authority.is_empty() || authority.contains('@') {
        return Err("the URL has no host".into());
    }

    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(']') || authority.starts_with('[') => (
            host.to_owned(),
            port.parse()
                .map_err(|_| "the URL has a bad port".to_owned())?,
        ),
        _ => (authority.to_owned(), if secure { 443 } else { 80 }),
    };
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();

    if !secure && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") {
        return Err("plain ws:// is only allowed to localhost; use wss://".into());
    }

    Ok(Target { secure, host, port })
}

fn connect(url: &str, target: &Target) -> Result<WebSocket<Box<dyn Transport>>, String> {
    let address = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or("the host did not resolve")?;
    let tcp =
        TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|error| error.to_string())?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(CONNECT_TIMEOUT));
    let _ = tcp.set_write_timeout(Some(CONNECT_TIMEOUT));
    let transport: Box<dyn Transport> = if target.secure {
        let name = rustls::pki_types::ServerName::try_from(target.host.clone())
            .map_err(|error| error.to_string())?;
        let connection =
            rustls::ClientConnection::new(tls_config(), name).map_err(|error| error.to_string())?;
        Box::new(rustls::StreamOwned::new(connection, tcp))
    } else {
        Box::new(tcp)
    };
    let (socket, _) = tungstenite::client(url, transport).map_err(|error| error.to_string())?;
    socket.get_ref().set_timeout(POLL);

    Ok(socket)
}

fn waiting(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

fn deliver(request: u64, event: &Value, finished: bool) -> bool {
    super::socket_event(request, event, finished)
}

fn drain(
    socket: &mut WebSocket<Box<dyn Transport>>,
    outgoing: &Receiver<Outgoing>,
) -> Result<bool, String> {
    loop {
        let message = match outgoing.try_recv() {
            Ok(Outgoing::Text(text)) => Message::text(text),
            Ok(Outgoing::Binary(bytes)) => Message::binary(bytes),
            Ok(Outgoing::Close) | Err(TryRecvError::Disconnected) => {
                let _ = socket.close(None);
                let _ = socket.flush();
                return Ok(false);
            }
            Err(TryRecvError::Empty) => return Ok(true),
        };

        socket.send(message).map_err(|error| error.to_string())?;
    }
}

fn incoming(message: Message) -> Option<Value> {
    match message {
        Message::Text(text) => Some(json!({ "event": "message", "data": text.as_str() })),
        Message::Binary(bytes) => Some(json!({
            "event": "message",
            "data": astral_base::base64::encode_base64(&bytes),
            "binary": true,
        })),
        _ => None,
    }
}

fn run(request: u64, url: &str, target: &Target, outgoing: &Receiver<Outgoing>) -> Value {
    let mut socket = match connect(url, target) {
        Ok(socket) => socket,
        Err(error) => return json!({ "event": "error", "data": error }),
    };

    if !deliver(request, &json!({ "event": "open" }), false) {
        let _ = socket.close(None);
        return Value::Null;
    }

    loop {
        match drain(&mut socket, outgoing) {
            Ok(true) => {}
            Ok(false) => return json!({ "event": "close", "code": 1000 }),
            Err(error) => return json!({ "event": "error", "data": error }),
        }

        match socket.read() {
            Ok(Message::Close(frame)) => {
                let (code, reason) = frame.map_or((1005, String::new()), |frame| {
                    (u16::from(frame.code), frame.reason.to_string())
                });
                return json!({ "event": "close", "code": code, "data": reason });
            }
            Ok(message) => {
                if let Some(event) = incoming(message)
                    && !deliver(request, &event, false)
                {
                    let _ = socket.close(None);
                    return Value::Null;
                }
            }
            Err(error) if waiting(&error) => {}
            Err(tungstenite::Error::ConnectionClosed) => {
                return json!({ "event": "close", "code": 1000 });
            }
            Err(error) => return json!({ "event": "error", "data": error.to_string() }),
        }
    }
}

pub fn open(lua: &mut Lua) -> Outcome {
    let decision = lua.require_declared(Capability::Network)?;
    let url = lua.check_text(1)?;
    lua.check_type(2, lua::TFUNCTION)?;
    let target = target(&url).map_err(|error| format!("astral.net.socket: {error}"))?;
    super::require_network_host(lua, &url, "astral.net.socket")?;
    super::private_text::check(lua, &url, "astral.net.socket")?;
    let plugin = super::identifier_of(lua);

    if with_open(|open| {
        open.values()
            .filter(|socket| socket.plugin == plugin)
            .count()
    }) >= MAX_PER_PLUGIN
    {
        return Err(format!(
            "astral.net.socket: at most {MAX_PER_PLUGIN} sockets per plugin"
        ));
    }

    let request = super::start_callback(lua, 2);

    if decision == super::permission_prompt::Decision::Ask {
        let Some(owner) = lua.plugin() else {
            return Err("astral.net.socket: no plugin is running".into());
        };
        let held = super::permission_prompt::hold(owner, request, move |allowed| {
            let error = if allowed {
                launch(request, plugin, url, target).err()
            } else {
                Some("permission denied".to_owned())
            };

            if let Some(error) = error {
                deliver(request, &json!({ "event": "error", "data": error }), true);
            }
        });

        if !held {
            deliver(
                request,
                &json!({ "event": "error", "data": "too many requests wait for a permission" }),
                true,
            );
        }
    } else {
        launch(request, plugin, url, target)?;
    }

    lua.push_integer(request as i64);

    Ok(1)
}

fn launch(request: u64, plugin: String, url: String, target: Target) -> Result<(), String> {
    let (sender, receiver) = channel();
    with_open(|open| {
        open.insert(
            request,
            Open {
                plugin,
                url: url.clone(),
                outgoing: sender,
            },
        );
    });

    std::thread::Builder::new()
        .name("astral-socket".into())
        .spawn(move || {
            let last = run(request, &url, &target, &receiver);
            with_open(|open| open.remove(&request));

            if !last.is_null() {
                deliver(request, &last, true);
            }
        })
        .map(|_| ())
        .map_err(|error| format!("astral.net.socket: {error}"))
}

fn queue(request: u64, message: Outgoing) -> bool {
    with_open(|open| {
        open.get(&request)
            .is_some_and(|socket| socket.outgoing.send(message).is_ok())
    })
}

pub fn send(lua: &mut Lua) -> Outcome {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let data = lua.check_bytes(2)?;

    if data.len() > MAX_MESSAGE {
        return Err("astral.net.send: messages are at most 1 MiB".into());
    }

    if let Some(url) = with_open(|open| open.get(&request).map(|socket| socket.url.clone())) {
        super::private_text::check(lua, &url, "astral.net.send")?;
    }

    let message = if lua.to_bool(3) {
        Outgoing::Binary(data.to_vec())
    } else {
        Outgoing::Text(String::from_utf8_lossy(data).into_owned())
    };
    let queued = queue(request, message);
    lua.push_bool(queued);

    Ok(1)
}

pub fn close(request: u64) -> bool {
    super::permission_prompt::drop_held(request) || queue(request, Outgoing::Close)
}

pub fn close_socket(lua: &mut Lua) -> Outcome {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let closed = close(request);
    lua.push_bool(closed);

    Ok(1)
}

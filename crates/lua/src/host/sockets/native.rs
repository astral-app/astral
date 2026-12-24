use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::{Outgoing, Target, deliver, forget};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);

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

#[allow(deprecated)]
fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();

    CONFIG
        .get_or_init(|| {
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };

            let config = rustls::ClientConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .map_err(|error| error.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();

            Ok(Arc::new(config))
        })
        .clone()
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
        let connection = rustls::ClientConnection::new(tls_config()?, name)
            .map_err(|error| error.to_string())?;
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

pub fn launch(request: u64, url: String, target: Target) -> Result<Sender<Outgoing>, String> {
    let (sender, receiver) = channel();

    std::thread::Builder::new()
        .name("astral-socket".into())
        .spawn(move || {
            let last = run(request, &url, &target, &receiver);
            forget(request);

            if !last.is_null() {
                deliver(request, &last, true);
            }
        })
        .map(|_| sender)
        .map_err(|error| format!("astral.net.socket: {error}"))
}

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::{Outgoing, Target, deliver, forget};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const SLEEP_UNTIL_WOKEN: libc::c_int = -1;
const WAKE_BUFFER: usize = 64;

trait Transport: Read + Write + Send {
    fn tcp(&self) -> &TcpStream;
}

impl Transport for TcpStream {
    fn tcp(&self) -> &TcpStream {
        self
    }
}

impl Transport for rustls::StreamOwned<rustls::ClientConnection, TcpStream> {
    fn tcp(&self) -> &TcpStream {
        &self.sock
    }
}

type Connection = WebSocket<Box<dyn Transport>>;

/// Hands messages to a socket's thread and wakes it.
#[derive(Clone)]
pub struct Outbox {
    messages: Sender<Outgoing>,
    bell: Arc<UnixStream>,
}

struct Inbox {
    messages: Receiver<Outgoing>,
    bell: UnixStream,
}

impl Outbox {
    pub fn send(&self, message: Outgoing) -> bool {
        let sent = self.messages.send(message).is_ok();
        let _ = (&*self.bell).write(&[0]);

        sent
    }
}

fn outbox() -> std::io::Result<(Outbox, Inbox)> {
    let (messages, received) = channel();
    let (bell, rung) = UnixStream::pair()?;
    bell.set_nonblocking(true)?;
    rung.set_nonblocking(true)?;

    Ok((
        Outbox {
            messages,
            bell: Arc::new(bell),
        },
        Inbox {
            messages: received,
            bell: rung,
        },
    ))
}

fn sleep_until_woken(socket: &Connection, inbox: &Inbox) {
    let readable = |fd: RawFd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };

    let mut watched = [
        readable(socket.get_ref().tcp().as_raw_fd()),
        readable(inbox.bell.as_raw_fd()),
    ];

    unsafe {
        libc::poll(
            watched.as_mut_ptr(),
            watched.len() as libc::nfds_t,
            SLEEP_UNTIL_WOKEN,
        );
    }

    let mut rings = [0; WAKE_BUFFER];
    while matches!((&inbox.bell).read(&mut rings), Ok(count) if count > 0) {}
}

fn read_now(socket: &mut Connection) -> Result<Message, tungstenite::Error> {
    let _ = socket.get_ref().tcp().set_nonblocking(true);
    let message = socket.read();
    let _ = socket.get_ref().tcp().set_nonblocking(false);

    message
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

fn connect(url: &str, target: &Target) -> Result<Connection, String> {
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
    Ok(socket)
}

fn waiting(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

fn drain(socket: &mut Connection, outgoing: &Receiver<Outgoing>) -> Result<bool, String> {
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

fn talk(
    socket: &mut Connection,
    inbox: &Inbox,
    mut tell: impl FnMut(&Value) -> bool,
    mut sleep: impl FnMut(&Connection, &Inbox),
) -> Value {
    if !tell(&json!({ "event": "open" })) {
        let _ = socket.close(None);
        return Value::Null;
    }

    loop {
        match drain(socket, &inbox.messages) {
            Ok(true) => {}
            Ok(false) => return json!({ "event": "close", "code": 1000 }),
            Err(error) => return json!({ "event": "error", "data": error }),
        }

        match read_now(socket) {
            Ok(Message::Close(frame)) => {
                let (code, reason) = frame.map_or((1005, String::new()), |frame| {
                    (u16::from(frame.code), frame.reason.to_string())
                });
                let _ = socket.flush();
                return json!({ "event": "close", "code": code, "data": reason });
            }
            Ok(message) => {
                if let Some(event) = incoming(message)
                    && !tell(&event)
                {
                    let _ = socket.close(None);
                    return Value::Null;
                }
            }
            Err(error) if waiting(&error) => {
                let _ = socket.flush();
                sleep(socket, inbox);
            }
            Err(tungstenite::Error::ConnectionClosed) => {
                return json!({ "event": "close", "code": 1000 });
            }
            Err(error) => return json!({ "event": "error", "data": error.to_string() }),
        }
    }
}

fn run(request: u64, url: &str, target: &Target, inbox: &Inbox) -> Value {
    match connect(url, target) {
        Ok(mut socket) => talk(
            &mut socket,
            inbox,
            |event| deliver(request, event, false),
            sleep_until_woken,
        ),
        Err(error) => json!({ "event": "error", "data": error }),
    }
}

pub fn launch(request: u64, url: String, target: Target) -> Result<Outbox, String> {
    let (outbox, inbox) = outbox().map_err(|error| format!("astral.net.socket: {error}"))?;

    std::thread::Builder::new()
        .name("astral-socket".into())
        .spawn(move || {
            let last = run(request, &url, &target, &inbox);
            forget(request);

            if !last.is_null() {
                deliver(request, &last, true);
            }
        })
        .map(|_| outbox)
        .map_err(|error| format!("astral.net.socket: {error}"))
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    const QUIET: Duration = Duration::from_millis(600);
    const BURST: usize = 3;

    fn echo_after_a_burst(listener: &TcpListener) {
        let (stream, _) = listener.accept().unwrap();
        let mut server = tungstenite::accept(stream).unwrap();

        for number in 0..BURST {
            server.write(Message::text(number.to_string())).unwrap();
        }

        server.flush().unwrap();

        while let Ok(message) = server.read() {
            if message.is_text() {
                server.send(message).unwrap();
            }
        }
    }

    #[test]
    fn a_quiet_connection_sleeps_and_wakes_for_a_send() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || echo_after_a_burst(&listener));
        let url = format!("ws://127.0.0.1:{port}/");
        let mut socket = connect(&url, &super::super::target(&url).unwrap()).unwrap();
        let (outbox, inbox) = outbox().unwrap();

        let sender = std::thread::spawn(move || {
            std::thread::sleep(QUIET);
            assert!(outbox.send(Outgoing::Text("late".into())));
            std::thread::sleep(QUIET);
            assert!(outbox.send(Outgoing::Close));
        });

        let mut heard = Vec::new();
        let mut sleeps = 0;

        let last = talk(
            &mut socket,
            &inbox,
            |event| {
                heard.extend(event["data"].as_str().map(str::to_owned));
                true
            },
            |socket, inbox| {
                sleeps += 1;
                sleep_until_woken(socket, inbox);
            },
        );
        drop(socket);
        sender.join().unwrap();
        server.join().unwrap();

        assert_eq!(heard, ["0", "1", "2", "late"]);
        assert_eq!(last["event"], "close");
        assert!(
            sleeps <= BURST + 3,
            "woke {sleeps} times in two quiet spells"
        );
    }
}

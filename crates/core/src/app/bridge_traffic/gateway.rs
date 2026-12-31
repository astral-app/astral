use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::frames::{self, Frame};
use super::{Delivery, Outgoing, carrier};
use crate::support::address::host_of;
use crate::wire::host_send::HostValue;

const GATEWAY_MARK: &str = "://gateway";
const VOICE_HOST_SUFFIX: &str = ".discord.media";
const COMPRESSED_MARK: &str = "compress=zstd-stream";
const MOST_SOCKETS: usize = 16;
const INVALID_SESSION: &str = r#"{"op":9,"d":false}"#;
const TEXT: &str = "text";
const BINARY: &str = "binary";
const ENDINGS: [&str; 2] = ["close", "error"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Gateway,
    Voice,
}

#[derive(Clone)]
struct Socket {
    guest: u64,
    id: i32,
    module: u16,
    line: Line,
    heard_as: &'static str,
    /// A call that sent text on this socket, without the text.
    sender: Option<Vec<u8>>,
}

static SOCKETS: Mutex<Vec<Socket>> = Mutex::new(Vec::new());
static FOLLOWED: AtomicUsize = AtomicUsize::new(0);
static ON_THE_WAY: AtomicUsize = AtomicUsize::new(0);
/// Whether the watchdog follows what Discord sends.
static IS_WATCHED: AtomicBool = AtomicBool::new(false);
static LANE: Mutex<Option<Sender<Message>>> = Mutex::new(None);

/// Keeps later messages behind this one until Phoenix has it.
pub struct Ticket(());

impl Ticket {
    fn take() -> Self {
        ON_THE_WAY.fetch_add(1, Ordering::AcqRel);
        Self(())
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        ON_THE_WAY.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Message {
    socket: Socket,
    contents: Contents,
    ticket: Ticket,
}

enum Contents {
    Received(Vec<u8>),
    Local(String),
}

fn sockets() -> MutexGuard<'static, Vec<Socket>> {
    SOCKETS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn line_of(url: &str) -> Option<Line> {
    if url.contains(GATEWAY_MARK) {
        return Some(Line::Gateway);
    }

    host_of(url)
        .ends_with(VOICE_HOST_SUFFIX)
        .then_some(Line::Voice)
}

fn socket(guest: u64, id: i32) -> Option<Socket> {
    sockets()
        .iter()
        .find(|socket| socket.guest == guest && socket.id == id)
        .cloned()
}

fn forget_where(gone: impl Fn(&Socket) -> bool) {
    let mut sockets = sockets();
    sockets.retain(|socket| !gone(socket));
    FOLLOWED.store(sockets.len(), Ordering::Release);
}

pub fn forget_guest(guest: u64) {
    forget_where(|socket| socket.guest == guest);
}

pub fn follows_any() -> bool {
    FOLLOWED.load(Ordering::Acquire) > 0
}

pub fn follows(guest: u64, frame: &Frame) -> bool {
    follows_any()
        && frame
            .integer("id", 0)
            .and_then(|id| socket(guest, id))
            .is_some_and(|socket| socket.module == frame.module)
}

pub fn opened(guest: u64, frame: &Frame) {
    let (Some(id), Some(url)) = (frame.integer("id", 0), frame.text("url", 0)) else {
        return;
    };

    forget_where(|socket| socket.guest == guest && socket.id == id);

    let Some(line) = line_of(url) else {
        return;
    };

    let mut sockets = sockets();

    if sockets.len() >= MOST_SOCKETS {
        sockets.remove(0);
    }

    sockets.push(Socket {
        guest,
        id,
        module: frame.module,
        line,
        heard_as: if url.contains(COMPRESSED_MARK) {
            BINARY
        } else {
            TEXT
        },
        sender: None,
    });
    FOLLOWED.store(sockets.len(), Ordering::Release);
}

pub fn closed(guest: u64, frame: &Frame) {
    if let Some(id) = frame.integer("id", 0) {
        forget_where(|socket| socket.guest == guest && socket.id == id);
    }
}

fn processed_outgoing(line: Line, text: &str) -> Option<String> {
    match line {
        Line::Gateway => crate::app::process_outgoing_gateway(text),
        Line::Voice => crate::app::process_outgoing_voice_gateway(text),
    }
}

fn remember_sender(guest: u64, id: i32, frame: &Frame) {
    if let Some(socket) = sockets()
        .iter_mut()
        .find(|socket| socket.guest == guest && socket.id == id)
    {
        socket.sender = Some(frame.with_body(&[]));
    }
}

pub fn sent(guest: u64, frame: &Frame) -> Outgoing {
    let Some(socket) = frame.integer("id", 0).and_then(|id| socket(guest, id)) else {
        return Outgoing::Pass;
    };

    if socket.sender.is_none() {
        remember_sender(guest, socket.id, frame);
    }

    let Ok(text) = std::str::from_utf8(frame.body()) else {
        return Outgoing::Pass;
    };

    match processed_outgoing(socket.line, text) {
        None => Outgoing::Pass,
        Some(changed) if changed.is_empty() => Outgoing::Taken,
        Some(changed) => Outgoing::Changed(frame.with_body(changed.as_bytes())),
    }
}

fn is_wanted(line: Line) -> bool {
    match line {
        Line::Gateway => {
            crate::app::staff_dev_tools_enabled() || crate::app::needs_gateway_events()
        }
        Line::Voice => crate::lua::host::events::may_need_voice_events(),
    }
}

/// Like `is_wanted`, but never waits for addon code: while some runs, a message counts as wanted.
fn may_want(line: Line) -> bool {
    match line {
        Line::Gateway => {
            crate::app::staff_dev_tools_enabled()
                || crate::app::bridge_compare::is_on()
                || crate::lua::host::events::may_need_gateway_events()
        }
        Line::Voice => crate::lua::host::events::may_need_voice_events(),
    }
}

fn stop_watching(line: Line) {
    if line == Line::Gateway && IS_WATCHED.swap(false, Ordering::AcqRel) {
        crate::app::gateway_watchdog::stop();
    }
}

/// Whether a message for one of the followed sockets has to be read, or has to wait behind one that is.
pub fn wants_messages() -> bool {
    if ON_THE_WAY.load(Ordering::Acquire) > 0 {
        return true;
    }

    let lines: Vec<Line> = sockets().iter().map(|socket| socket.line).collect();

    if [Line::Voice, Line::Gateway]
        .into_iter()
        .any(|line| lines.contains(&line) && may_want(line))
    {
        return true;
    }

    stop_watching(Line::Gateway);

    false
}

fn changed_text(line: Line, text: &str) -> Option<String> {
    if line == Line::Voice {
        return crate::app::process_voice_gateway_message(text);
    }

    IS_WATCHED.store(true, Ordering::Release);
    let processed = crate::app::process_gateway_message(text);

    crate::app::network::mark_staff_ready(processed.as_deref().unwrap_or(text)).or(processed)
}

/// Takes a message on its way to Phoenix, so addons can see it away from Phoenix's own thread.
pub fn takes(guest: u64, bytes: &[u8], frame: &Frame) -> bool {
    let Some(socket) = frame.integer("id", 0).and_then(|id| socket(guest, id)) else {
        return false;
    };

    let Some(event) = frame.text("event", 0) else {
        return false;
    };

    if ENDINGS.contains(&event) {
        forget_where(|known| known.guest == guest && known.id == socket.id);
    }

    let is_message = [TEXT, BINARY].contains(&event);
    let is_waiting = ON_THE_WAY.load(Ordering::Acquire) > 0;

    if !is_waiting && !(is_message && may_want(socket.line)) {
        return false;
    }

    enqueue(Message {
        socket,
        contents: Contents::Received(bytes.to_vec()),
        ticket: Ticket::take(),
    })
}

fn enqueue(message: Message) -> bool {
    let mut lane = LANE.lock().unwrap_or_else(PoisonError::into_inner);

    if lane.is_none() {
        let (sender, receiver) = channel::<Message>();
        let started = std::thread::Builder::new()
            .name("astral-gateway".to_owned())
            .spawn(move || {
                for message in receiver {
                    work(message);
                }
            });

        if started.is_err() {
            return false;
        }

        *lane = Some(sender);
    }

    lane.as_ref()
        .is_some_and(|sender| sender.send(message).is_ok())
}

fn processed(socket: &Socket, bytes: Vec<u8>) -> Vec<u8> {
    let changed = Frame::read(&bytes).and_then(|frame| {
        let event = frame.text("event", 0)?;

        if ![TEXT, BINARY].contains(&event) || !is_wanted(socket.line) {
            return None;
        }

        let text = std::str::from_utf8(frame.body()).ok()?;

        Some(frame.with_body(changed_text(socket.line, text)?.as_bytes()))
    });

    changed.unwrap_or(bytes)
}

fn local(socket: &Socket, text: &str) -> Option<Vec<u8>> {
    let changed = changed_text(socket.line, text);

    frames::event(
        "@ws",
        vec![
            frames::field("id", &HostValue::Int(socket.id))?,
            frames::field("event", &HostValue::Text(socket.heard_as.to_owned()))?,
        ],
        changed.as_deref().unwrap_or(text).as_bytes(),
    )
}

fn work(message: Message) {
    let Message {
        socket,
        contents,
        ticket,
    } = message;

    let frame = match contents {
        Contents::Received(bytes) => Some(processed(&socket, bytes)),
        Contents::Local(text) => local(&socket, &text),
    };

    if let (Some(frame), Some(carrier)) = (frame, carrier()) {
        (carrier.event)(Delivery {
            guest: socket.guest,
            frame,
            _ticket: Some(ticket),
        });
    }
}

fn current() -> Option<Socket> {
    sockets()
        .iter()
        .rev()
        .find(|socket| socket.line == Line::Gateway)
        .cloned()
}

/// Hands Phoenix a gateway message that Discord never sent.
pub fn dispatch(message: &str) -> bool {
    let Some(socket) = current().filter(|_| crate::wire::host_names::number("@ws").is_some())
    else {
        return false;
    };

    enqueue(Message {
        socket,
        contents: Contents::Local(message.to_owned()),
        ticket: Ticket::take(),
    })
}

/// Sends Discord a gateway message that Phoenix never wrote.
pub fn send(message: &str) -> bool {
    let (Some(socket), Some(carrier)) = (current(), carrier()) else {
        return false;
    };

    let Some(sender) = socket.sender else {
        return false;
    };

    let changed = processed_outgoing(socket.line, message);
    let message = changed.as_deref().unwrap_or(message);

    if message.is_empty() {
        return true;
    }

    Frame::read(&sender)
        .is_some_and(|sender| (carrier.call)(socket.guest, &sender.with_body(message.as_bytes())))
}

/// Has Discord start its gateway session anew, so addons get everything it opens with.
pub fn restart() -> bool {
    dispatch(INVALID_SESSION)
}

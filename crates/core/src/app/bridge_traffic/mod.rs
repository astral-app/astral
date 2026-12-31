//! Discord's web requests, their replies and its gateway, as they pass Phoenix's own message bridge. A platform hands
//! every call and event in here and says how to send its own; a frame that cannot be read passes unchanged.

mod frames;
mod gateway;
mod requests;

use std::sync::{Mutex, PoisonError, RwLock};

use super::passed_requests::Client;
use crate::wire::host_names;
use frames::Frame;

pub use gateway::{Ticket, dispatch as dispatch_gateway, restart, send as send_gateway};
pub use requests::send as send_discord_request;

/// How much of an event `wants_dispatch` looks at.
pub const DISPATCH_HEAD: usize = 6;

/// How a platform reaches Phoenix. Neither way may lead back into this module.
#[derive(Clone, Copy)]
pub struct Carrier {
    /// Sends the phone a call as if this guest made it.
    pub call: fn(u64, &[u8]) -> bool,
    /// Hands this guest an event on its own thread, in the order they are given.
    pub event: fn(Delivery) -> bool,
}

/// An event for Phoenix. Later messages wait until it is dropped.
pub struct Delivery {
    pub guest: u64,
    pub frame: Vec<u8>,
    _ticket: Option<Ticket>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outgoing {
    Pass,
    /// Astral sends it later, answers it itself or drops it.
    Taken,
    Changed(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Traffic {
    Request,
    Cancel,
    SocketOpen,
    SocketSend,
    SocketClose,
    Other,
}

#[derive(Clone, Copy)]
struct Numbers {
    edition: u32,
    request: u16,
    cancel: u16,
    open: u16,
    adopt: u16,
    send: u16,
    close: u16,
    reply: u16,
    message: u16,
}

static CARRIER: RwLock<Option<Carrier>> = RwLock::new(None);
static NUMBERS: Mutex<Option<Numbers>> = Mutex::new(None);

pub fn set_carrier(carrier: Carrier) {
    *CARRIER.write().unwrap_or_else(PoisonError::into_inner) = Some(carrier);
}

fn carrier() -> Option<Carrier> {
    *CARRIER.read().unwrap_or_else(PoisonError::into_inner)
}

/// Phoenix's numbers for everything read here, or `None` until all of them are known.
fn numbers() -> Option<Numbers> {
    let mut known = NUMBERS.lock().unwrap_or_else(PoisonError::into_inner);
    let edition = host_names::edition();

    if let Some(numbers) = known.filter(|numbers| numbers.edition == edition) {
        return Some(numbers);
    }

    if edition == 0 {
        return None;
    }

    *known = Some(Numbers {
        edition,
        request: host_names::number("Networking.request")?,
        cancel: host_names::number("Networking.cancel")?,
        open: host_names::number("WebSocket.open")?,
        adopt: host_names::number("WebSocket.adopt")?,
        send: host_names::number("WebSocket.sendText")?,
        close: host_names::number("WebSocket.close")?,
        reply: host_names::number("@http")?,
        message: host_names::number("@ws")?,
    });

    *known
}

fn named(number: u16, numbers: &Numbers) -> Traffic {
    match number {
        number if number == numbers.request => Traffic::Request,
        number if number == numbers.cancel => Traffic::Cancel,
        number if number == numbers.open || number == numbers.adopt => Traffic::SocketOpen,
        number if number == numbers.send => Traffic::SocketSend,
        number if number == numbers.close => Traffic::SocketClose,
        _ => Traffic::Other,
    }
}

/// What a call is by its looks, for the moment before Phoenix's names are read.
fn guessed(guest: u64, bytes: &[u8], frame: &Frame) -> Traffic {
    if frame
        .text("url", 0)
        .is_some_and(|url| url.starts_with("wss://"))
    {
        return Traffic::SocketOpen;
    }

    if gateway::follows(guest, frame) {
        return if frame.body().is_empty() {
            Traffic::SocketClose
        } else {
            Traffic::SocketSend
        };
    }

    let is_upload = host_names::number("Networking.upload") == Some(frame.number);

    if !is_upload && crate::network::host_requests::parse(bytes).is_some() {
        Traffic::Request
    } else {
        Traffic::Other
    }
}

/// A call Phoenix makes into the phone.
pub fn outgoing(guest: u64, bytes: &[u8]) -> Outgoing {
    if bytes.first() != Some(&frames::CALL) || carrier().is_none() {
        return Outgoing::Pass;
    }

    let known = frames::number_of(bytes)
        .zip(numbers())
        .map(|(number, numbers)| named(number, &numbers));

    if known == Some(Traffic::Other) {
        return Outgoing::Pass;
    }

    let Some(frame) = Frame::read(bytes) else {
        return Outgoing::Pass;
    };

    match known.unwrap_or_else(|| guessed(guest, bytes, &frame)) {
        Traffic::Request => return requests::sent(guest, bytes, &frame),
        Traffic::SocketSend => return gateway::sent(guest, &frame),
        Traffic::Cancel => requests::cancelled(guest, &frame),
        Traffic::SocketOpen => gateway::opened(guest, &frame),
        Traffic::SocketClose => gateway::closed(guest, &frame),
        Traffic::Other => {}
    }

    Outgoing::Pass
}

/// Whether an event that starts like this has to be read, decided before it is copied.
pub fn wants_dispatch(head: &[u8]) -> bool {
    if !requests::waits() && !gateway::follows_any() {
        return false;
    }

    let (is_reply, is_message) = match head.first() {
        Some(&frames::BATCH) => (true, true),
        Some(&frames::EVENT) => match numbers().zip(frames::number_of(head)) {
            Some((numbers, number)) => (number == numbers.reply, number == numbers.message),
            None => (true, true),
        },
        _ => return false,
    };

    is_reply && requests::waits()
        || is_message && gateway::follows_any() && gateway::wants_messages()
}

/// Takes an event on its way to Phoenix when addons have to see it first; it comes back through the carrier.
pub fn takes_event(guest: u64, bytes: &[u8]) -> bool {
    if bytes.first() != Some(&frames::EVENT)
        || !(requests::waits() || gateway::follows_any())
        || carrier().is_none()
    {
        return false;
    }

    let Some(frame) = Frame::read(bytes) else {
        return false;
    };

    match numbers() {
        Some(numbers) if frame.number == numbers.reply => requests::takes(guest, bytes, &frame),
        Some(numbers) if frame.number == numbers.message => gateway::takes(guest, bytes, &frame),
        Some(_) => false,
        None if frame.text("event", 0).is_some() => gateway::takes(guest, bytes, &frame),
        None => frame.integer("status", 1).is_some() && requests::takes(guest, bytes, &frame),
    }
}

/// Forgets everything of a guest that ended.
pub fn guest_gone(guest: u64) {
    gateway::forget_guest(guest);
    requests::forget_guest(guest);
}

/// Whether a request in OkHttp is one that was already handled here.
pub fn already_handled(method: &str, url: &str) -> bool {
    super::passed_requests::take(Client::OkHttp, Some(method), url)
}

/// Like `already_handled`, for Cronet, which learns the address before the method.
pub fn already_handled_at(url: &str) -> bool {
    super::passed_requests::take(Client::Cronet, None, url)
}

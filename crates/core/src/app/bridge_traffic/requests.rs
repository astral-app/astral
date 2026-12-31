use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value};

use super::frames::{self, Frame};
use super::{Delivery, Outgoing, carrier};
use crate::app::exchange::{self, Decision};
use crate::app::{CompletedRequest, passed_requests};
use crate::lua::host::http::{HttpRequest, HttpResponse, MAXIMUM_HTTP_BODY};
use crate::network::host_requests::{self, Request};
use crate::support::address::{host_of, path_of};
use crate::support::base64::encode_base64;
use crate::wire::host_send::HostValue;

const STAGES: u32 = exchange::BLOCK | exchange::MARK_STAFF | exchange::INTERCEPT;
const API_HOST: &str = "discord.com";
const API_PREFIX: &str = "/api/v";
const AUTHORIZATION: &str = "authorization";
const CONTENT_ENCODING: &str = "content-encoding";
const NO_CONTENT: i64 = 204;
const NO_ANSWER: &str = "Discord could not be reached";
const UNREADABLE: &str = "the answer could not be read";
const NOT_READY: &str = "Discord has not called its API yet";
const FIRST_OWN: i32 = 0x4154_0000;
const LAST_OWN: i32 = 0x4154_FFFF;
const GZIP_START: [u8; 2] = [0x1F, 0x8B];
const ZSTD_START: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
const STALE_REPLY_HEADERS: [&str; 2] = ["content-length", CONTENT_ENCODING];
const SINK_DROPPED_HEADERS: [&str; 3] = [AUTHORIZATION, "cookie", "content-type"];

const DROPPED_TEMPLATE_HEADERS: [&str; 9] = [
    "content-length",
    "content-type",
    CONTENT_ENCODING,
    "x-context-properties",
    "x-audit-log-reason",
    "if-none-match",
    "if-modified-since",
    "range",
    "idempotency-key",
];

type Key = (u64, i32);

/// A request an addon sent as the signed-in account.
#[derive(Clone)]
struct Own {
    request: u64,
    url: String,
}

enum Stage {
    /// Addons still look at the request.
    Held,
    /// Phoenix gave up on it while they did.
    Cancelled,
    Sent {
        exchange: Option<u64>,
        own: Option<Own>,
    },
}

struct Signed {
    guest: u64,
    /// The last call Phoenix signed, without its body.
    frame: Vec<u8>,
}

static STAGE: Mutex<BTreeMap<Key, Stage>> = Mutex::new(BTreeMap::new());
static WAITING: AtomicUsize = AtomicUsize::new(0);
static SIGNED: Mutex<Option<Signed>> = Mutex::new(None);
static NEXT_OWN: AtomicI32 = AtomicI32::new(FIRST_OWN);

fn stages() -> MutexGuard<'static, BTreeMap<Key, Stage>> {
    STAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn signed() -> MutexGuard<'static, Option<Signed>> {
    SIGNED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn enter(key: Key, stage: Stage) {
    let mut stages = stages();
    stages.insert(key, stage);
    WAITING.store(stages.len(), Ordering::Release);
}

fn leave(key: Key) -> Option<Stage> {
    let mut stages = stages();
    let stage = stages.remove(&key);
    WAITING.store(stages.len(), Ordering::Release);

    stage
}

pub fn waits() -> bool {
    WAITING.load(Ordering::Acquire) > 0
}

fn read(frame: &[u8]) -> Option<HttpRequest> {
    let parsed = host_requests::parse(frame)?;

    Some(HttpRequest {
        method: parsed.method,
        url: parsed.url,
        path: parsed.path,
        headers: parsed.headers,
        body: parsed.body,
        ..HttpRequest::default()
    })
}

fn rebuilt(frame: &[u8], request: HttpRequest) -> Vec<u8> {
    host_requests::rebuild(
        frame,
        &Request {
            method: request.method,
            url: request.url,
            path: request.path,
            headers: request.headers,
            body: request.body,
        },
    )
}

fn remember_signed(guest: u64, frame: &Frame, request: &HttpRequest) {
    let is_signed = request
        .headers
        .iter()
        .any(|(name, value)| name == AUTHORIZATION && !value.is_empty());

    if is_signed && request.path.starts_with(API_PREFIX) && host_of(&request.url) == API_HOST {
        *signed() = Some(Signed {
            guest,
            frame: frame.with_body(&[]),
        });
    }
}

pub fn sent(guest: u64, bytes: &[u8], frame: &Frame) -> Outgoing {
    let (Some(request), Some(id)) = (read(bytes), frame.integer("id", 0)) else {
        return Outgoing::Pass;
    };

    remember_signed(guest, frame, &request);
    let flags = exchange::plan_flags(&request.method, &request.url, false) & STAGES;

    if flags == 0 {
        return Outgoing::Pass;
    }

    let call = Call {
        key: (guest, id),
        frame: bytes.to_vec(),
        own: None,
    };

    if flags & exchange::INTERCEPT == 0 || flags & exchange::BLOCK != 0 {
        return call.settle_now(exchange::begin_request(request, STAGES));
    }

    enter(call.key, Stage::Held);
    std::thread::spawn(move || call.ask(request));

    Outgoing::Taken
}

pub fn cancelled(guest: u64, frame: &Frame) {
    let Some(key) = frame.integer("id", 0).map(|id| (guest, id)) else {
        return;
    };

    if let Some(stage @ Stage::Held) = stages().get_mut(&key) {
        *stage = Stage::Cancelled;
        return;
    }

    if let Some(Stage::Sent {
        exchange: Some(exchange),
        ..
    }) = leave(key)
    {
        crate::support::executor::spawn(move || exchange::abandon(exchange, NO_ANSWER));
    }
}

pub fn forget_guest(guest: u64) {
    let mut kept = stages();
    let gone: Vec<Key> = kept
        .keys()
        .filter(|(owner, _)| *owner == guest)
        .copied()
        .collect();
    let lost: Vec<Stage> = gone.iter().filter_map(|key| kept.remove(key)).collect();
    WAITING.store(kept.len(), Ordering::Release);
    drop(kept);

    let mut held = signed();

    if held.as_ref().is_some_and(|signed| signed.guest == guest) {
        *held = None;
    }

    drop(held);

    crate::support::executor::spawn(move || {
        for stage in lost {
            if let Stage::Sent { exchange, own } = stage {
                if let Some(exchange) = exchange {
                    exchange::abandon(exchange, NO_ANSWER);
                }

                if let Some(own) = own {
                    own.fail(NO_ANSWER);
                }
            }
        }
    });
}

/// One request on its way from Phoenix or an addon to Discord.
struct Call {
    key: Key,
    frame: Vec<u8>,
    own: Option<Own>,
}

impl Call {
    fn ask(self, request: HttpRequest) {
        exchange::begin_request_then(request, STAGES, move |decision| {
            let was_cancelled = matches!(leave(self.key), Some(Stage::Cancelled));

            if was_cancelled {
                if let Decision::Forward {
                    exchange: Some(exchange),
                    ..
                } = decision
                {
                    exchange::abandon(exchange, NO_ANSWER);
                }

                return;
            }

            let (key, own) = (self.key, self.own.clone());
            let unchanged = self.frame.clone();

            let frame = match self.settle_now(decision) {
                Outgoing::Pass => unchanged,
                Outgoing::Changed(frame) => frame,
                Outgoing::Taken => return,
            };

            let sent = carrier().is_some_and(|carrier| (carrier.call)(key.0, &frame));

            if sent {
                return;
            }

            if let Some(Stage::Sent {
                exchange: Some(exchange),
                ..
            }) = leave(key)
            {
                exchange::abandon(exchange, NO_ANSWER);
            }

            if let Some(own) = own {
                own.fail(NO_ANSWER);
            }
        });
    }

    fn settle_now(self, decision: Decision) -> Outgoing {
        match decision {
            Decision::Block => self.answer(&HttpResponse {
                status: NO_CONTENT,
                ..HttpResponse::default()
            }),
            Decision::Respond(response) => self.answer(&response),
            Decision::Forward { request, exchange } => {
                let changed = request.map(|request| rebuilt(&self.frame, request));
                let outgoing = changed.as_deref().unwrap_or(&self.frame);

                if let Some(request) = read(outgoing) {
                    passed_requests::remember(&request.method, &request.url);
                }

                if exchange.is_some() || self.own.is_some() {
                    enter(
                        self.key,
                        Stage::Sent {
                            exchange,
                            own: self.own,
                        },
                    );
                }

                changed.map_or(Outgoing::Pass, Outgoing::Changed)
            }
        }
    }

    fn answer(self, response: &HttpResponse) -> Outgoing {
        if let Some(own) = self.own {
            own.complete(response);
            return Outgoing::Taken;
        }

        let (guest, id) = self.key;

        let is_delivered =
            answer_frame(id, response)
                .zip(carrier())
                .is_some_and(|(frame, carrier)| {
                    (carrier.event)(Delivery {
                        guest,
                        frame,
                        _ticket: None,
                    })
                });

        if is_delivered {
            return Outgoing::Taken;
        }

        self.sent_to_sink(response)
            .map_or(Outgoing::Pass, Outgoing::Changed)
    }

    /// Has Phoenix fetch the answer from astral itself, while the names an answer needs are unknown.
    fn sent_to_sink(&self, response: &HttpResponse) -> Option<Vec<u8>> {
        let sink = crate::app::sink_answer(response)?;
        let mut request = read(&self.frame)?;
        request
            .headers
            .retain(|(name, _)| !SINK_DROPPED_HEADERS.contains(&name.as_str()));

        Some(rebuilt(
            &self.frame,
            HttpRequest {
                method: "GET".to_owned(),
                path: path_of(&sink),
                url: sink,
                body: Vec::new(),
                ..request
            },
        ))
    }
}

fn answer_frame(id: i32, response: &HttpResponse) -> Option<Vec<u8>> {
    frames::event(
        "@http",
        vec![
            frames::field("id", &HostValue::Int(id))?,
            frames::field(
                "status",
                &HostValue::Int(i32::try_from(response.status).ok()?),
            )?,
            (
                crate::wire::host_names::number("headers")?,
                frames::headers_value(&response.headers),
            ),
        ],
        &response.body,
    )
}

/// Takes the reply to a request that addons or astral still follow.
pub fn takes(guest: u64, bytes: &[u8], frame: &Frame) -> bool {
    let Some(id) = frame.integer("id", 0) else {
        return false;
    };

    let key = (guest, id);

    if !matches!(stages().get(&key), Some(Stage::Sent { .. })) {
        return false;
    }

    let Some(Stage::Sent { exchange, own }) = leave(key) else {
        return false;
    };

    let bytes = bytes.to_vec();
    std::thread::spawn(move || {
        let bytes = finished(bytes, exchange);

        match own {
            Some(own) => own.finish(&bytes),
            None => {
                if let Some(carrier) = carrier() {
                    (carrier.event)(Delivery {
                        guest,
                        frame: bytes,
                        _ticket: None,
                    });
                }
            }
        }
    });

    true
}

fn encoding_of<'a>(headers: &'a [(String, String)], body: &[u8]) -> &'a str {
    let named = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(CONTENT_ENCODING))
        .map(|(_, value)| value.as_str());

    if body.starts_with(&GZIP_START) {
        "gzip"
    } else if body.starts_with(&ZSTD_START) {
        "zstd"
    } else {
        named.filter(|name| *name == "br").unwrap_or_default()
    }
}

fn plain<'a>(headers: &[(String, String)], body: &'a [u8]) -> Option<Cow<'a, [u8]>> {
    let encoding = encoding_of(headers, body);

    if encoding.is_empty() {
        return Some(Cow::Borrowed(body));
    }

    decoded(encoding, body).map(Cow::Owned)
}

#[cfg(feature = "http")]
fn decoded(encoding: &str, body: &[u8]) -> Option<Vec<u8>> {
    match crate::network::content_encoding::decode(encoding, body, MAXIMUM_HTTP_BODY as u64) {
        Ok((plain, false)) => Some(plain),
        _ => None,
    }
}

/// The studio's phone has no compressed traffic, so its build leaves the decoders out.
#[cfg(not(feature = "http"))]
fn decoded(_encoding: &str, _body: &[u8]) -> Option<Vec<u8>> {
    None
}

fn reply_in(frame: &Frame) -> Result<HttpResponse, &'static str> {
    let status = frame.integer("status", 1).ok_or(UNREADABLE)?;

    if status <= 0 {
        return Err(NO_ANSWER);
    }

    let headers = frame.headers();
    let body = plain(&headers, frame.body())
        .ok_or(UNREADABLE)?
        .into_owned();

    Ok(HttpResponse {
        status: i64::from(status),
        headers,
        body,
    })
}

fn changed_reply(bytes: &[u8], exchange: u64) -> Option<Vec<u8>> {
    let frame = Frame::read(bytes)?;

    let reply = match reply_in(&frame) {
        Ok(reply) => reply,
        Err(reason) => {
            exchange::abandon(exchange, reason);
            return None;
        }
    };

    let changed = exchange::finish_response(exchange, reply)?;

    frame.with_reply(
        i32::try_from(changed.status).ok()?,
        &changed.body,
        &STALE_REPLY_HEADERS,
    )
}

fn finished(bytes: Vec<u8>, exchange: Option<u64>) -> Vec<u8> {
    exchange
        .and_then(|exchange| changed_reply(&bytes, exchange))
        .unwrap_or(bytes)
}

impl Own {
    fn completed(&self) -> CompletedRequest {
        CompletedRequest {
            request: self.request,
            status: 0,
            ok: false,
            url: self.url.clone(),
            headers: "{}".into(),
            body: String::new(),
            body_base64: None,
            error: None,
        }
    }

    fn fail(&self, reason: &str) {
        crate::app::complete_request(CompletedRequest {
            error: Some(reason.into()),
            ..self.completed()
        });
    }

    fn complete(&self, response: &HttpResponse) {
        let headers: Map<String, Value> = response
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), Value::String(value.clone())))
            .collect();
        let text = std::str::from_utf8(&response.body);

        crate::app::complete_request(CompletedRequest {
            status: response.status,
            ok: (200..300).contains(&response.status),
            headers: Value::Object(headers).to_string(),
            body_base64: text.is_err().then(|| encode_base64(&response.body)),
            body: text.map(str::to_owned).unwrap_or_default(),
            ..self.completed()
        });
    }

    fn finish(&self, bytes: &[u8]) {
        match Frame::read(bytes)
            .ok_or(UNREADABLE)
            .and_then(|frame| reply_in(&frame))
        {
            Ok(reply) => self.complete(&reply),
            Err(reason) => self.fail(reason),
        }
    }
}

fn api_base(url: &str) -> Option<&str> {
    let start = url.find(API_PREFIX)?;
    let version = &url[start + API_PREFIX.len()..];
    let digits = version.find(['/', '?']).unwrap_or(version.len());

    Some(&url[..start + API_PREFIX.len() + digits])
}

fn next_own() -> i32 {
    NEXT_OWN
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            Some(if id == LAST_OWN { FIRST_OWN } else { id + 1 })
        })
        .unwrap_or(FIRST_OWN)
}

/// A request like the last one Phoenix signed, for another part of Discord's API.
fn signed_call(request: u64, method: &str, path: &str, body: &str) -> Option<(Call, HttpRequest)> {
    let (guest, template) = signed()
        .as_ref()
        .map(|signed| (signed.guest, signed.frame.clone()))?;
    let mut next = read(&template)?;
    let url = format!("{}{path}", api_base(&next.url)?);
    next.headers
        .retain(|(name, _)| !DROPPED_TEMPLATE_HEADERS.contains(&name.as_str()));

    if !body.is_empty() {
        next.headers
            .push(("content-type".into(), "application/json".into()));
    }

    let next = HttpRequest {
        method: method.to_owned(),
        path: path_of(&url),
        url,
        body: body.as_bytes().to_vec(),
        ..next
    };
    let id = next_own();
    let frame = rebuilt(&template, next.clone());
    let frame = Frame::read(&frame)?.with_identifier(id)?;

    let call = Call {
        key: (guest, id),
        frame,
        own: Some(Own {
            request,
            url: next.url.clone(),
        }),
    };

    Some((call, next))
}

fn direct(request: u64, method: &str, path: &str, body: &str) {
    let own = Own {
        request,
        url: String::new(),
    };

    let Some(answer) = crate::app::discord::perform_direct(method, path, body) else {
        own.fail(NOT_READY);
        return;
    };

    let text = |field: &str| answer[field].as_str().unwrap_or_default().to_owned();

    crate::app::complete_request(CompletedRequest {
        status: answer["status"].as_i64().unwrap_or_default(),
        ok: answer["ok"].as_bool().unwrap_or_default(),
        url: text("url"),
        headers: answer["headers"].to_string(),
        body: text("body"),
        body_base64: answer["body_base64"].as_str().map(str::to_owned),
        error: answer["error"].as_str().map(str::to_owned),
        ..own.completed()
    });
}

/// Sends an addon's request as the signed-in account, the way Phoenix sends its own.
pub fn send(request: u64, method: &str, path: &str, body: &str) {
    let (method, path, body) = (method.to_owned(), path.to_owned(), body.to_owned());

    std::thread::spawn(move || match signed_call(request, &method, &path, &body) {
        Some((call, next)) => call.ask(next),
        None => direct(request, &method, &path, &body),
    });
}

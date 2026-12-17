use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::dev_server::{self, Request};

const POLL_TIMEOUT: Duration = Duration::from_secs(40);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_DELAY: Duration = Duration::from_secs(2);
const MAX_FAILURES: u32 = 15;
const MAX_REPLY: usize = 16 * 1024 * 1024;
const UNIQUE_LOCAL_MASK: u16 = 0xfe00;
const UNIQUE_LOCAL_PREFIX: u16 = 0xfc00;
const HTTP_OK: u16 = 200;
const HTTP_NO_CONTENT: u16 = 204;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub host: String,
    pub port: u16,
    pub token: String,
    pub fallback: Option<String>,
}

const LOCAL_SUFFIX: &str = ".local";

static PAIRED: Mutex<Option<Pairing>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn private_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback() || (v6.segments()[0] & UNIQUE_LOCAL_MASK) == UNIQUE_LOCAL_PREFIX
        }
    }
}

fn local_name(host: &str) -> bool {
    host.len() <= 253
        && host.strip_suffix(LOCAL_SUFFIX).is_some_and(|name| {
            !name.is_empty()
                && name.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && label
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                })
        })
}

fn authority(url: &str) -> Option<(&str, u16)> {
    let authority = url.strip_prefix("http://")?.trim_end_matches('/');
    let (host, port) = authority.rsplit_once(':')?;

    Some((host.trim_matches(['[', ']']), port.parse().ok()?))
}

fn private_literal(host: &str) -> Option<IpAddr> {
    host.parse()
        .ok()
        .filter(|address| private_address(*address))
}

pub fn parse_bridge(bridge: &str, fallback: &str, token: &str) -> Option<Pairing> {
    let (host, port) = authority(bridge)?;
    let token_valid =
        (16..=64).contains(&token.len()) && token.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let host = match private_literal(host) {
        Some(address) => address.to_string(),
        None if local_name(host) => host.to_ascii_lowercase(),
        None => return None,
    };
    let fallback = authority(fallback)
        .filter(|(_, fallback_port)| *fallback_port == port)
        .and_then(|(fallback, _)| private_literal(fallback))
        .map(|address| address.to_string());

    token_valid.then(|| Pairing {
        host,
        port,
        token: token.to_owned(),
        fallback,
    })
}

fn bridge_addresses(pairing: &Pairing) -> Vec<std::net::SocketAddr> {
    let resolved = (pairing.host.as_str(), pairing.port)
        .to_socket_addrs()
        .into_iter()
        .flatten()
        .filter(|address| private_address(address.ip()));
    let fallback = pairing
        .fallback
        .iter()
        .filter_map(|host| host.parse::<IpAddr>().ok())
        .map(|address| std::net::SocketAddr::new(address, pairing.port));

    resolved.chain(fallback).collect()
}

static REACHED: Mutex<Option<std::net::SocketAddr>> = Mutex::new(None);

fn last_reached() -> Option<std::net::SocketAddr> {
    *REACHED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn remember_reached(address: Option<std::net::SocketAddr>) {
    *REACHED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = address;
}

fn connect(pairing: &Pairing) -> Result<TcpStream, String> {
    if let Some(address) = last_reached().filter(|address| address.port() == pairing.port)
        && let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)
    {
        return Ok(stream);
    }

    remember_reached(None);
    let mut last = "the bridge has no address on the local network".to_owned();

    for address in bridge_addresses(pairing) {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                remember_reached(Some(address));
                return Ok(stream);
            }
            Err(error) => last = format!("{address}: {error}"),
        }
    }

    Err(last)
}

pub fn request_text(method: &str, path: &str, host: &str, body: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub fn parse_reply(reply: &[u8]) -> Option<(u16, String)> {
    let end = reply.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&reply[..end]).ok()?;
    let status = head.split_whitespace().nth(1)?.parse().ok()?;

    Some((
        status,
        String::from_utf8_lossy(&reply[end + 4..]).into_owned(),
    ))
}

fn send(pairing: &Pairing, method: &str, path: &str, body: &str) -> Result<(u16, String), String> {
    let mut stream = connect(pairing)?;
    stream
        .set_read_timeout(Some(POLL_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let host = format!("{}:{}", pairing.host, pairing.port);
    stream
        .write_all(request_text(method, path, &host, body).as_bytes())
        .map_err(|error| error.to_string())?;
    let mut reply = Vec::new();
    stream
        .take(MAX_REPLY as u64)
        .read_to_end(&mut reply)
        .map_err(|error| error.to_string())?;

    parse_reply(&reply).ok_or_else(|| "the bridge sent no HTTP reply".to_owned())
}

pub fn relayed_request(job: &Value) -> Request {
    let text = |key: &str| {
        job.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let body = text("body");

    Request {
        method: text("method"),
        route: text("route"),
        query: job["query"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
        json: serde_json::from_str(&body).unwrap_or(Value::Null),
        body,
    }
}

fn serve_one(pairing: &Pairing, job: &Value) -> Result<(), String> {
    let id = job.get("id").and_then(Value::as_u64).unwrap_or_default();
    let mut request = relayed_request(job);
    let response = dev_server::handle(&mut request, &dev_server::pairing_code());
    let reply = json!({"status": response.status, "body": response.body}).to_string();
    let path = format!("/relay/reply?token={}&id={id}", pairing.token);

    send(pairing, "POST", &path, &reply).map(|_| ())
}

fn relay(pairing: &Pairing, generation: u64) {
    let mut failures = 0;
    let next = format!("/relay/next?token={}", pairing.token);

    while GENERATION.load(Ordering::SeqCst) == generation && failures < MAX_FAILURES {
        let polled = send(pairing, "GET", &next, "").and_then(|(status, body)| match status {
            HTTP_OK => {
                let job: Value = serde_json::from_str(&body).map_err(|error| error.to_string())?;
                serve_one(pairing, &job)
            }
            HTTP_NO_CONTENT => Ok(()),
            other => Err(format!("the bridge answered {other}")),
        });

        match polled {
            Ok(()) => failures = 0,
            Err(failure) => {
                failures += 1;
                dev_server::append_log(&format!(
                    "Failed to reach the development bridge {}:{}: {failure}",
                    pairing.host, pairing.port
                ));
                std::thread::sleep(RETRY_DELAY);
            }
        }
    }

    let mut paired = PAIRED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if paired.as_ref() == Some(pairing) {
        *paired = None;
    }
}

pub fn pair(pairing: Pairing) {
    remember_reached(None);
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    *PAIRED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(pairing.clone());
    let _ = std::thread::Builder::new().spawn(move || relay(&pairing, generation));
}

pub fn paired() -> Option<Pairing> {
    PAIRED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

//! What happens to a request an addon sends from the simulated phone. The page only does what it is told here.

use std::collections::{BTreeMap, BTreeSet};

use astral_core::discord::http_answer;
use astral_core::support::base64::decode_base64;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Network;

const TIMEOUT_MS: f64 = 15_000.0;
const LONGEST_HOLD_MS: f64 = 2_000.0;
const SILENT_FOR_MS: f64 = 60_000.0;
const BITS: f64 = 8.0;
const OK: u16 = 200;
const RELAY: &str = "https://api.astral.llc/v1/studio/relay";

const NEVER_SENT: [&str; 7] = [
    "host",
    "user-agent",
    "content-length",
    "connection",
    "cookie",
    "origin",
    "referer",
];

const ONLY_A_SERVER_SENDS: [&str; 4] = ["user-agent", "cookie", "origin", "referer"];

const OFFLINE: &str = "The Internet connection appears to be offline.";
const TIMED_OUT: &str = "request failed: timeout";
const CANCELLED: &str = "request failed: cancelled";
const UNREACHABLE: &str = "the server could not be reached";
const BLOCKED: &str = "the browser blocked this request; the server does not allow web pages to read it (CORS). Sign in, and the studio sends it through astral instead";

/// What an addon asked for.
#[derive(Clone, Debug, Deserialize)]
pub struct Options {
    pub url: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, Value>,
    #[serde(default)]
    pub timeout_ms: Option<f64>,
}

impl Options {
    fn method(&self) -> String {
        self.method.as_deref().unwrap_or("GET").to_uppercase()
    }

    fn only_reads(&self) -> bool {
        matches!(self.method().as_str(), "GET" | "HEAD")
    }
}

/// A request about to leave the phone.
#[derive(Clone, Debug, Deserialize)]
pub struct Leaving {
    pub options: Options,
    pub network: Network,
    /// Whether an account is signed in, so the relay may be used.
    pub signed_in: bool,
    /// Whether the studio has the file itself.
    pub sample: bool,
    /// Whether the engine waits for the answer.
    pub held: bool,
    /// A number from 0 up to 1 that decides whether a lossy connection drops it.
    pub roll: f64,
    pub now_ms: f64,
}

/// Why a request ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ended {
    /// The browser refused it, or the server is gone.
    Refused,
    /// The answer stopped halfway.
    Cut,
    Timeout,
    Cancelled,
    /// The phone went offline.
    Lost,
}

/// A request that ended without an answer.
#[derive(Clone, Debug, Deserialize)]
pub struct Failed {
    pub leaving: Leaving,
    pub relayed: bool,
    pub why: Ended,
}

/// An answer a server or the relay gave.
#[derive(Clone, Debug, Deserialize)]
pub struct Arrived {
    pub leaving: Leaving,
    pub relayed: bool,
    pub status: u16,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body_base64: String,
    /// What the relay says the server answered.
    #[serde(default)]
    pub relay_answer: Option<String>,
}

/// What the browser sends.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outgoing {
    pub url: String,
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub sends_body: bool,
    pub timeout_ms: f64,
    /// The request the relay should make, when it goes through the relay.
    pub relay: Option<String>,
}

/// What the page does next.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Next {
    Send {
        after_ms: f64,
        request: Outgoing,
    },
    Answer {
        after_ms: f64,
        answer: Value,
        /// The host the relay reached for the first time.
        first_relayed: Option<String>,
    },
}

#[derive(Serialize)]
struct Asked<'a> {
    url: &'a str,
    method: String,
    headers: &'a BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct Relayed {
    status: u16,
    url: String,
    headers: BTreeMap<String, String>,
}

/// What earlier requests taught about each server.
#[derive(Clone, Debug, Default)]
pub struct Requests {
    open: BTreeSet<String>,
    closed: BTreeSet<String>,
    relayed: BTreeSet<String>,
    silent_until: BTreeMap<String, f64>,
}

fn origin(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return String::new();
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);

    format!("{scheme}://{host}").to_lowercase()
}

fn host(url: &str) -> String {
    origin(url)
        .split_once("://")
        .map(|(_, host)| host.to_owned())
        .unwrap_or_default()
}

fn has(names: &[&str], name: &str) -> bool {
    names.iter().any(|known| known.eq_ignore_ascii_case(name))
}

fn fail_after(after_ms: f64, options: &Options, error: &str) -> Next {
    Next::Answer {
        after_ms,
        answer: http_answer::failure(&options.url, error),
        first_relayed: None,
    }
}

fn fail(options: &Options, error: &str) -> Next {
    fail_after(0.0, options, error)
}

fn timeout_ms(leaving: &Leaving) -> f64 {
    let asked = leaving.options.timeout_ms.unwrap_or(TIMEOUT_MS);

    if leaving.held {
        asked.min(LONGEST_HOLD_MS)
    } else {
        asked
    }
}

fn direct(leaving: &Leaving) -> Outgoing {
    let options = &leaving.options;
    let headers = options
        .headers
        .iter()
        .filter(|(name, _)| !has(&NEVER_SENT, name))
        .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
        .collect();

    Outgoing {
        url: options.url.clone(),
        method: options.method(),
        headers,
        sends_body: !options.only_reads(),
        timeout_ms: timeout_ms(leaving),
        relay: None,
    }
}

fn through_relay(leaving: &Leaving) -> Outgoing {
    let options = &leaving.options;

    let asked = Asked {
        url: &options.url,
        method: options.method(),
        headers: &options.headers,
    };

    Outgoing {
        url: RELAY.to_owned(),
        method: "POST".to_owned(),
        headers: vec![(
            "content-type".to_owned(),
            "application/octet-stream".to_owned(),
        )],
        sends_body: !options.only_reads(),
        timeout_ms: timeout_ms(leaving),
        relay: Some(json!(asked).to_string()),
    }
}

fn send(after_ms: f64, request: Outgoing) -> Next {
    Next::Send { after_ms, request }
}

impl Requests {
    fn relays_first(&self, leaving: &Leaving) -> bool {
        let options = &leaving.options;
        let origin = origin(&options.url);

        if !leaving.signed_in || leaving.sample || !origin.starts_with("https:") {
            return false;
        }

        self.closed.contains(&origin)
            || options
                .headers
                .keys()
                .any(|name| has(&ONLY_A_SERVER_SENDS, name))
            || (!options.only_reads() && !self.open.contains(&origin))
    }

    fn is_silent(&self, leaving: &Leaving) -> bool {
        leaving.held
            && self
                .silent_until
                .get(&origin(&leaving.options.url))
                .is_some_and(|until| *until > leaving.now_ms)
    }

    /// Decides how a request leaves, or how it fails before it does.
    pub fn leave(&self, leaving: &Leaving) -> Next {
        let options = &leaving.options;

        if leaving.network == Network::Offline {
            return fail(options, OFFLINE);
        }

        let latency = if leaving.held {
            0.0
        } else {
            leaving.network.delay_ms()
        };

        if leaving.network.drops(leaving.roll) && !leaving.network.drops_answer(leaving.roll) {
            return fail_after(latency, options, TIMED_OUT);
        }

        if self.is_silent(leaving) {
            return fail(options, TIMED_OUT);
        }

        if self.relays_first(leaving) {
            send(latency, through_relay(leaving))
        } else {
            send(latency, direct(leaving))
        }
    }

    /// Decides what follows a request that ended without an answer.
    pub fn fail(&mut self, failed: &Failed) -> Next {
        let Failed {
            leaving,
            relayed,
            why,
        } = failed;
        let options = &leaving.options;

        match why {
            Ended::Lost => fail(options, OFFLINE),
            Ended::Timeout => {
                if leaving.held {
                    self.silent_until
                        .insert(origin(&options.url), leaving.now_ms + SILENT_FOR_MS);
                }

                fail(options, TIMED_OUT)
            }
            Ended::Cancelled if !relayed => fail(options, CANCELLED),
            Ended::Refused if !relayed && leaving.signed_in && options.only_reads() => {
                self.closed.insert(origin(&options.url));

                send(0.0, through_relay(leaving))
            }
            Ended::Refused if !relayed => fail(options, BLOCKED),
            Ended::Refused | Ended::Cut | Ended::Cancelled => fail(options, UNREACHABLE),
        }
    }

    /// Turns what arrived into the answer the addon gets.
    pub fn arrive(&mut self, arrived: Arrived) -> Result<Next, String> {
        let leaving = &arrived.leaving;

        if leaving.network.drops_answer(leaving.roll) {
            return Ok(fail(&leaving.options, TIMED_OUT));
        }

        let url = &leaving.options.url;
        let body = decode_base64(&arrived.body_base64)
            .ok_or_else(|| format!("Failed to decode the answer body of {url}"))?;

        if arrived.relayed {
            return self.arrive_relayed(&arrived, body);
        }

        self.open.insert(origin(url));

        let after_ms = if arrived.leaving.held {
            0.0
        } else {
            arrived.leaving.network.transfer_ms(body.len())
        };

        Ok(Next::Answer {
            after_ms,
            answer: http_answer::answer(url, arrived.status, &json!(arrived.headers), body, "h2"),
            first_relayed: None,
        })
    }

    fn arrive_relayed(&mut self, arrived: &Arrived, body: Vec<u8>) -> Result<Next, String> {
        let options = &arrived.leaving.options;

        let Some(answer) = arrived
            .relay_answer
            .as_deref()
            .filter(|_| arrived.status == OK)
        else {
            let refused: Value = serde_json::from_slice(&body).unwrap_or_default();
            let reason = refused["message"].as_str().map_or_else(
                || format!("The relay answered {}.", arrived.status),
                str::to_owned,
            );

            return Ok(fail(options, &reason));
        };

        let relayed: Relayed = serde_json::from_str(answer)
            .map_err(|error| format!("Failed to read the relay's answer: {error}"))?;
        let host = host(&options.url);
        let first_relayed = self.relayed.insert(host.clone()).then_some(host);

        Ok(Next::Answer {
            after_ms: 0.0,
            answer: http_answer::answer(
                &relayed.url,
                relayed.status,
                &json!(relayed.headers),
                body,
                "h2",
            ),
            first_relayed,
        })
    }
}

impl Network {
    fn kilobits_per_second(self) -> f64 {
        match self {
            Network::Online | Network::Slow | Network::Offline => 0.0,
            Network::Wifi => 20_000.0,
            Network::Lte => 12_000.0,
            Network::Lossy | Network::Unsteady => 2_000.0,
            Network::ThreeG => 750.0,
            Network::Edge => 60.0,
        }
    }

    /// How long a body takes to arrive after its first byte.
    pub fn transfer_ms(self, bytes: usize) -> f64 {
        let speed = self.kilobits_per_second();

        if speed > 0.0 {
            (bytes as f64 * BITS / speed).round()
        } else {
            0.0
        }
    }

    /// Whether the connection loses a request, for a roll from 0 up to 1.
    pub fn drops(self, roll: f64) -> bool {
        const PER_MILLE: f64 = 1_000.0;

        roll * PER_MILLE < self.loss_per_mille() as f64
    }

    pub fn drops_answer(self, roll: f64) -> bool {
        self == Network::Unsteady && self.drops(roll) && !self.drops(roll * 2.0)
    }
}

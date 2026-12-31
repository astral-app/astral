use std::collections::VecDeque;

use astral_core::app::exchange;
use astral_world::{Dice, body_misfits};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{API, Simulator, Waiting, is_done, request_of};

const ONLINE_MS: f64 = 60.0;
const UNSENT_MS: f64 = 1500.0;
const LOSSY_PER_MILLE: u64 = 200;
const BUSY_PER_MILLE: u64 = 10;
const HALF_PER_MILLE: u64 = 500;
const RESENT_AFTER: f64 = 2.0;
const LUCK: u64 = 59;
pub(crate) const OFFLINE_ERROR: &str = "The Internet connection appears to be offline.";
const LOST_ERROR: &str = "request failed: timeout";
pub(super) const LOST_ON_THE_WAY: &str = "lost before Discord got it";
const TYPING: &str = "TYPING_START";

/// How the phone reaches Discord. The page's network profiles have the same names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    #[default]
    Online,
    Wifi,
    Lte,
    #[serde(rename = "3g")]
    ThreeG,
    Slow,
    Edge,
    Lossy,
    Unsteady,
    Offline,
}

impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Network::Online => "online",
            Network::Wifi => "wifi",
            Network::Lte => "lte",
            Network::ThreeG => "3g",
            Network::Slow => "slow",
            Network::Edge => "edge",
            Network::Lossy => "lossy",
            Network::Unsteady => "unsteady",
            Network::Offline => "offline",
        }
    }

    pub(crate) fn delay_ms(self) -> f64 {
        match self {
            Network::Online | Network::Offline => 0.0,
            Network::Wifi => 40.0,
            Network::Lte => 70.0,
            Network::Lossy | Network::Unsteady => 150.0,
            Network::ThreeG => 300.0,
            Network::Edge => 850.0,
            Network::Slow => 1500.0,
        }
    }

    pub(crate) fn loss_per_mille(self) -> u64 {
        match self {
            Network::Wifi => BUSY_PER_MILLE,
            Network::Lossy | Network::Unsteady => LOSSY_PER_MILLE,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Answered,
    NeverArrives,
    AnswerLost,
}

#[derive(Clone)]
struct Coming {
    due_ms: f64,
    event: Value,
}

#[derive(Clone)]
struct Unsent {
    due_ms: f64,
    channel: String,
    nonce: String,
}

/// What is on its way between Discord and the phone.
#[derive(Clone)]
pub struct Connection {
    pub network: Network,
    coming: VecDeque<Coming>,
    unsent: Vec<Unsent>,
    luck: Dice,
}

impl Connection {
    pub fn new(network: Network) -> Self {
        Self {
            network,
            coming: VecDeque::new(),
            unsent: Vec::new(),
            luck: Dice::new(LUCK),
        }
    }

    pub fn is_offline(&self) -> bool {
        self.network == Network::Offline
    }

    fn loses(&mut self) -> bool {
        let loss = self.network.loss_per_mille();

        loss > 0 && self.luck.chance(loss)
    }

    pub fn fate(&mut self) -> Fate {
        if !self.loses() {
            Fate::Answered
        } else if self.network == Network::Unsteady && self.luck.chance(HALF_PER_MILLE) {
            Fate::AnswerLost
        } else {
            Fate::NeverArrives
        }
    }

    pub fn answer_ms(&self) -> f64 {
        ONLINE_MS + self.network.delay_ms()
    }

    /// Takes an event that cannot reach the phone at once, or gives it back.
    fn hold(&mut self, event: Value, now_ms: f64) -> Option<Value> {
        if self.network == Network::Online && self.coming.is_empty() {
            return Some(event);
        }

        if self.is_offline() && event["t"] == TYPING {
            return None;
        }

        let resent = if self.loses() { RESENT_AFTER } else { 0.0 };
        let sooner = now_ms + self.network.delay_ms() * (1.0 + resent);
        let due_ms = self
            .coming
            .back()
            .map_or(sooner, |last| last.due_ms.max(sooner));
        self.coming.push_back(Coming { due_ms, event });

        None
    }

    fn arrived(&mut self, now_ms: f64) -> Option<Value> {
        let is_due = self.coming.front()?.due_ms <= now_ms;

        (is_due && !self.is_offline())
            .then(|| self.coming.pop_front())
            .flatten()
            .map(|coming| coming.event)
    }

    fn started(&self) -> bool {
        !self
            .coming
            .iter()
            .any(|coming| coming.event["t"] == "READY")
    }

    pub fn next_ms(&self) -> Option<f64> {
        let coming = self
            .coming
            .front()
            .filter(|_| !self.is_offline())
            .map(|coming| coming.due_ms);

        self.unsent
            .iter()
            .map(|unsent| unsent.due_ms)
            .chain(coming)
            .reduce(f64::min)
    }
}

pub fn failed_answer(request: &Value, error: &str) -> Value {
    json!({ "kind": "discord", "request": request, "status": 0, "ok": false, "error": error })
}

impl Simulator {
    pub fn set_network(&mut self, network: Network) {
        let was_offline = self.connection.is_offline();
        self.connection.network = network;

        match (was_offline, self.connection.is_offline()) {
            (false, true) => {
                self.announce("network.offline");
                self.lose_answers();
            }
            (true, false) => {
                self.announce("network.online");
                self.come_back();
            }
            _ => {}
        }
    }

    fn lose_answers(&mut self) {
        for waiting in &mut self.waiting {
            if waiting.answer["kind"] == "discord" {
                waiting.due_ms = self.now_ms;
                waiting.answer = failed_answer(&waiting.answer["request"], OFFLINE_ERROR);
            }
        }
    }

    fn come_back(&mut self) {
        let due_ms = self.now_ms + self.connection.network.delay_ms();

        for coming in &mut self.connection.coming {
            coming.due_ms = due_ms;
        }

        if self.connection.started() {
            self.server.resume();
        }

        self.sync();
        self.deliver();
    }

    pub(super) fn hold_or_arrive(&mut self, event: Value) {
        if let Some(event) = self.connection.hold(event, self.now_ms) {
            self.arrive(event);
        }
    }

    /// Brings the events that are due by now.
    pub(super) fn deliver(&mut self) {
        while let Some(event) = self.connection.arrived(self.now_ms) {
            self.arrive(event);
        }
    }

    /// Shows an own message as being sent until the connection has carried it.
    pub(super) fn send_later(&mut self, body: &Value) {
        let channel = self.channel.clone();
        self.client.show_unsent(&channel, body);
        self.wait_for(channel, body["nonce"].as_str().unwrap_or_default());
    }

    fn wait_for(&mut self, channel: String, nonce: &str) {
        let delay = if self.connection.is_offline() {
            UNSENT_MS
        } else {
            self.connection.network.delay_ms()
        };

        self.connection.unsent.push(Unsent {
            due_ms: self.now_ms + delay,
            channel,
            nonce: nonce.to_owned(),
        });
        self.stale = true;
    }

    pub(super) fn retry(&mut self, nonce: &str) {
        let channel = self.channel.clone();

        if self.client.unsent(&channel, nonce).is_some() {
            self.client.mark_unsent(&channel, nonce, false);
            self.wait_for(channel, nonce);
        }
    }

    /// Has Discord take a message whose answer the connection loses.
    fn send_unanswered(&mut self, channel: &str, nonce: &str, body: &Value) {
        let route = format!("/channels/{channel}/messages");
        let (channel, nonce) = (channel.to_owned(), nonce.to_owned());
        let original = body.clone();
        let asked = request_of("POST", &route, body);

        self.decide_then(asked, move |simulator, decision| {
            let is_sent = simulator.send_and_lose_answer(&route, original, decision);

            if !is_sent {
                simulator.fail_to_send(&channel, &nonce);
            }
        });
    }

    fn send_and_lose_answer(
        &mut self,
        route: &str,
        original: Value,
        decision: exchange::Decision,
    ) -> bool {
        let exchange::Decision::Forward { request, exchange } = decision else {
            return false;
        };

        if let Some(exchange) = exchange {
            exchange::abandon(exchange, LOST_ERROR);
        }

        let body = request.map_or(original, |request| {
            serde_json::from_slice(&request.body).unwrap_or(Value::Null)
        });
        let answer = self.server.request("POST", route, &body);
        self.sync();
        self.tell_lost_answer("POST", route, answer.status);

        answer.status < 300
    }

    fn fail_to_send(&mut self, channel: &str, nonce: &str) {
        self.client.mark_unsent(channel, nonce, true);
        self.stale = true;
    }

    pub(super) fn tell_loss(&self, method: &str, route: &str, reason: &str) {
        self.phone
            .bridge()
            .note_call("Request", &format!("{method} {route}"), reason);
    }

    fn tell_lost_answer(&self, method: &str, route: &str, status: u16) {
        let reason = format!("Discord answered {status}, but the answer got lost");
        self.tell_loss(method, route, &reason);
    }

    pub(super) fn answer_addon(&mut self, effect: &Value) {
        let request = &effect["request"];
        let path = effect["path"].as_str().unwrap_or_default();
        let method = effect["method"].as_str().unwrap_or("GET");

        let body = match &effect["body"] {
            Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
            other => other.clone(),
        };

        self.note_sent(method, path, &body);

        if self.connection.is_offline() {
            self.answer_after(0.0, failed_answer(request, OFFLINE_ERROR));
            return;
        }

        let late_ms = self.outbox.as_ref().map_or(0.0, |outbox| outbox.late_ms);
        let delay = self.connection.answer_ms() + late_ms;
        let fate = self.connection.fate();

        if fate == Fate::NeverArrives {
            self.tell_loss(method, path, LOST_ON_THE_WAY);
            self.answer_after(delay, failed_answer(request, LOST_ERROR));
            return;
        }

        self.name_misfits(method, path, &body);
        let answer = self.server.request(method, path, &body);
        self.sync();

        if fate == Fate::AnswerLost {
            self.tell_lost_answer(method, path, answer.status);
            self.answer_after(delay, failed_answer(request, LOST_ERROR));
            return;
        }

        let text = if answer.body.is_null() {
            String::new()
        } else {
            answer.body.to_string()
        };

        self.answer_after(
            delay,
            json!({
                "kind": "discord",
                "request": request,
                "status": answer.status,
                "ok": (200..300).contains(&answer.status),
                "url": format!("{API}{path}"),
                "headers": answer.headers,
                "body": text,
            }),
        );
    }

    fn name_misfits(&mut self, method: &str, path: &str, body: &Value) {
        for misfit in body_misfits(method, path, body) {
            let place = if misfit.place.is_empty() {
                "the body"
            } else {
                &misfit.place
            };

            self.effects.push(json!({
                "kind": "log",
                "line": format!("warning: {method} {path}: {place} {}, says Discord's API description", misfit.reason),
            }));
        }
    }

    fn answer_after(&mut self, delay: f64, answer: Value) {
        self.waiting.push(Waiting {
            due_ms: self.now_ms + delay,
            answer,
        });
    }

    pub(super) fn send_waiting(&mut self) {
        let now_ms = self.now_ms;
        let (due, later) = std::mem::take(&mut self.connection.unsent)
            .into_iter()
            .partition::<Vec<_>, _>(|unsent| unsent.due_ms <= now_ms);
        self.connection.unsent = later;

        for Unsent { channel, nonce, .. } in due {
            let Some((body, _)) = self.client.unsent(&channel, &nonce) else {
                continue;
            };

            let body = body.clone();
            let route = format!("/channels/{channel}/messages");
            let fate = self.connection.fate();

            match fate {
                Fate::Answered => {
                    self.request_then("POST", &route, &body, move |simulator, answer| {
                        if !is_done(answer.as_ref()) {
                            simulator.fail_to_send(&channel, &nonce);
                        }
                    });
                }
                Fate::NeverArrives => {
                    self.tell_loss("POST", &route, LOST_ON_THE_WAY);
                    self.fail_to_send(&channel, &nonce);
                }
                Fate::AnswerLost => self.send_unanswered(&channel, &nonce, &body),
            }
        }
    }
}

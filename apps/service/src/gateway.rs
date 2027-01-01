use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use worker::wasm_bindgen_futures::spawn_local;
use worker::{
    Date, DurableObject, Env, Method, Request, Response, Result, RouteContext, Router, State, Url,
    WebSocket, WebsocketEvent, console_error, durable_object,
};

use crate::eta;

const ADDRESS: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
const BINDING: &str = "GATEWAY";
const NAME: &str = "presence";
const CONNECTED_AT: &str = "connected_at";
const LEASED_UNTIL: &str = "leased_until";
const LEASE: &str = "/lease";
const RELEASE: &str = "/release";
const LEASE_MS: u64 = 12 * 60 * 1000;
const PHONE_CLIENT: &str = "Discord iOS";
pub const STATUS: &str = "astral.llc/studio";

const HEARTBEAT: u64 = 1;
const IDENTIFY: u64 = 2;
const RECONNECT: u64 = 7;
const INVALID_SESSION: u64 = 9;
const HELLO: u64 = 10;
const HEARTBEAT_ACK: u64 = 11;
const CUSTOM_STATUS: u64 = 4;

const GUILD_MESSAGES: u64 = 1 << 9;
const MESSAGE_CONTENT: u64 = 1 << 15;
pub const INTENTS: u64 = GUILD_MESSAGES | MESSAGE_CONTENT;
const REFUSED_INTENTS: u16 = 4014;

const DEFAULT_BEAT_MS: u64 = 41_250;
const SHORTEST_BEAT_MS: u64 = 10_000;
pub const CONNECT_GAP_MS: u64 = 120_000;

/// What the gateway connection needs next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Connect,
    Beat,
    Wait(u64),
}

/// What is known about the open gateway connection.
#[derive(Default)]
pub struct Link {
    open: bool,
    answered: bool,
    sequence: Option<u64>,
    beat_ms: Option<u64>,
    intents: u64,
}

impl Link {
    /// A connection that was just opened, which asks Discord for `intents`.
    pub fn opened(intents: u64) -> Self {
        Self {
            open: true,
            answered: true,
            intents,
            ..Self::default()
        }
    }

    /// The time between two heartbeats in milliseconds.
    pub fn beat_ms(&self) -> u64 {
        self.beat_ms.unwrap_or(DEFAULT_BEAT_MS)
    }

    /// Decides what to do now, `since_connect` milliseconds after the last attempt to connect.
    pub fn step(&self, since_connect: Option<u64>) -> Step {
        if self.open && self.answered {
            return Step::Beat;
        }

        match since_connect {
            Some(passed) if passed < CONNECT_GAP_MS => Step::Wait(CONNECT_GAP_MS - passed),
            _ => Step::Connect,
        }
    }

    /// Notes a heartbeat that waits for its answer and gives the message to send.
    pub fn beat(&mut self) -> Value {
        self.answered = false;

        json!({ "op": HEARTBEAT, "d": self.sequence })
    }

    /// Takes in a message from Discord and gives the answer it asks for.
    pub fn receive(&mut self, message: &Value, token: &str) -> Option<Value> {
        if let Some(sequence) = message["s"].as_u64() {
            self.sequence = Some(sequence);
        }

        match message["op"].as_u64()? {
            HELLO => {
                self.beat_ms = message["d"]["heartbeat_interval"]
                    .as_u64()
                    .map(|interval| interval.max(SHORTEST_BEAT_MS));

                Some(identify(token, self.intents))
            }
            HEARTBEAT => Some(self.beat()),
            HEARTBEAT_ACK => {
                self.answered = true;

                None
            }
            RECONNECT | INVALID_SESSION => {
                self.open = false;

                None
            }
            _ => None,
        }
    }

    /// Notes that the connection is gone.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// The sign-in message: the events to receive, a phone as the client and the studio's address as the status.
pub fn identify(token: &str, intents: u64) -> Value {
    json!({
        "op": IDENTIFY,
        "d": {
            "token": token,
            "intents": intents,
            "properties": { "os": "iOS", "browser": PHONE_CLIENT, "device": PHONE_CLIENT },
            "presence": {
                "since": null,
                "activities": [{ "name": "Custom Status", "type": CUSTOM_STATUS, "state": STATUS }],
                "status": "online",
                "afk": false,
            },
        },
    })
}

type Connection = Rc<RefCell<Link>>;

/// Keeps the astral bot online: one object holds one connection to Discord's gateway.
#[durable_object(alarm)]
pub struct Gateway {
    state: State,
    env: Env,
    current: RefCell<Option<(WebSocket, Connection)>>,
    intents: Rc<Cell<u64>>,
}

impl DurableObject for Gateway {
    fn new(state: State, env: Env) -> Self {
        Self {
            state,
            env,
            current: RefCell::new(None),
            intents: Rc::new(Cell::new(INTENTS)),
        }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        if request.path() == LEASE {
            let until = Date::now().as_millis() + LEASE_MS;
            self.state.storage().put(LEASED_UNTIL, until as f64).await?;
            self.tend().await?;

            return Response::empty();
        }

        if request.path() == RELEASE {
            self.state.storage().delete(LEASED_UNTIL).await?;
            self.tend().await?;

            return Response::empty();
        }

        if self.state.storage().get_alarm().await?.is_none() {
            self.tend().await?;
        }

        Response::empty()
    }

    async fn alarm(&self) -> Result<Response> {
        self.tend().await?;

        Response::empty()
    }
}

impl Gateway {
    async fn tend(&self) -> Result<()> {
        let next = self.advance().await.unwrap_or_else(|error| {
            console_error!("Failed to keep the bot online: {error}");

            CONNECT_GAP_MS
        });

        self.state
            .storage()
            .set_alarm(Duration::from_millis(next))
            .await
    }

    async fn advance(&self) -> Result<u64> {
        let connected_at: Option<f64> = self.state.storage().get(CONNECTED_AT).await?;
        let now = Date::now().as_millis();
        let leased_until: Option<f64> = self.state.storage().get(LEASED_UNTIL).await?;

        if let Some(rest) = lease_left(leased_until, now) {
            if let Some((socket, _)) = self.current.borrow_mut().take() {
                let _ = socket.close::<String>(None, None);
            }

            return Ok(rest);
        }

        let since = connected_at.map(|at| now.saturating_sub(at as u64));
        let current = self.current.borrow().clone();
        let step = current
            .as_ref()
            .map_or(Link::default().step(since), |(_, link)| {
                link.borrow().step(since)
            });

        match (step, current) {
            (Step::Wait(rest), _) => Ok(rest),
            (Step::Beat, Some((socket, link))) => {
                let beat = link.borrow_mut().beat();
                let wait = link.borrow().beat_ms();

                if socket.send(&beat).is_err() {
                    link.borrow_mut().close();
                }

                Ok(wait)
            }
            (_, old) => {
                if let Some((socket, _)) = old {
                    let _ = socket.close::<String>(None, None);
                }

                self.state.storage().put(CONNECTED_AT, now as f64).await?;
                self.connect().await?;

                Ok(DEFAULT_BEAT_MS)
            }
        }
    }

    async fn connect(&self) -> Result<()> {
        let token = self.env.secret("DISCORD_BOT_TOKEN")?.to_string();
        let socket = WebSocket::connect(Url::parse(ADDRESS)?).await?;
        let link = Rc::new(RefCell::new(Link::opened(self.intents.get())));
        socket.accept()?;
        *self.current.borrow_mut() = Some((socket.clone(), link.clone()));
        spawn_local(listen(socket, link, token, self.intents.clone()));

        Ok(())
    }
}

async fn listen(socket: WebSocket, link: Connection, token: String, intents: Rc<Cell<u64>>) {
    let Ok(mut events) = socket.events() else {
        link.borrow_mut().close();
        return;
    };

    while let Some(Ok(event)) = events.next().await {
        let message = match event {
            WebsocketEvent::Message(message) => message,
            WebsocketEvent::Close(closed) => {
                if closed.code() == REFUSED_INTENTS {
                    console_error!("Failed to read messages: the bot may not see their text");
                    intents.set(0);
                }

                break;
            }
        };
        let Some(message) = message
            .text()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            continue;
        };

        if let Some((channel, reply)) = eta::answer(&message) {
            spawn_local(eta::respond(token.clone(), channel, reply));
        }

        let answer = link.borrow_mut().receive(&message, &token);

        if let Some(answer) = answer
            && socket.send(&answer).is_err()
        {
            break;
        }
    }

    link.borrow_mut().close();
}

/// The milliseconds the bot of `apps/bot` still has the gateway for itself.
pub fn lease_left(until: Option<f64>, now: u64) -> Option<u64> {
    (until? as u64).checked_sub(now).filter(|rest| *rest > 0)
}

/// Whether a request carries the bot's own token.
pub fn is_bot(authorization: Option<&str>, token: &str) -> bool {
    let digest = |text: &str| Sha256::digest(text.as_bytes());

    authorization.is_some_and(|given| digest(given) == digest(&format!("Bot {token}")))
}

async fn lease(request: Request, context: RouteContext<()>) -> Result<Response> {
    let token = context.env.secret("DISCORD_BOT_TOKEN")?.to_string();

    if !is_bot(request.headers().get("authorization")?.as_deref(), &token) {
        return Response::error("Only the astral bot may do this", 401);
    }

    let path = match request.method() {
        Method::Delete => RELEASE,
        _ => LEASE,
    };

    ask(&context.env, path).await?;

    Ok(Response::empty()?.with_status(204))
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .post_async("/v1/bot/lease", lease)
        .delete_async("/v1/bot/lease", lease)
}

/// Starts the bot's connection when it isn't running yet.
pub async fn keep_online(env: &Env) {
    if let Err(error) = ask(env, "/").await {
        console_error!("Failed to wake the bot's gateway connection: {error}");
    }
}

async fn ask(env: &Env, path: &str) -> Result<()> {
    env.durable_object(BINDING)?
        .id_from_name(NAME)?
        .get_stub()?
        .fetch_with_str(&format!("https://gateway{path}"))
        .await?;

    Ok(())
}

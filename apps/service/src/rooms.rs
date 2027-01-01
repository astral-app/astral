use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use worker::{
    Date, DurableObject, Env, Headers, Request, RequestInit, Response, Result, RouteContext,
    Router, State, WebSocket, WebSocketIncomingMessage, WebSocketPair, durable_object,
};

use crate::api::{error, random_hex};

const ROUTE: &str = "/v1/rooms/:room";
const BINDING: &str = "ROOMS";
const LIMITER: &str = "RELAY_LIMIT";
const ROOM_LENGTH: usize = 32;
const MEMBER_BYTES: usize = 8;
const POLICY: u16 = 1008;
const TOO_BIG: u16 = 1009;
pub const MAX_MEMBERS: usize = 16;
pub const MAX_MESSAGE_BYTES: usize = 12 * 1024;
/// Twice what a phone lets an addon send, and some more: the phone's window and this one start at different
/// times, and a slow network delivers messages together.
pub const MESSAGES_PER_WINDOW: u32 = 200;
pub const WINDOW_MS: u64 = 10_000;

/// What the room remembers of one connection: a random name, and how much it sent lately.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    window_started: u64,
    sent: u32,
}

impl Member {
    pub fn new(id: String) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Counts one message sent at `now`, and says whether the member may still send.
    pub fn may_send(&mut self, now: u64) -> bool {
        if now.saturating_sub(self.window_started) >= WINDOW_MS {
            self.window_started = now;
            self.sent = 0;
        }

        self.sent += 1;
        self.sent <= MESSAGES_PER_WINDOW
    }
}

pub fn valid_room(room: &str) -> bool {
    room.len() == ROOM_LENGTH
        && room
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn welcome(member: &str, others: &[String]) -> Value {
    json!({ "event": "welcome", "me": member, "members": others })
}

pub fn passed_on(member: &str, data: &str) -> Value {
    json!({ "event": "message", "from": member, "data": data })
}

/// Passes sealed messages between the phones in one room. It keeps nothing, and never says who is
/// behind a member.
#[durable_object(websocket)]
pub struct Room {
    state: State,
}

impl DurableObject for Room {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    async fn fetch(&self, _request: Request) -> Result<Response> {
        let others: Vec<String> = self
            .state
            .get_websockets()
            .iter()
            .filter_map(member_of)
            .map(|member| member.id)
            .collect();

        if others.len() >= MAX_MEMBERS {
            return error("room_full", "This room is full.", 409);
        }

        let WebSocketPair { client, server } = WebSocketPair::new()?;
        let member = Member::new(random_hex(MEMBER_BYTES));
        self.state.accept_web_socket(&server);
        server.serialize_attachment(&member)?;
        server.send(&welcome(&member.id, &others))?;
        self.tell_others(
            &member.id,
            &json!({ "event": "joined", "member": member.id }),
        );

        Response::from_websocket(client)
    }

    async fn websocket_message(
        &self,
        socket: WebSocket,
        message: WebSocketIncomingMessage,
    ) -> Result<()> {
        let WebSocketIncomingMessage::String(data) = message else {
            return socket.close(Some(POLICY), Some("Only text"));
        };

        if data.len() > MAX_MESSAGE_BYTES {
            return socket.close(Some(TOO_BIG), Some("Too large"));
        }

        let Some(mut member) = member_of(&socket) else {
            return socket.close(Some(POLICY), Some("Unknown member"));
        };

        if !member.may_send(Date::now().as_millis()) {
            return socket.close(Some(POLICY), Some("Too many messages"));
        }

        socket.serialize_attachment(&member)?;
        self.tell_others(&member.id, &passed_on(&member.id, &data));

        Ok(())
    }

    async fn websocket_close(
        &self,
        socket: WebSocket,
        code: usize,
        reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        self.left(&socket);
        let _ = socket.close(u16::try_from(code).ok(), Some(reason));

        Ok(())
    }

    async fn websocket_error(&self, socket: WebSocket, _error: worker::Error) -> Result<()> {
        self.left(&socket);

        Ok(())
    }
}

fn member_of(socket: &WebSocket) -> Option<Member> {
    socket.deserialize_attachment().ok().flatten()
}

impl Room {
    fn tell_others(&self, sender: &str, event: &Value) {
        for socket in self.state.get_websockets() {
            if member_of(&socket).is_some_and(|member| member.id != sender) {
                let _ = socket.send(event);
            }
        }
    }

    fn left(&self, socket: &WebSocket) {
        if let Some(member) = member_of(socket) {
            self.tell_others(&member.id, &json!({ "event": "left", "member": member.id }));
        }
    }
}

fn wants_socket(request: &Request) -> Result<bool> {
    Ok(request
        .headers()
        .get("upgrade")?
        .is_some_and(|upgrade| upgrade.eq_ignore_ascii_case("websocket")))
}

async fn join(request: Request, context: RouteContext<()>) -> Result<Response> {
    let address = request
        .headers()
        .get("cf-connecting-ip")?
        .unwrap_or_default();
    let within_limit = context
        .env
        .rate_limiter(LIMITER)?
        .limit(format!("room:{address}"))
        .await?
        .success;

    if !within_limit {
        return error("rate_limited", "Too many rooms joined.", 429);
    }

    if !wants_socket(&request)? {
        return error("invalid_request", "Rooms speak WebSocket.", 426);
    }

    let Some(room) = context.param("room").filter(|room| valid_room(room)) else {
        return error("invalid_room", "That is not a room.", 400);
    };

    let headers = Headers::new();
    headers.set("upgrade", "websocket")?;
    let bare = Request::new_with_init("https://room/", RequestInit::new().with_headers(headers))?;

    context
        .env
        .durable_object(BINDING)?
        .id_from_name(room)?
        .get_stub()?
        .fetch_with_request(bare)
        .await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.get_async(ROUTE, join)
}

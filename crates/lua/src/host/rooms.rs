use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use astral_base::base64::{decode_base64, encode_base64};
use astral_base::crypto::hex;
use astral_pluto_vm::marks;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde_json::{Value, json};

use super::api::Outcome;
use super::crypto::{hmac_sha256_bytes, random};
use super::sockets::{self, Outgoing};
use crate::api as lua;
use crate::handle::Lua;
use crate::plugins::capability::Capability;
use crate::support::translations::{tr, tr_with};

const SERVER: &str = "wss://api.astral.llc/v1/rooms/";
const INVITE: &str = "astral-room:";
const KEY_BYTES: usize = 32;
const ROOM_BYTES: usize = 16;
const NONCE_BYTES: usize = 24;
const HEX_DIGITS: usize = 2;
const MAX_NAME: usize = 64;
const MAX_ROOMS: usize = 2;
pub const MAX_MESSAGE: usize = 8 << 10;
const MESSAGES_PER_WINDOW: u32 = 80;
const WINDOW: Duration = Duration::from_secs(10);
const FIRST_SHEET: u64 = 1 << 59;
const LAST_SHEET: u64 = FIRST_SHEET + u32::MAX as u64;
const ALLOW: &str = "room.allow";
const DENY: &str = "room.deny";
const FULL: &str = "409";
const MOST_JOINED: usize = 64;

/// What a room's invite carries: whoever has the key can join and read along, astral's server cannot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key([u8; KEY_BYTES]);

/// The name the server knows a room by, and the key its messages are sealed with.
pub struct Seal {
    pub room: String,
    cipher: XChaCha20Poly1305,
}

impl Key {
    pub fn new() -> Result<Self, String> {
        let bytes = random(KEY_BYTES)?;
        bytes
            .try_into()
            .map(Self)
            .map_err(|_| "no system randomness".to_owned())
    }

    pub fn invite(&self) -> String {
        format!("{INVITE}{}", hex(&self.0))
    }

    pub fn from_invite(invite: &str) -> Option<Self> {
        let digits = invite.trim().strip_prefix(INVITE)?;

        if digits.len() != KEY_BYTES * HEX_DIGITS || !digits.is_ascii() {
            return None;
        }

        let mut key = [0; KEY_BYTES];

        for (index, byte) in key.iter_mut().enumerate() {
            let digit = digits.get(index * HEX_DIGITS..(index + 1) * HEX_DIGITS)?;
            *byte = u8::from_str_radix(digit, 16).ok()?;
        }

        Some(Self(key))
    }

    /// The room `name` of one plugin, which another plugin cannot enter with the same invite.
    pub fn seal(&self, plugin: &str, name: &str) -> Seal {
        let derive = |purpose: &str| {
            hmac_sha256_bytes(&self.0, format!("{purpose}\0{plugin}\0{name}").as_bytes())
        };

        Seal {
            room: hex(&derive("astral-room")[..ROOM_BYTES]),
            cipher: XChaCha20Poly1305::new(&derive("astral-seal").into()),
        }
    }
}

impl Seal {
    /// Names the sender inside the seal, so the server cannot pass a message off as someone else's.
    fn bound(&self, sender: &str) -> String {
        format!("{}\0{sender}", self.room)
    }

    pub fn close(&self, sender: &str, text: &[u8]) -> Option<String> {
        let nonce = random(NONCE_BYTES).ok()?;
        let sealed = self
            .cipher
            .encrypt(
                &XNonce::try_from(nonce.as_slice()).ok()?,
                Payload {
                    msg: text,
                    aad: self.bound(sender).as_bytes(),
                },
            )
            .ok()?;

        Some(encode_base64(&[nonce, sealed].concat()))
    }

    pub fn open(&self, sender: &str, sealed: &str) -> Option<String> {
        let bytes = decode_base64(sealed)?;
        let (nonce, sealed) = bytes.split_at_checked(NONCE_BYTES)?;
        let text = self
            .cipher
            .decrypt(
                &XNonce::try_from(nonce).ok()?,
                Payload {
                    msg: sealed,
                    aad: self.bound(sender).as_bytes(),
                },
            )
            .ok()?;

        String::from_utf8(text).ok()
    }
}

struct Room {
    request: u64,
    plugin: String,
    name: String,
    key: Key,
    seal: Seal,
    sheet: Option<u64>,
    me: String,
    members: Vec<String>,
    window: Option<(Instant, u32)>,
}

/// A room as the user sees it on the plugin's page.
pub struct Listed {
    pub request: u64,
    pub name: String,
    pub members: usize,
}

#[derive(Default)]
struct Rooms {
    asked: u64,
    open: Vec<Room>,
}

static ROOMS: Mutex<Rooms> = Mutex::new(Rooms {
    asked: 0,
    open: Vec::new(),
});

fn rooms() -> MutexGuard<'static, Rooms> {
    ROOMS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn take(wanted: impl Fn(&Room) -> bool) -> Option<Room> {
    let mut rooms = rooms();
    let position = rooms.open.iter().position(wanted)?;

    Some(rooms.open.swap_remove(position))
}

pub(super) fn joined_key(plugin: &str) -> String {
    format!("{plugin}.joined-rooms")
}

/// The rooms the user agreed to join, newest last, by the name the server knows them by.
fn joined(plugin: &str) -> Vec<String> {
    super::stored(&joined_key(plugin))
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn remember(plugin: &str, room: &str, is_joined: bool) {
    let _held = super::lock();
    let mut rooms = joined(plugin);
    rooms.retain(|known| known != room);

    if is_joined {
        rooms.push(room.to_owned());
    }

    let extra = rooms.len().saturating_sub(MOST_JOINED);
    rooms.drain(..extra);
    super::store(&joined_key(plugin), json!(rooms));
}

fn closed(reason: &str) -> Value {
    json!({ "event": "close", "reason": reason })
}

impl Room {
    fn may_send(&mut self, now: Instant) -> bool {
        let (started, sent) = self
            .window
            .filter(|(started, _)| now.duration_since(*started) < WINDOW)
            .unwrap_or((now, 0));
        self.window = Some((started, sent + 1));

        sent < MESSAGES_PER_WINDOW
    }

    fn text(event: &Value, field: &str) -> String {
        event[field].as_str().unwrap_or_default().to_owned()
    }

    /// Turns what the server said into the event the plugin gets, if it gets one.
    fn heard(&mut self, event: &Value) -> Option<Value> {
        match event["event"].as_str()? {
            "welcome" => {
                self.me = Self::text(event, "me");
                self.members = event["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|member| member.as_str().map(str::to_owned))
                    .chain([self.me.clone()])
                    .collect();

                Some(json!({
                    "event": "open",
                    "invite": self.key.invite(),
                    "me": self.me,
                    "members": self.members,
                }))
            }
            "joined" => {
                let member = Self::text(event, "member");
                self.members.push(member.clone());
                Some(json!({ "event": "joined", "member": member }))
            }
            "left" => {
                let member = Self::text(event, "member");
                self.members.retain(|known| *known != member);
                Some(json!({ "event": "left", "member": member }))
            }
            "message" => {
                let from = Self::text(event, "from");
                let data = self.seal.open(&from, event["data"].as_str()?)?;
                Some(json!({ "event": "message", "from": from, "data": data }))
            }
            _ => None,
        }
    }
}

/// What a room's socket event means to its plugin, or the event itself when it is no room's.
pub(super) enum Heard {
    NoRoom,
    Nothing,
    Tell(Value),
}

pub(super) fn heard(request: u64, event: &Value, finished: bool) -> Heard {
    if finished {
        return take(|room| room.request == request).map_or(Heard::NoRoom, |_| {
            let is_full = event["event"] == "error"
                && event["data"]
                    .as_str()
                    .is_some_and(|error| error.contains(FULL));

            let reason = match event["event"].as_str() {
                _ if is_full => "full",
                Some("error") => "unavailable",
                _ => "closed",
            };

            Heard::Tell(closed(reason))
        });
    }

    let mut rooms = rooms();

    let Some(room) = rooms.open.iter_mut().find(|room| room.request == request) else {
        return Heard::NoRoom;
    };

    event["data"]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|event| room.heard(&event))
        .map_or(Heard::Nothing, Heard::Tell)
}

fn spec(plugin: &str, name: &str, is_new: bool) -> Value {
    let names = [("plugin", plugin.to_owned()), ("name", name.to_owned())];
    let line = |text: String| json!({ "type": "text", "text": text, "align": "center" });

    let title = if is_new {
        "ASTRAL_ROOM_OPEN_TITLE"
    } else {
        "ASTRAL_ROOM_JOIN_TITLE"
    };

    json!({
        "compact": true,
        "title": tr_with(title, &names),
        "items": [
            line(tr_with("ASTRAL_ROOM_SHARES", &names)),
            line(tr("ASTRAL_ROOM_MEMBERS_NOTE").to_owned()),
            { "type": "text", "text": tr("ASTRAL_ROOM_SERVER_NOTE"), "color": "muted", "align": "center" },
        ],
        "footer": [{
            "type": "buttons",
            "direction": "column",
            "buttons": [
                { "label": tr("ASTRAL_ROOM_ALLOW"), "action": ALLOW, "style": "primary" },
                { "label": tr("ASTRAL_PERMISSION_DENY"), "action": DENY },
            ],
        }],
    })
}

fn ask(request: u64, spec: &Value) {
    let sheet = {
        let mut rooms = rooms();
        let sheet = FIRST_SHEET + rooms.asked % u64::from(u32::MAX);
        rooms.asked += 1;

        let Some(room) = rooms.open.iter_mut().find(|room| room.request == request) else {
            return;
        };

        room.sheet = Some(sheet);
        sheet
    };

    if !super::platform_flag(super::platform_call::Call::OpenSheet { sheet, spec }) {
        give_up(request, "unavailable");
    }
}

fn give_up(request: u64, reason: &str) {
    if take(|room| room.request == request).is_some() {
        super::socket_event(request, &closed(reason), true);
    }
}

fn enter(request: u64) {
    let found = {
        let mut rooms = rooms();
        rooms
            .open
            .iter_mut()
            .find(|room| room.request == request)
            .map(|room| (room.plugin.clone(), format!("{SERVER}{}", room.seal.room)))
    };

    if let Some((plugin, url)) = found
        && sockets::open_own(request, plugin, url).is_err()
    {
        give_up(request, "unavailable");
    }
}

pub(super) fn sheet_event(sheet: u64, action: &str, was_closed: bool) -> bool {
    if !(FIRST_SHEET..=LAST_SHEET).contains(&sheet) {
        return false;
    }

    if !was_closed && !matches!(action, ALLOW | DENY) {
        return true;
    }

    let answered = rooms()
        .open
        .iter_mut()
        .find(|room| room.sheet == Some(sheet))
        .map(|room| {
            room.sheet = None;
            (room.request, room.plugin.clone(), room.seal.room.clone())
        });

    let Some((request, plugin, room)) = answered else {
        return true;
    };

    if !was_closed {
        super::platform(super::platform_call::Call::CloseSheet { sheet });
    }

    let allowed = !was_closed && action == ALLOW;

    crate::support::executor::spawn(move || {
        if allowed {
            remember(&plugin, &room, true);
            enter(request);
        } else {
            give_up(request, "declined");
        }
    });

    true
}

/// Drops a room whose question is still open, and says whether there was one.
pub(super) fn forget(request: u64) -> bool {
    let Some(sheet) = take(|room| room.request == request).and_then(|room| room.sheet) else {
        return false;
    };

    super::platform(super::platform_call::Call::CloseSheet { sheet });
    true
}

pub(super) fn reset() {
    rooms().open.clear();
}

pub fn listed(plugin: &str) -> Vec<Listed> {
    rooms()
        .open
        .iter()
        .filter(|room| room.plugin == plugin && !room.members.is_empty())
        .map(|room| Listed {
            request: room.request,
            name: room.name.clone(),
            members: room.members.len(),
        })
        .collect()
}

/// Leaves a room for the user, who is asked again before the plugin can go back.
pub fn leave_for_good(request: u64) -> bool {
    let left = rooms()
        .open
        .iter()
        .find(|room| room.request == request)
        .map(|room| (room.plugin.clone(), room.seal.room.clone()));

    if let Some((plugin, room)) = left {
        remember(&plugin, &room, false);
    }

    leave_room(request)
}

pub fn leave_room(request: u64) -> bool {
    let waits = rooms()
        .open
        .iter()
        .any(|room| room.request == request && room.sheet.is_some());

    if waits {
        forget(request);
        crate::support::executor::spawn(move || {
            super::socket_event(request, &closed("left"), true);
        });
        return true;
    }

    sockets::close(request)
}

fn own(lua: &mut Lua) -> Result<Option<u64>, String> {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let plugin = super::identifier_of(lua);

    Ok(rooms()
        .open
        .iter()
        .any(|room| room.request == request && room.plugin == plugin)
        .then_some(request))
}

pub fn join(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Rooms)?;
    let name = lua.check_text(1)?;
    lua.check_type(2, lua::Type::Function)?;

    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(format!(
            "astral.room.join: a name has 1 to {MAX_NAME} characters"
        ));
    }

    let invite = lua.text(3);
    let is_new = invite.is_none();

    let key = match invite {
        Some(invite) => Key::from_invite(&invite)
            .ok_or_else(|| "astral.room.join: that is not an invite".to_owned())?,
        None => Key::new().map_err(|error| format!("astral.room.join: {error}"))?,
    };

    let plugin = super::identifier_of(lua);

    if rooms()
        .open
        .iter()
        .filter(|room| room.plugin == plugin)
        .count()
        >= MAX_ROOMS
    {
        return Err(format!(
            "astral.room.join: at most {MAX_ROOMS} rooms per plugin"
        ));
    }

    let shown = lua
        .plugin()
        .map(|plugin| plugin.package.name.clone())
        .unwrap_or_default();
    let spec = spec(&shown, &name, is_new);
    let request = super::start_callback(lua, 2);
    let seal = key.seal(&plugin, &name);
    let was_joined = joined(&plugin).contains(&seal.room);
    rooms().open.push(Room {
        request,
        plugin,
        name,
        key,
        seal,
        sheet: None,
        me: String::new(),
        members: Vec::new(),
        window: None,
    });
    crate::support::executor::spawn(move || {
        if was_joined {
            enter(request);
        } else {
            ask(request, &spec);
        }
    });
    lua.push_integer(request as i64);

    Ok(1)
}

pub fn send(lua: &mut Lua) -> Outcome {
    let request = own(lua)?;
    let text = lua.check_bytes(2)?;

    if text.len() > MAX_MESSAGE {
        return Err("astral.room.send: messages are at most 8 KB".into());
    }

    if std::str::from_utf8(text).is_err() {
        return Err("astral.room.send: messages are text".into());
    }

    if !marks::current().is_empty() {
        return Err(
            "astral.room.send: text from messages or the account cannot go into a room".into(),
        );
    }

    let sealed = request.and_then(|request| {
        let mut rooms = rooms();
        let room = rooms
            .open
            .iter_mut()
            .find(|room| room.request == request && !room.me.is_empty())?;

        if !room.may_send(Instant::now()) {
            return None;
        }

        Some((request, room.seal.close(&room.me, text)?))
    });
    let sent = sealed.is_some_and(|(request, data)| sockets::queue(request, Outgoing::Text(data)));
    lua.push_bool(sent);

    Ok(1)
}

pub fn members(lua: &mut Lua) -> Outcome {
    let request = own(lua)?;
    let members: Vec<String> = rooms()
        .open
        .iter()
        .find(|room| Some(room.request) == request)
        .map(|room| room.members.clone())
        .unwrap_or_default();

    if !lua.push_json_protected(&json!(members), 0) {
        return Err("astral.room.members: could not build the list".into());
    }

    Ok(1)
}

pub fn leave(lua: &mut Lua) -> Outcome {
    let left = own(lua)?.is_some_and(leave_room);
    lua.push_bool(left);

    Ok(1)
}

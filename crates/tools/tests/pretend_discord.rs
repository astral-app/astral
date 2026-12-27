use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;

use astral_tools::pretend_discord::{Pretend, listen};
use serde_json::{Value, json};
use tungstenite::Message;

fn started() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let pretend = Arc::new(Pretend::new("").unwrap());
    std::thread::spawn(move || listen(&pretend, &listener));
    port
}

fn asked(port: u16, host: &str, method: &str, path: &str, body: &Value) -> (u16, Value) {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let body = body.to_string();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: local\r\nX-Pretend-Host: {host}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    let (head, body) = reply.split_once("\r\n\r\n").unwrap();
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(body).unwrap_or_default())
}

struct Live {
    socket: tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    unpacked: Option<zstd::stream::write::Decoder<'static, Vec<u8>>>,
}

impl Live {
    fn open(port: u16, compressed: bool) -> Live {
        let compression = if compressed {
            "&compress=zstd-stream"
        } else {
            ""
        };
        let address = format!("ws://127.0.0.1:{port}/gateway?v=9&encoding=json{compression}");
        let (socket, _) = tungstenite::connect(address).unwrap();
        let unpacked = compressed.then(|| zstd::stream::write::Decoder::new(Vec::new()).unwrap());
        let mut live = Live { socket, unpacked };
        assert_eq!(live.next()["op"], 10);
        live.say(&json!({ "op": 2, "d": { "token": "pretend" } }));
        live
    }

    fn say(&mut self, frame: &Value) {
        self.socket.send(Message::text(frame.to_string())).unwrap();
    }

    fn next(&mut self) -> Value {
        match self.socket.read().unwrap() {
            Message::Text(text) => serde_json::from_str(&text).unwrap(),
            Message::Binary(packed) => {
                let stream = self.unpacked.as_mut().unwrap();
                stream.write_all(&packed).unwrap();
                stream.flush().unwrap();
                serde_json::from_slice(&std::mem::take(stream.get_mut())).unwrap()
            }
            other => panic!("{other:?}"),
        }
    }

    fn until(&mut self, kind: &str) -> Value {
        loop {
            let event = self.next();

            if event["t"] == kind {
                return event["d"].clone();
            }
        }
    }
}

fn hears_a_message(compressed: bool) {
    let port = started();
    let mut live = Live::open(port, compressed);
    let ready = live.until("READY");
    let guild = &ready["guilds"][0];
    let channel = guild["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|channel| channel["type"] == 0)
        .unwrap();
    let friend = &ready["users"][0]["id"];
    live.until("READY_SUPPLEMENTAL");

    let (status, _) = asked(
        port,
        "discord.com",
        "POST",
        "/pretend/act",
        &json!({
            "user": friend, "guild": guild["id"], "channel": channel["id"],
            "act": { "kind": "message", "content": "hello from nowhere", "reply": "" },
        }),
    );
    assert_eq!(status, 200);
    let message = live.until("MESSAGE_CREATE");
    assert_eq!(message["content"], "hello from nowhere");

    let path = format!(
        "/api/v9/channels/{}/messages?limit=1",
        channel["id"].as_str().unwrap()
    );
    let (_, kept) = asked(port, "discord.com", "GET", &path, &Value::Null);
    assert_eq!(kept[0]["id"], message["id"]);

    live.say(&json!({ "op": 1, "d": 1 }));
    assert_eq!(live.next()["op"], 11);
}

#[test]
fn a_client_connects_and_hears_a_message() {
    hears_a_message(false);
}

#[test]
fn a_client_that_wants_compression_hears_the_same() {
    hears_a_message(true);
}

#[test]
fn any_password_signs_in_and_nothing_else_is_answered_for_other_hosts() {
    let port = started();
    let login = json!({ "login": "a@example.com", "password": "anything" });
    let (_, signed) = asked(port, "discord.com", "POST", "/api/v9/auth/login", &login);
    assert_eq!(signed["user_id"], "80351110224678912");

    let (status, _) = asked(
        port,
        "cdn.discordapp.com",
        "GET",
        "/avatars/1.png",
        &Value::Null,
    );
    assert_eq!(status, 404);
    let (status, _) = asked(port, "discord.com", "GET", "/api/v9/made/up", &Value::Null);
    assert_eq!(status, 404);
    let (_, missing) = asked(port, "discord.com", "GET", "/pretend/missing", &Value::Null);
    assert_eq!(
        missing,
        json!(["GET /made/up", "GET cdn.discordapp.com/avatars/1.png"])
    );
}

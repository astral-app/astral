use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wtransport::tls::Sha256Digest;
use wtransport::{ClientConfig, Endpoint};

use astral_devices::bridge_stream::{Device, Stream, logs_since, new_entries, push_reply, start};

#[test]
fn only_the_logs_route_streams() {
    assert_eq!(logs_since("/logs?since=42"), Some(42));
    assert_eq!(logs_since("/logs"), Some(0));
    assert_eq!(logs_since("/push"), None);
}

#[test]
fn entries_already_sent_are_dropped() {
    let reply = json!([{"id": 3, "message": "old"}, {"id": 5, "message": "new"}]).to_string();
    let (entries, latest) = new_entries(&reply, 3);

    assert_eq!(entries, [json!({"id": 5, "message": "new"})]);
    assert_eq!(latest, 5);
    assert_eq!(new_entries("not json", 7), (Vec::new(), 7));
}

#[test]
fn a_studio_session_receives_new_log_lines_without_polling() {
    let calls = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&calls);
    let stream = started(Device {
        logs: Arc::new(move |since| {
            counted.fetch_add(1, Ordering::Relaxed);
            Ok(json!([{"id": since + 1, "message": format!("line {}", since + 1)}]).to_string())
        }),
        push: Arc::new(|_| Err("unused".into())),
    });

    let lines = runtime().block_on(async {
        let connection = connected(&stream, "/logs?since=10").await;
        let mut incoming = connection.accept_uni().await.expect("stream");
        let mut received = String::new();
        let mut buffer = [0; 4096];

        while received.lines().count() < 2 {
            let read = incoming
                .read(&mut buffer)
                .await
                .expect("read")
                .expect("open");
            received.push_str(&String::from_utf8_lossy(&buffer[..read]));
        }

        received
    });

    let batches: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    assert_eq!(batches[0][0]["id"], 11);
    assert_eq!(batches[1][0]["id"], 12);
    assert!(calls.load(Ordering::Relaxed) >= 2);
}

fn started(device: Device) -> Stream {
    start(SocketAddr::from(([127, 0, 0, 1], 0)), device).expect("stream")
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

async fn connected(stream: &Stream, path: &str) -> wtransport::Connection {
    let hash: [u8; 32] = STANDARD
        .decode(&stream.certificate_hash)
        .expect("base64")
        .try_into()
        .expect("sha-256");
    let config = ClientConfig::builder()
        .with_bind_default()
        .with_server_certificate_hashes([Sha256Digest::new(hash)])
        .build();

    Endpoint::client(config)
        .expect("client")
        .connect(format!("{}{path}", stream.url))
        .await
        .expect("connect")
}

#[test]
fn push_replies_say_whether_the_device_took_it() {
    assert_eq!(
        push_reply(Ok("{}".into())),
        json!({"ok": true, "reply": "{}"}).to_string()
    );
    assert_eq!(
        push_reply(Err("no".into())),
        json!({"ok": false, "error": "no"}).to_string()
    );
}

#[test]
fn a_studio_session_pushes_each_edit_on_its_own_stream() {
    let stream = started(Device {
        logs: Arc::new(|_| Ok("[]".into())),
        push: Arc::new(|body| {
            let parsed: Value = serde_json::from_slice(body).map_err(|error| error.to_string())?;
            Ok(format!(
                "loaded {}",
                parsed["main"].as_str().unwrap_or_default()
            ))
        }),
    });

    let replies = runtime().block_on(async {
        let connection = connected(&stream, "/dev").await;
        let mut replies = Vec::new();

        for main in ["print(1)", "print(2)"] {
            let (mut send, mut receive) = connection
                .open_bi()
                .await
                .expect("open")
                .await
                .expect("stream");
            send.write_all(json!({"main": main}).to_string().as_bytes())
                .await
                .expect("write");
            send.finish().await.expect("finish");
            let mut reply = Vec::new();
            let mut buffer = [0; 1024];

            while let Some(read) = receive.read(&mut buffer).await.expect("read") {
                reply.extend_from_slice(&buffer[..read]);
            }

            replies.push(serde_json::from_slice::<Value>(&reply).expect("json"));
        }

        replies
    });

    assert_eq!(replies[0], json!({"ok": true, "reply": "loaded print(1)"}));
    assert_eq!(replies[1], json!({"ok": true, "reply": "loaded print(2)"}));
}

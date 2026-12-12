use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wtransport::tls::Sha256Digest;
use wtransport::{ClientConfig, Endpoint};

use astral_devices::bridge_stream::{logs_since, new_entries, start};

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
    let stream = start(
        SocketAddr::from(([127, 0, 0, 1], 0)),
        Arc::new(move |since| {
            counted.fetch_add(1, Ordering::Relaxed);
            Ok(json!([{"id": since + 1, "message": format!("line {}", since + 1)}]).to_string())
        }),
    )
    .expect("stream");
    let hash: [u8; 32] = STANDARD
        .decode(&stream.certificate_hash)
        .expect("base64")
        .try_into()
        .expect("sha-256");

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let lines = runtime.block_on(async {
        let config = ClientConfig::builder()
            .with_bind_default()
            .with_server_certificate_hashes([Sha256Digest::new(hash)])
            .build();
        let connection = Endpoint::client(config)
            .expect("client")
            .connect(format!("{}/logs?since=10", stream.url))
            .await
            .expect("connect");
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

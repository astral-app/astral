use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use wtransport::tls::self_signed::SelfSignedIdentityBuilder;
use wtransport::{Endpoint, ServerConfig};

pub const STREAM_PORT: u16 = 9326;
const VALIDITY_DAYS: u32 = 13;
const DEVICE_POLL: Duration = Duration::from_millis(250);
const LOGS_PATH: &str = "/logs";
const DEV_PATH: &str = "/dev";
const MAX_PUSH_BYTES: usize = 8 * 1024 * 1024;

pub type FetchLogs = dyn Fn(u64) -> Result<String, String> + Send + Sync;
pub type Push = dyn Fn(&[u8]) -> Result<String, String> + Send + Sync;

#[derive(Clone)]
pub struct Device {
    pub logs: Arc<FetchLogs>,
    pub push: Arc<Push>,
}

enum Route {
    Logs(u64),
    Dev,
}

fn route(path: &str) -> Option<Route> {
    if path.split('?').next() == Some(DEV_PATH) {
        return Some(Route::Dev);
    }

    logs_since(path).map(Route::Logs)
}

pub fn push_reply(outcome: Result<String, String>) -> String {
    match outcome {
        Ok(reply) => serde_json::json!({ "ok": true, "reply": reply }),
        Err(error) => serde_json::json!({ "ok": false, "error": error }),
    }
    .to_string()
}

#[derive(Clone, Debug)]
pub struct Stream {
    pub url: String,
    pub certificate_hash: String,
}

static STREAM: OnceLock<Stream> = OnceLock::new();

pub fn info() -> Option<&'static Stream> {
    STREAM.get()
}

pub fn logs_since(path: &str) -> Option<u64> {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));

    if route != LOGS_PATH {
        return None;
    }

    Some(
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix("since="))
            .and_then(|since| since.parse().ok())
            .unwrap_or(0),
    )
}

pub fn new_entries(reply: &str, since: u64) -> (Vec<Value>, u64) {
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(reply) else {
        return (Vec::new(), since);
    };

    let fresh: Vec<Value> = entries
        .into_iter()
        .filter(|entry| entry.get("id").and_then(Value::as_u64).unwrap_or(0) > since)
        .collect();
    let latest = fresh
        .iter()
        .filter_map(|entry| entry.get("id").and_then(Value::as_u64))
        .max()
        .unwrap_or(since);

    (fresh, latest)
}

pub fn start(address: SocketAddr, device: Device) -> Result<Stream, String> {
    let identity = SelfSignedIdentityBuilder::new()
        .subject_alt_names(["localhost", "127.0.0.1"])
        .from_now_utc()
        .validity_days(VALIDITY_DAYS)
        .build()
        .map_err(|error| error.to_string())?;
    let hash = identity.certificate_chain().as_slice()[0].hash();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let config = ServerConfig::builder()
        .with_bind_address(address)
        .with_identity(identity)
        .keep_alive_interval(Some(Duration::from_secs(3)))
        .build();
    let endpoint = runtime
        .block_on(async { Endpoint::server(config) })
        .map_err(|error| format!("{address}: {error}"))?;
    let port = endpoint
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();

    std::thread::spawn(move || runtime.block_on(accept_sessions(endpoint, device)));

    Ok(Stream {
        url: format!("https://127.0.0.1:{port}"),
        certificate_hash: STANDARD.encode(hash.as_ref()),
    })
}

pub fn serve(device: Device) {
    let address = SocketAddr::from(([127, 0, 0, 1], STREAM_PORT));

    match start(address, device) {
        Ok(stream) => {
            let _ = STREAM.set(stream);
        }
        Err(error) => eprintln!("WebTransport is off, the studio polls instead: {error}"),
    }
}

async fn accept_sessions(
    endpoint: Endpoint<wtransport::endpoint::endpoint_side::Server>,
    device: Device,
) {
    loop {
        let incoming = endpoint.accept().await;
        let device = device.clone();

        tokio::spawn(async move {
            let Ok(request) = incoming.await else {
                return;
            };

            if !request
                .origin()
                .is_none_or(crate::dev_bridge::allowed_origin)
            {
                request.forbidden().await;
                return;
            }

            let Some(route) = route(request.path()) else {
                request.not_found().await;
                return;
            };

            let Ok(connection) = request.accept().await else {
                return;
            };

            match route {
                Route::Logs(since) => stream_logs(connection, device.logs, since).await,
                Route::Dev => take_pushes(connection, device.push).await,
            }
        });
    }
}

async fn stream_logs(connection: wtransport::Connection, fetch: Arc<FetchLogs>, mut since: u64) {
    let Ok(opening) = connection.open_uni().await else {
        return;
    };

    let Ok(mut stream) = opening.await else {
        return;
    };

    loop {
        let poll = Arc::clone(&fetch);
        let reply = tokio::task::spawn_blocking(move || poll(since)).await;

        if let Ok(Ok(reply)) = reply {
            let (entries, latest) = new_entries(&reply, since);
            since = latest;

            if !entries.is_empty() {
                let line = format!("{}\n", Value::Array(entries));

                if stream.write_all(line.as_bytes()).await.is_err() {
                    return;
                }
            }
        }

        tokio::select! {
            _ = connection.closed() => return,
            () = tokio::time::sleep(DEVICE_POLL) => {}
        }
    }
}

async fn take_pushes(connection: wtransport::Connection, push: Arc<Push>) {
    loop {
        let (mut send, mut receive) = tokio::select! {
            _ = connection.closed() => return,
            opened = connection.accept_bi() => match opened {
                Ok(pair) => pair,
                Err(_) => return,
            },
        };
        let mut body = Vec::new();
        let mut buffer = [0; 16 * 1024];

        let outcome = loop {
            match receive.read(&mut buffer).await {
                Ok(Some(read)) if body.len() + read <= MAX_PUSH_BYTES => {
                    body.extend_from_slice(&buffer[..read]);
                }
                Ok(Some(_)) => break Err("the push is larger than 8 MB".to_owned()),
                Ok(None) => {
                    let push = Arc::clone(&push);
                    break tokio::task::spawn_blocking(move || push(&body))
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                }
                Err(error) => break Err(error.to_string()),
            }
        };

        if send
            .write_all(push_reply(outcome).as_bytes())
            .await
            .is_err()
        {
            return;
        }

        let _ = send.finish().await;
    }
}

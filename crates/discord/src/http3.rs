use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bytes::{Buf, Bytes};
use h3::client::SendRequest;
use h3_quinn::OpenStreams;

const HTTPS_PORT: u16 = 443;
const DEFAULT_MAX_AGE: u64 = 86400;
const MAX_ADVERTISED_AGE: u64 = 7 * 86400;
const BROKEN_FOR: Duration = Duration::from_secs(300);
const CONNECT_LIMIT: Duration = Duration::from_secs(3);
const MAX_HOSTS: usize = 256;

type Sender = SendRequest<OpenStreams, Bytes>;
type Hosts = Mutex<Option<HashMap<String, Instant>>>;

static ADVERTISED: Hosts = Mutex::new(None);
static BROKEN: Hosts = Mutex::new(None);
static CONNECTIONS: Mutex<Option<HashMap<String, Sender>>> = Mutex::new(None);

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub too_large: bool,
}

fn with_hosts<T>(hosts: &Hosts, work: impl FnOnce(&mut HashMap<String, Instant>) -> T) -> T {
    let mut guard = hosts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = guard.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    map.retain(|_, until| *until > now);

    work(map)
}

fn connections<T>(work: impl FnOnce(&mut HashMap<String, Sender>) -> T) -> T {
    let mut guard = CONNECTIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    work(guard.get_or_insert_with(HashMap::new))
}

fn parameter<'a>(entry: &'a str, name: &str) -> Option<&'a str> {
    entry.split(';').skip(1).find_map(|parameter| {
        let (key, value) = parameter.split_once('=')?;
        (key.trim() == name).then(|| value.trim().trim_matches('"'))
    })
}

pub fn advertised_age(alt_svc: &str) -> Option<u64> {
    alt_svc.split(',').find_map(|entry| {
        let (protocol, authority) = entry.split(';').next()?.split_once('=')?;
        let authority = authority.trim().trim_matches('"');

        if protocol.trim() != "h3" || authority != format!(":{HTTPS_PORT}") {
            return None;
        }

        let age = parameter(entry, "ma")
            .and_then(|age| age.parse::<u64>().ok())
            .unwrap_or(DEFAULT_MAX_AGE);

        (age > 0).then_some(age.min(MAX_ADVERTISED_AGE))
    })
}

pub fn remember(host: &str, alt_svc: &str) {
    if alt_svc.trim() == "clear" {
        with_hosts(&ADVERTISED, |hosts| hosts.remove(host));
        return;
    }

    let Some(age) = advertised_age(alt_svc) else {
        return;
    };

    with_hosts(&ADVERTISED, |hosts| {
        if hosts.len() < MAX_HOSTS || hosts.contains_key(host) {
            hosts.insert(host.to_owned(), Instant::now() + Duration::from_secs(age));
        }
    });
}

pub fn preferred(host: &str) -> bool {
    with_hosts(&ADVERTISED, |hosts| hosts.contains_key(host))
        && !with_hosts(&BROKEN, |hosts| hosts.contains_key(host))
}

fn mark_broken(host: &str) {
    connections(|open| open.remove(host));
    with_hosts(&BROKEN, |hosts| {
        hosts.insert(host.to_owned(), Instant::now() + BROKEN_FOR);
    });
}

fn runtime() -> Option<&'static tokio::runtime::Runtime> {
    static RUNTIME: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();

    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .thread_name("astral-h3")
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
}

#[expect(
    deprecated,
    reason = "ring is the only provider linked; aws-lc-rs would double the TLS code"
)]
fn client_config() -> Option<quinn::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    let quic = quinn::crypto::rustls::QuicClientConfig::try_from(tls).ok()?;

    Some(quinn::ClientConfig::new(Arc::new(quic)))
}

fn endpoint(runtime: &tokio::runtime::Runtime) -> Option<&'static quinn::Endpoint> {
    static ENDPOINT: OnceLock<Option<quinn::Endpoint>> = OnceLock::new();

    ENDPOINT
        .get_or_init(|| {
            let _entered = runtime.enter();
            let bind = SocketAddr::from((std::net::Ipv6Addr::UNSPECIFIED, 0));
            let mut endpoint = quinn::Endpoint::client(bind)
                .or_else(|_| quinn::Endpoint::client(SocketAddr::from(([0, 0, 0, 0], 0))))
                .ok()?;
            endpoint.set_default_client_config(client_config()?);

            Some(endpoint)
        })
        .as_ref()
}

fn address_of(host: &str) -> Result<SocketAddr, String> {
    let system = (host, HTTPS_PORT)
        .to_socket_addrs()
        .ok()
        .into_iter()
        .flatten()
        .find(|address| !crate::resolver::blocked(&address.ip()));

    system
        .or_else(|| {
            crate::resolver::resolve_over_https(host)
                .into_iter()
                .find(|address| !crate::resolver::blocked(address))
                .map(|address: IpAddr| SocketAddr::new(address, HTTPS_PORT))
        })
        .ok_or_else(|| format!("could not resolve {host}"))
}

async fn connect(endpoint: &quinn::Endpoint, host: &str) -> Result<Sender, String> {
    let address = address_of(host)?;
    let connecting = endpoint
        .connect(address, host)
        .map_err(|error| error.to_string())?;
    let connection = tokio::time::timeout(CONNECT_LIMIT, connecting)
        .await
        .map_err(|_| "QUIC handshake timed out".to_owned())?
        .map_err(|error| error.to_string())?;
    let (mut driver, sender) = h3::client::new(h3_quinn::Connection::new(connection))
        .await
        .map_err(|error| error.to_string())?;
    let closed_host = host.to_owned();
    tokio::spawn(async move {
        driver.wait_idle().await;
        connections(|open| open.remove(&closed_host));
    });

    Ok(sender)
}

async fn exchange(
    sender: &mut Sender,
    request: ureq::http::Request<()>,
    body: Vec<u8>,
    limit: u64,
) -> Result<Response, String> {
    let mut stream = sender
        .send_request(request)
        .await
        .map_err(|error| error.to_string())?;

    if !body.is_empty() {
        stream
            .send_data(Bytes::from(body))
            .await
            .map_err(|error| error.to_string())?;
    }

    stream.finish().await.map_err(|error| error.to_string())?;
    let response = stream
        .recv_response()
        .await
        .map_err(|error| error.to_string())?;
    let mut received = Vec::new();
    let mut too_large = false;

    while let Some(mut chunk) = stream
        .recv_data()
        .await
        .map_err(|error| error.to_string())?
    {
        if received.len() + chunk.remaining() > limit as usize {
            too_large = true;
            received.clear();
            break;
        }

        while chunk.has_remaining() {
            let piece = chunk.chunk();
            received.extend_from_slice(piece);
            let length = piece.len();
            chunk.advance(length);
        }
    }

    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                value.to_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();

    Ok(Response {
        status: response.status().as_u16(),
        headers,
        body: received,
        too_large,
    })
}

async fn send_on(
    endpoint: &quinn::Endpoint,
    host: &str,
    request: ureq::http::Request<()>,
    body: Vec<u8>,
    limit: u64,
) -> Result<Response, String> {
    let cached = connections(|open| open.get(host).cloned());
    let mut sender = match cached {
        Some(sender) => sender,
        None => {
            let sender = connect(endpoint, host).await?;
            connections(|open| open.insert(host.to_owned(), sender.clone()));
            sender
        }
    };

    exchange(&mut sender, request, body, limit).await
}

pub fn send(
    request: &ureq::http::Request<Vec<u8>>,
    timeout: Duration,
    limit: u64,
) -> Result<Response, String> {
    let host = request
        .uri()
        .host()
        .ok_or_else(|| "missing host".to_owned())?
        .to_owned();

    if request
        .uri()
        .port_u16()
        .is_some_and(|port| port != HTTPS_PORT)
    {
        return Err("HTTP/3 is only tried on port 443".to_owned());
    }

    let runtime = runtime().ok_or_else(|| "no HTTP/3 runtime".to_owned())?;
    let endpoint = endpoint(runtime).ok_or_else(|| "no QUIC endpoint".to_owned())?;
    let mut head = ureq::http::Request::builder()
        .method(request.method().clone())
        .uri(request.uri().clone());

    for (name, value) in request.headers() {
        head = head.header(name, value);
    }

    let head = head.body(()).map_err(|error| error.to_string())?;
    let body = request.body().clone();
    let outcome = runtime.block_on(async {
        tokio::time::timeout(timeout, send_on(endpoint, &host, head, body, limit))
            .await
            .unwrap_or_else(|_| Err("HTTP/3 request timed out".to_owned()))
    });

    if outcome.is_err() {
        mark_broken(&host);
    }

    outcome
}

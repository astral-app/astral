use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

const DOH_SERVERS: [&str; 3] = [
    "https://1.1.1.1/dns-query",
    "https://8.8.8.8/resolve",
    "https://9.9.9.9:5053/dns-query",
];
const DOH_TIMEOUT: Duration = Duration::from_secs(5);
const RECORD_A: u64 = 1;
const RECORD_AAAA: u64 = 28;
const MINIMUM_TTL: u64 = 60;
const MAXIMUM_TTL: u64 = 3600;
const MAX_ADDRESSES: usize = 16;

type Answers = HashMap<String, (Vec<IpAddr>, Instant)>;

static ANSWERS: Mutex<Option<Answers>> = Mutex::new(None);

#[derive(Debug, Default)]
pub struct FallbackResolver {
    system: DefaultResolver,
}

pub fn blocked(address: &IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            v4.is_unspecified() || v4.is_loopback() || v4.is_private() || v4.is_link_local()
        }
        IpAddr::V6(v6) => {
            v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}

fn doh_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .tls_config(crate::ring_tls::ring_tls())
            .timeout_global(Some(DOH_TIMEOUT))
            .max_redirects(0)
            .user_agent("astral")
            .build()
            .into()
    })
}

pub fn parse_answers(body: &Value) -> Vec<(IpAddr, u64)> {
    body.get("Answer")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|answer| {
            matches!(
                answer.get("type").and_then(Value::as_u64),
                Some(RECORD_A | RECORD_AAAA)
            )
        })
        .filter_map(|answer| {
            let address = answer.get("data")?.as_str()?.parse().ok()?;
            let ttl = answer
                .get("TTL")
                .and_then(Value::as_u64)
                .unwrap_or(MINIMUM_TTL);
            Some((address, ttl.clamp(MINIMUM_TTL, MAXIMUM_TTL)))
        })
        .collect()
}

fn ask(server: &str, host: &str, record: &str) -> Vec<(IpAddr, u64)> {
    doh_agent()
        .get(server)
        .query("name", host)
        .query("type", record)
        .header("accept", "application/dns-json")
        .call()
        .ok()
        .and_then(|mut response| response.body_mut().read_to_string().ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|body| parse_answers(&body))
        .unwrap_or_default()
}

fn remembered(host: &str) -> Option<Vec<IpAddr>> {
    let answers = ANSWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (addresses, expires) = answers.as_ref()?.get(host)?;

    (Instant::now() < *expires).then(|| addresses.clone())
}

fn remember(host: &str, addresses: &[IpAddr], ttl: u64) {
    let mut answers = ANSWERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    answers.get_or_insert_with(HashMap::new).insert(
        host.to_owned(),
        (
            addresses.to_vec(),
            Instant::now() + Duration::from_secs(ttl),
        ),
    );
}

pub fn resolve_over_https(host: &str) -> Vec<IpAddr> {
    if let Some(addresses) = remembered(host) {
        return addresses;
    }

    for server in DOH_SERVERS {
        let answers: Vec<(IpAddr, u64)> = ["A", "AAAA"]
            .into_iter()
            .flat_map(|record| ask(server, host, record))
            .filter(|(address, _)| !blocked(address))
            .collect();

        if let Some(ttl) = answers.iter().map(|(_, ttl)| *ttl).min() {
            let addresses: Vec<IpAddr> = answers.into_iter().map(|(address, _)| address).collect();
            remember(host, &addresses, ttl);
            return addresses;
        }
    }

    Vec::new()
}

fn literal(host: &str) -> bool {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok()
}

fn usable(addresses: &ResolvedSocketAddrs) -> bool {
    addresses.iter().any(|address| !blocked(&address.ip()))
}

impl Resolver for FallbackResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let system = self.system.resolve(uri, config, timeout);
        let host = uri.host().unwrap_or_default();

        if literal(host) || host == "localhost" || system.as_ref().is_ok_and(usable) {
            return system;
        }

        let port = uri
            .port_u16()
            .unwrap_or(if uri.scheme_str() == Some("http") {
                80
            } else {
                443
            });
        let mut result = self.empty();

        for address in resolve_over_https(host).into_iter().take(MAX_ADDRESSES) {
            result.push(SocketAddr::new(address, port));
        }

        if result.is_empty() {
            return system;
        }

        Ok(result)
    }
}

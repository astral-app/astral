use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use super::network::{self, Probe};
use crate::lua::host::http::{self, HttpDecision, HttpRequest, HttpResponse};
use crate::network::gateway_url;
use crate::support::address::{host_of, path_of};

pub const BLOCK: u32 = 1;
pub const MARK_STAFF: u32 = 1 << 1;
pub const INTERCEPT: u32 = 1 << 2;
pub const TRANSFORM_MESSAGE: u32 = 1 << 3;
pub const REWRITE_IMAGE: u32 = 1 << 4;
pub const PLAIN_GATEWAY: u32 = 1 << 5;
pub const EVERY_STAGE: u32 = BLOCK | MARK_STAFF | INTERCEPT | TRANSFORM_MESSAGE | REWRITE_IMAGE;

const PENDING_CAPACITY: usize = 512;
const OK: i64 = 200;
const JSON_TYPE: &str = "json";
const CONTENT_TYPE: &str = "content-type";
const STALE_REQUEST_HEADERS: [&str; 2] = ["content-length", "transfer-encoding"];
const STALE_RESPONSE_HEADERS: [&str; 2] = ["content-length", "content-encoding"];
const GATEWAY_PREFIX: &str = "gateway";
const GATEWAY_SUFFIX: &str = ".discord.gg";

struct Pending {
    request: HttpRequest,
    mark_staff: bool,
    reads_response: bool,
    inspected: u64,
}

static NEXT_EXCHANGE: AtomicU64 = AtomicU64::new(1);
static PENDING: Mutex<BTreeMap<u64, Pending>> = Mutex::new(BTreeMap::new());

fn is_gateway(host: &str) -> bool {
    host.starts_with(GATEWAY_PREFIX) && host.ends_with(GATEWAY_SUFFIX)
}

pub fn plan_flags(method: &str, url: &str, json_body: bool) -> u32 {
    planned(method, url, json_body).0
}

fn planned(method: &str, url: &str, json_body: bool) -> (u32, Option<String>) {
    let (host, path) = (host_of(url), path_of(url));
    let plan = network::plan(&Probe {
        method,
        url,
        host: &host,
        path: &path,
        json_body,
    });

    let flags = [
        (plan.block, BLOCK),
        (plan.mark_staff, MARK_STAFF),
        (plan.intercept, INTERCEPT),
        (plan.transform_message, TRANSFORM_MESSAGE),
        (plan.rewritten_image.is_some(), REWRITE_IMAGE),
        (
            is_gateway(&host)
                && network::wants_uncompressed_gateway()
                && !gateway_url::is_zstd_stream(url),
            PLAIN_GATEWAY,
        ),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(0, |flags, (_, bit)| flags | bit);

    (flags, plan.rewritten_image)
}

fn without_headers(headers: &mut Vec<(String, String)>, names: &[&str]) {
    headers.retain(|(name, _)| !names.iter().any(|stale| name.eq_ignore_ascii_case(stale)));
}

fn has_json_body(request: &HttpRequest) -> bool {
    request.headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case(CONTENT_TYPE) && value.to_ascii_lowercase().contains(JSON_TYPE)
    })
}

fn remember(pending: Pending) -> u64 {
    let id = NEXT_EXCHANGE.fetch_add(1, Ordering::Relaxed);

    let Ok(mut table) = PENDING.lock() else {
        return 0;
    };

    while table.len() >= PENDING_CAPACITY {
        table.pop_first();
    }

    table.insert(id, pending);

    id
}

fn take(exchange: u64) -> Option<Pending> {
    PENDING.lock().ok()?.remove(&exchange)
}

/// What to do with a request. Without an `exchange` nothing reads the answer, so it can go to Discord as it arrives.
pub enum Decision {
    Block,
    Respond(HttpResponse),
    Forward {
        request: Option<HttpRequest>,
        exchange: Option<u64>,
    },
}

/// What is known about a request before addons see it.
struct Sorted {
    flags: u32,
    inspect: bool,
    is_changed: bool,
    sent_to: String,
}

/// Whether addons still have to see the request.
enum Sorting {
    Asks(HttpRequest, Sorted),
    Decided(Decision),
}

/// Shows a request to the addons and waits on this thread while one of them holds it.
pub fn begin_request(request: HttpRequest, stages: u32) -> Decision {
    match sort(request, stages) {
        Sorting::Decided(decision) => decision,
        Sorting::Asks(mut request, sorted) => {
            let decision = super::intercept_http_request(&mut request);
            decide(request, sorted, decision)
        }
    }
}

/// Like `begin_request`, but calls `decided` from a worker after an addon held the request.
pub fn begin_request_then(
    request: HttpRequest,
    stages: u32,
    decided: impl FnOnce(Decision) + Send + 'static,
) {
    match sort(request, stages) {
        Sorting::Decided(decision) => decided(decision),
        Sorting::Asks(request, sorted) => {
            http::intercept_request_then(request, move |request, decision| {
                decided(decide(request, sorted, decision));
            });
        }
    }
}

fn sort(mut request: HttpRequest, stages: u32) -> Sorting {
    if request.path.is_empty() {
        request.path = path_of(&request.url);
    }

    let host = host_of(&request.url);
    let (flags, rewritten_image) = planned(&request.method, &request.url, has_json_body(&request));
    let flags = flags & stages;
    let inspect = super::inspector::recording() && crate::network::policy::is_discord_host(&host);

    if flags & BLOCK != 0 {
        if inspect {
            super::inspector::begin(&request, "blocked");
        }

        super::note_blocked_request();
        return Sorting::Decided(Decision::Block);
    }

    let mut changed = false;
    let sent_to = request.url.clone();

    if flags & REWRITE_IMAGE != 0
        && let Some(url) = rewritten_image
    {
        request.url = url;
        changed = true;
    }

    if flags & TRANSFORM_MESSAGE != 0
        && let Some(body) =
            network::transform_outgoing(&request.method, &host, &request.path, &request.body)
    {
        request.body = body;
        without_headers(&mut request.headers, &STALE_REQUEST_HEADERS);
        changed = true;
    }

    let sorted = Sorted {
        flags,
        inspect,
        is_changed: changed,
        sent_to,
    };

    if flags & INTERCEPT == 0 {
        return Sorting::Decided(decide(request, sorted, HttpDecision::default()));
    }

    if let Some(id) = super::passed_requests::take(&request) {
        request.id = id;
        return Sorting::Decided(decide(request, sorted, HttpDecision::default()));
    }

    Sorting::Asks(request, sorted)
}

fn decide(mut request: HttpRequest, sorted: Sorted, decision: HttpDecision) -> Decision {
    let Sorted {
        flags,
        inspect,
        is_changed,
        sent_to,
    } = sorted;

    if let Some(response) = decision.response {
        if inspect {
            let answered = super::inspector::begin(&request, "answered by a plugin");
            super::inspector::finish(answered, &response);
        }

        return Decision::Respond(response);
    }

    let changed = is_changed || decision.changed;
    http::forget_login_elsewhere(&mut request, &sent_to);
    let forwarded = changed.then(|| request.clone());
    let mark_staff = flags & MARK_STAFF != 0;

    let inspected = if inspect {
        super::inspector::begin(&request, if changed { "changed" } else { "sent" })
    } else {
        0
    };

    let reads_response = flags & INTERCEPT != 0 && http::reads_response(&request);

    let exchange = (mark_staff || reads_response || inspected != 0).then(|| {
        remember(Pending {
            request,
            mark_staff,
            reads_response,
            inspected,
        })
    });

    Decision::Forward {
        request: forwarded,
        exchange,
    }
}

pub fn finish_response(exchange: u64, mut response: HttpResponse) -> Option<HttpResponse> {
    let pending = take(exchange)?;
    let mut changed = false;

    if pending.mark_staff
        && response.status == OK
        && let Some(body) = network::mark_staff_user(&response.body)
    {
        response.body = body;
        without_headers(&mut response.headers, &STALE_RESPONSE_HEADERS);
        changed = true;
    }

    if pending.reads_response && super::intercept_http_response(&pending.request, &mut response) {
        without_headers(&mut response.headers, &STALE_RESPONSE_HEADERS);
        changed = true;
    }

    super::inspector::finish(pending.inspected, &response);

    changed.then_some(response)
}

/// Ends an exchange Discord never answered.
pub fn abandon(exchange: u64, reason: &str) {
    if let Some(pending) = take(exchange).filter(|pending| pending.reads_response) {
        crate::lua::host::http::request_failed(&pending.request, reason);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_exchanges_stay_bounded() {
        for _ in 0..PENDING_CAPACITY + 10 {
            remember(Pending {
                request: HttpRequest::default(),
                mark_staff: false,
                reads_response: false,
                inspected: 0,
            });
        }

        assert!(PENDING.lock().unwrap().len() <= PENDING_CAPACITY);
    }

    #[test]
    fn unknown_exchanges_finish_unchanged() {
        assert!(finish_response(u64::MAX, HttpResponse::default()).is_none());
    }

    #[test]
    fn gateway_hosts_are_recognised() {
        assert!(is_gateway("gateway-us-east1-b.discord.gg"));
        assert!(!is_gateway("discord.com"));
    }
}

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::http::{HttpRequest, HttpResponse};

const LARGEST_PAGE: usize = 100;
const USUAL_PAGE: usize = 50;
const SPARE: usize = 25;
const MOST_OPEN: usize = 64;

/// What Discord asked for before the page was made larger.
#[derive(Clone, Copy)]
pub(super) struct Page {
    asked: usize,
    after: bool,
}

static OPEN: Mutex<BTreeMap<u64, Page>> = Mutex::new(BTreeMap::new());

/// Whether an addon left messages out before; from then on pages are as large as Discord allows.
static HIDING: AtomicBool = AtomicBool::new(false);

fn open() -> MutexGuard<'static, BTreeMap<u64, Page>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the answer to the request `id` belongs to a page that is still open.
pub fn waits(id: u64) -> bool {
    open().contains_key(&id)
}

fn fields(url: &str) -> impl Iterator<Item = (&str, &str)> {
    url.split_once('?')
        .map_or("", |(_, query)| query)
        .split('&')
        .filter_map(|field| field.split_once('='))
}

fn limit(url: &str) -> Option<usize> {
    let given = fields(url).find(|(name, _)| *name == "limit");

    given.map_or(Some(USUAL_PAGE), |(_, value)| value.parse().ok())
}

fn with_limit(url: &str, limit: usize) -> String {
    let (address, query) = url.split_once('?').unwrap_or((url, ""));

    let kept: Vec<&str> = query
        .split('&')
        .filter(|field| !field.is_empty() && !field.starts_with("limit="))
        .collect();

    kept.iter()
        .fold(format!("{address}?limit={limit}"), |url, field| {
            url + "&" + field
        })
}

/// The page Discord asks for, or nothing for a page around a message, which has no end to fill.
pub(super) fn asked_for(request: &HttpRequest) -> Option<Page> {
    if fields(&request.url).any(|(name, _)| name == "around") {
        return None;
    }

    Some(Page {
        asked: limit(&request.url)?,
        after: fields(&request.url).any(|(name, _)| name == "after"),
    })
}

/// Asks for spare messages, which take the place of those an addon leaves out.
pub(super) fn widen(request: &mut HttpRequest, page: Page) -> bool {
    let Some(current) = limit(&request.url) else {
        return false;
    };

    let wanted = if HIDING.load(Ordering::Relaxed) {
        LARGEST_PAGE
    } else {
        page.asked.saturating_add(SPARE).min(LARGEST_PAGE)
    };

    if current.max(wanted) <= page.asked {
        return false;
    }

    let mut open = open();

    while open.len() >= MOST_OPEN {
        open.pop_first();
    }

    open.insert(request.id, page);

    if wanted <= current {
        return false;
    }

    request.url = with_limit(&request.url, wanted);

    true
}

pub(super) fn take(request: u64) -> Option<Page> {
    open().remove(&request)
}

fn messages(body: &[u8]) -> Option<Vec<sonic_rs::LazyValue<'_>>> {
    sonic_rs::to_array_iter(body)
        .collect::<Result<Vec<_>, _>>()
        .ok()
}

pub(super) fn count(body: &[u8]) -> usize {
    messages(body).map_or(0, |messages| messages.len())
}

/// Cuts the page back to the size Discord asked for, keeping what is closest to where it reads.
pub(super) fn trim(page: Page, received: usize, response: &mut HttpResponse) -> bool {
    let Some(messages) = messages(&response.body) else {
        return false;
    };

    if messages.len() < received {
        HIDING.store(true, Ordering::Relaxed);
    }

    if messages.len() <= page.asked {
        return false;
    }

    let first = if page.after {
        messages.len() - page.asked
    } else {
        0
    };

    let kept: Vec<&str> = messages[first..first + page.asked]
        .iter()
        .map(sonic_rs::LazyValue::as_raw_str)
        .collect();
    let body = format!("[{}]", kept.join(","));
    response.body = body.into_bytes();

    true
}

pub(super) fn reset() {
    open().clear();
    HIDING.store(false, Ordering::Relaxed);
}

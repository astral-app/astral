use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MOST_WAITING: usize = 256;
const LONGEST_WAIT: Duration = Duration::from_secs(120);
const HEX: u32 = 16;

/// The HTTP clients below the bridge. A request can pass both, one after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    OkHttp,
    Cronet,
}

struct Passed {
    method: String,
    address: u64,
    left: Vec<Client>,
    at: Instant,
}

static PASSED: Mutex<VecDeque<Passed>> = Mutex::new(VecDeque::new());

fn escaped(bytes: &[u8]) -> Option<u8> {
    let [first, second] = bytes.first_chunk::<2>()?;
    let digit = |byte: u8| char::from(byte).to_digit(HEX);

    u8::try_from(digit(*first)? * HEX + digit(*second)?).ok()
}

/// An address without the differences an HTTP client makes when it writes it anew.
fn plain_address(url: &str) -> Vec<u8> {
    let bytes = url.split('#').next().unwrap_or_default().as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;

    while at < bytes.len() {
        let byte = (bytes[at] == b'%')
            .then(|| escaped(&bytes[at + 1..]))
            .flatten();
        plain.push(byte.unwrap_or(bytes[at]));
        at += if byte.is_some() { 3 } else { 1 };
    }

    plain
}

fn address_of(url: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    plain_address(url).hash(&mut hasher);

    hasher.finish()
}

fn waiting(now: Instant) -> MutexGuard<'static, VecDeque<Passed>> {
    let mut passed = PASSED.lock().unwrap_or_else(PoisonError::into_inner);
    passed.retain(|request| now.duration_since(request.at) < LONGEST_WAIT);

    passed
}

fn remember_at(method: &str, url: &str, now: Instant) {
    let mut passed = waiting(now);

    while passed.len() >= MOST_WAITING {
        passed.pop_front();
    }

    passed.push_back(Passed {
        method: method.to_owned(),
        address: address_of(url),
        left: vec![Client::OkHttp, Client::Cronet],
        at: now,
    });
}

fn take_at(client: Client, method: Option<&str>, url: &str, now: Instant) -> bool {
    let mut passed = waiting(now);

    if passed.is_empty() {
        return false;
    }

    let address = address_of(url);

    let sent = passed.iter_mut().find(|sent| {
        sent.address == address
            && sent.left.contains(&client)
            && method.is_none_or(|method| sent.method == method)
    });

    let Some(sent) = sent else {
        return false;
    };

    sent.left.retain(|left| *left != client);
    passed.retain(|sent| !sent.left.is_empty());

    true
}

pub(super) fn remember(method: &str, url: &str) {
    remember_at(method, url, Instant::now());
}

/// Without a method, a request to this address counts whatever its method is.
pub(super) fn take(client: Client, method: Option<&str>, url: &str) -> bool {
    take_at(client, method, url, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::Client::{Cronet, OkHttp};
    use super::*;

    const PATCH: &str = "PATCH";

    #[test]
    fn passed_requests_expire_stay_bounded_and_survive_another_spelling() {
        let start = Instant::now();
        let late = "https://discord.com/late";
        remember_at(PATCH, late, start);
        assert!(!take_at(OkHttp, Some(PATCH), late, start + LONGEST_WAIT));

        for id in 0..=MOST_WAITING {
            remember_at(PATCH, &format!("https://discord.com/{id}"), start);
        }

        assert!(!take_at(
            OkHttp,
            Some(PATCH),
            "https://discord.com/0",
            start
        ));
        assert!(take_at(OkHttp, Some(PATCH), "https://discord.com/1", start));
        assert!(!take_at(
            OkHttp,
            Some(PATCH),
            "https://discord.com/1",
            start
        ));

        remember_at(PATCH, "https://discord.com/a:%40me?q=ü#part", start);
        assert!(take_at(
            OkHttp,
            Some(PATCH),
            "https://discord.com/a%3A@me?q=%C3%BC",
            start
        ));

        remember_at(PATCH, late, start);
        assert!(!take_at(OkHttp, Some("GET"), late, start));
        assert!(take_at(Cronet, None, late, start));
        assert!(take_at(OkHttp, Some(PATCH), late, start));
        assert!(!take_at(Cronet, None, late, start));
    }
}

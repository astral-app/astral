use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::lua::host::http::HttpRequest;

const MOST_WAITING: usize = 64;
const LONGEST_WAIT: Duration = Duration::from_secs(10);

struct Passed {
    id: u64,
    contents: u64,
    at: Instant,
}

static PASSED: Mutex<VecDeque<Passed>> = Mutex::new(VecDeque::new());

fn contents_of(request: &HttpRequest) -> u64 {
    let mut hasher = DefaultHasher::new();
    (&request.method, &request.url, &request.body).hash(&mut hasher);

    hasher.finish()
}

fn waiting(now: Instant) -> MutexGuard<'static, VecDeque<Passed>> {
    let mut passed = PASSED.lock().unwrap_or_else(PoisonError::into_inner);
    passed.retain(|request| now.duration_since(request.at) < LONGEST_WAIT);

    passed
}

fn remember_at(request: &HttpRequest, now: Instant) {
    let mut passed = waiting(now);

    while passed.len() >= MOST_WAITING {
        passed.pop_front();
    }

    passed.push_back(Passed {
        id: request.id,
        contents: contents_of(request),
        at: now,
    });
}

fn take_at(request: &HttpRequest, now: Instant) -> Option<u64> {
    let mut passed = waiting(now);

    if passed.is_empty() {
        return None;
    }

    let contents = contents_of(request);
    let index = passed.iter().position(|sent| sent.contents == contents)?;

    passed.remove(index).map(|sent| sent.id)
}

pub(super) fn remember(request: &HttpRequest) {
    remember_at(request, Instant::now());
}

pub(super) fn take(request: &HttpRequest) -> Option<u64> {
    take_at(request, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: u64, url: &str) -> HttpRequest {
        HttpRequest {
            id,
            method: "PATCH".to_owned(),
            url: url.to_owned(),
            ..HttpRequest::default()
        }
    }

    #[test]
    fn passed_requests_expire_and_stay_bounded() {
        let start = Instant::now();
        let late = request(1, "https://discord.com/late");
        remember_at(&late, start);
        assert_eq!(take_at(&late, start + LONGEST_WAIT), None);

        for id in 0..=MOST_WAITING as u64 {
            remember_at(&request(id, &format!("https://discord.com/{id}")), start);
        }

        assert_eq!(take_at(&request(0, "https://discord.com/0"), start), None);
        assert_eq!(
            take_at(&request(0, "https://discord.com/1"), start),
            Some(1)
        );
        assert_eq!(take_at(&request(0, "https://discord.com/1"), start), None);
    }
}

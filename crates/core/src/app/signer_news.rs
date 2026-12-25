use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

pub const ADDRESS: &str =
    "https://raw.githubusercontent.com/astral-app/astral/main/packages/release/signer-news.toml";

const SIZE_LIMIT: u64 = 64 << 10;

#[derive(Clone, Debug, Deserialize)]
pub struct News {
    pub tool: String,
    pub from: String,
    pub until: String,
    pub shown: String,
    pub meaning: String,
    pub source: String,
    pub href: String,
}

#[derive(Deserialize)]
struct Bulletin {
    entries: Vec<News>,
}

static LATEST: Mutex<Vec<News>> = Mutex::new(Vec::new());

pub fn parse(contents: &[u8]) -> Vec<News> {
    toml::from_slice::<Bulletin>(contents)
        .map(|bulletin| bulletin.entries)
        .unwrap_or_default()
        .into_iter()
        .filter(|news| news.href.starts_with("https://"))
        .collect()
}

pub fn current(news: &[News], signing: &str, today: &str) -> Option<News> {
    let signing = signing.to_lowercase();

    news.iter()
        .filter(|news| signing.contains(&news.tool))
        .find(|news| (news.from.as_str()..=news.until.as_str()).contains(&today))
        .cloned()
}

fn today() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs()) as libc::time_t;
    let mut date: libc::tm = unsafe { core::mem::zeroed() };
    unsafe { libc::gmtime_r(&seconds, &mut date) };

    format!(
        "{:04}-{:02}-{:02}",
        date.tm_year + 1900,
        date.tm_mon + 1,
        date.tm_mday
    )
}

pub fn for_signer(signing: &str) -> Option<News> {
    let latest = LATEST.lock().unwrap_or_else(PoisonError::into_inner);

    current(&latest, signing, &today())
}

pub fn refresh(finished: impl FnOnce() + Send + 'static) {
    crate::support::executor::spawn(move || {
        let Some(contents) = crate::network::http::fetch_redirected(ADDRESS, SIZE_LIMIT) else {
            return;
        };

        *LATEST.lock().unwrap_or_else(PoisonError::into_inner) = parse(&contents);
        finished();
    });
}

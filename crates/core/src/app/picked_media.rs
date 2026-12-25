use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

const FETCH_BATCH: u64 = 64;
const FRESH: Duration = Duration::from_secs(20);
const TOKEN_LIMIT: usize = 256;
const FILE_LIMIT: usize = 64;
const FIND_ATTEMPTS: u32 = 3;
const VIDEO_HOST: &str = "media.discordapp.net";
const VIDEO_PATH: &str = "/astral-picked/";
const VIDEO_EXTENSION: &str = ".mp4";
const VIDEO: &str = "video";
const IMAGE: &str = "image";
const PICKED_PREFIX: &str = "picked://p";
const SAME_DURATION: f64 = 0.06;
const MILLISECONDS: f64 = 1000.0;
const RANGE_PREFIX: &str = "bytes=";
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Entry {
    #[serde(default = "unknown_size")]
    pub size: i64,
    #[serde(default)]
    pub duration: f64,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub width: i64,
    #[serde(default)]
    pub height: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Listed {
    position: usize,
    kind: &'static str,
    asset: Option<String>,
    size: Option<i64>,
    duration: Option<f64>,
    shape: Option<(i64, i64)>,
}

fn sides(width: i64, height: i64) -> Option<(i64, i64)> {
    (width > 0 && height > 0).then(|| (width.min(height), width.max(height)))
}

fn agree<T>(left: Option<T>, right: Option<T>, same: impl Fn(T, T) -> bool) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same(left, right),
        _ => true,
    }
}

impl Listed {
    fn parse(position: usize, file: &Value) -> Option<(u64, Self)> {
        let slot = file["handle"]
            .as_str()?
            .strip_prefix(PICKED_PREFIX)?
            .parse::<u64>()
            .ok()?
            .checked_sub(1)?;
        let mime = file["mime"].as_str().unwrap_or_default();

        Some((
            slot,
            Self {
                position,
                kind: if mime.starts_with(VIDEO) {
                    VIDEO
                } else {
                    IMAGE
                },
                asset: file["asset"].as_str().map(str::to_owned),
                size: file["size"].as_i64().filter(|size| *size > 0),
                duration: file["duration_ms"]
                    .as_f64()
                    .filter(|duration| *duration > 0.0)
                    .map(|duration| duration / MILLISECONDS),
                shape: sides(
                    file["width"].as_i64().unwrap_or(0),
                    file["height"].as_i64().unwrap_or(0),
                ),
            },
        ))
    }

    fn describes(&self, entry: &Entry) -> bool {
        let size = (entry.size > 0).then_some(entry.size);
        let duration = (entry.duration > 0.0).then_some(entry.duration);

        self.kind == entry.kind
            && agree(self.size, size, |left, right| left == right)
            && agree(self.duration, duration, |left, right| {
                (left - right).abs() < SAME_DURATION
            })
            && agree(
                self.shape,
                sides(entry.width, entry.height),
                |left, right| left == right,
            )
    }

    fn find<'a>(&self, entries: &'a [Entry]) -> Option<&'a Entry> {
        if let Some(asset) = &self.asset
            && let Some(entry) = entries.iter().find(|entry| entry.source == *asset)
        {
            return Some(entry);
        }

        if let Some(entry) = entries
            .get(self.position)
            .filter(|entry| self.describes(entry))
        {
            return Some(entry);
        }

        let mut matching = entries.iter().filter(|entry| self.describes(entry));
        let only = matching.next()?;

        matching.next().is_none().then_some(only)
    }
}

const fn unknown_size() -> i64 {
    -1
}

impl Entry {
    fn shape(&self) -> (i64, u64, &str) {
        (self.size, self.duration.to_bits(), &self.kind)
    }
}

#[derive(Default)]
struct State {
    entries: Vec<Entry>,
    fetched_at: Option<Instant>,
    fetching: bool,
    tokens: HashMap<String, String>,
    files: HashMap<String, String>,
    finding: HashSet<String>,
    misses: HashMap<String, u32>,
    listed: HashMap<u64, Listed>,
    known: HashMap<u64, Entry>,
    listing: u64,
    fetching_for: u64,
    entries_for: u64,
}

impl State {
    fn is_behind(&self) -> bool {
        self.entries_for != self.listing
    }

    fn resolve(&mut self, slot: u64) -> Option<Entry> {
        if self.listing == 0 {
            return self.entries.get(usize::try_from(slot).ok()?).cloned();
        }

        if let Some(entry) = self.known.get(&slot) {
            return Some(entry.clone());
        }

        if self.is_behind() {
            return None;
        }

        let entry = self.listed.get(&slot)?.find(&self.entries)?.clone();
        self.known.insert(slot, entry.clone());

        Some(entry)
    }

    fn wanted_fetch(&mut self, slot: u64, now: Instant) -> Option<u64> {
        let limit = if self.listing == 0 {
            needs_fetch(self, slot, now).then(|| fetch_limit(self.entries.len() as u64, slot))
        } else {
            (self.is_behind() && !self.fetching).then(|| {
                self.listed
                    .values()
                    .map(|file| file.position as u64 + 1)
                    .max()
                    .unwrap_or(0)
                    .max(FETCH_BATCH)
            })
        }?;
        self.fetching = true;
        self.fetching_for = self.listing;

        Some(limit)
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    let mut guard = STATE.lock().ok()?;

    Some(work(guard.get_or_insert_with(State::default)))
}

fn fetch_limit(count: u64, slot: u64) -> u64 {
    count.max((slot / FETCH_BATCH + 1) * FETCH_BATCH)
}

fn needs_fetch(state: &State, slot: u64, now: Instant) -> bool {
    let count = state.entries.len() as u64;
    let stale = state
        .fetched_at
        .is_none_or(|fetched| now.duration_since(fetched) > FRESH);
    let past_batch = slot >= count && count.is_multiple_of(FETCH_BATCH);

    (stale || past_batch) && !state.fetching
}

pub fn entry(slot: u64, fetch: impl FnOnce(u64)) -> Option<Entry> {
    let (entry, limit) = with_state(|state| {
        let wanted = state.wanted_fetch(slot, Instant::now());
        (state.resolve(slot), wanted)
    })?;

    if let Some(limit) = limit {
        fetch(limit);
    }

    entry
}

pub fn listed(listing: &Value) {
    let Some(files) = listing["files"].as_array() else {
        return;
    };

    with_state(|state| {
        for (position, file) in files.iter().enumerate() {
            if let Some((slot, file)) = Listed::parse(position, file) {
                state.listed.insert(slot, file);
            }
        }

        state.listing += 1;
        state.misses.clear();
    });
}

pub fn describe(entry: &Entry) -> Value {
    json!({ "size": entry.size, "duration": entry.duration, "type": entry.kind })
}

pub fn fetched(entries: &str) -> bool {
    let parsed: Vec<Entry> = serde_json::from_str(entries).unwrap_or_default();

    with_state(|state| {
        let changed = parsed
            .iter()
            .map(Entry::shape)
            .ne(state.entries.iter().map(Entry::shape));
        state.entries = parsed;
        state.fetched_at = Some(Instant::now());
        state.fetching = false;
        let was_behind = state.is_behind();
        state.entries_for = state.fetching_for;
        changed || was_behind
    })
    .unwrap_or(false)
}

fn token(source: &str) -> String {
    let hash = source.bytes().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    });

    format!("{hash:016x}")
}

impl State {
    fn wants_file(&mut self, token: &str) -> bool {
        self.misses.get(token).copied().unwrap_or(0) < FIND_ATTEMPTS
            && self.finding.insert(token.to_owned())
    }

    fn found(&mut self, token: &str, file: Option<&str>) -> bool {
        self.finding.remove(token);

        let Some(file) = file else {
            let misses = self.misses.entry(token.to_owned()).or_default();
            *misses += 1;

            return *misses < FIND_ATTEMPTS;
        };

        self.misses.remove(token);
        self.remember(token, file);

        true
    }

    fn remember(&mut self, token: &str, file: &str) {
        if self.files.len() >= FILE_LIMIT {
            self.files.clear();
        }

        self.files.insert(token.to_owned(), file.to_owned());
    }
}

pub fn found(url: &str, file: Option<&str>) -> bool {
    token_of(url)
        .and_then(|token| with_state(|state| state.found(token, file)))
        .unwrap_or(false)
}

pub fn video_url(slot: u64, find: impl FnOnce(&str, &str)) -> Option<String> {
    let (url, wanted) = with_state(|state| {
        let entry = state.resolve(slot)?;

        if entry.kind != VIDEO {
            return None;
        }

        if let Some(url) = entry.url {
            return Some((Some(url), None));
        }

        let token = token(&entry.source);
        let url = format!("https://{VIDEO_HOST}{VIDEO_PATH}{token}{VIDEO_EXTENSION}");

        if state.files.contains_key(&token) {
            return Some((Some(url), None));
        }

        if state.tokens.len() >= TOKEN_LIMIT {
            state.tokens.clear();
        }

        state.tokens.insert(token.clone(), entry.source.clone());
        let wanted = state.wants_file(&token).then_some((url, entry.source));

        Some((None, wanted))
    })??;

    if let Some((url, source)) = wanted {
        find(&url, &source);
    }

    url
}

fn token_of(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")?
        .strip_prefix(VIDEO_HOST)?
        .strip_prefix(VIDEO_PATH)?;
    let name = rest.split(['?', '#']).next()?;

    Some(name.strip_suffix(VIDEO_EXTENSION).unwrap_or(name))
}

pub fn is_video_url(url: &str) -> bool {
    token_of(url).is_some()
}

pub enum VideoFile {
    Cached(String),
    Source(String),
    Unknown,
}

pub fn video_file(url: &str) -> VideoFile {
    let Some(token) = token_of(url) else {
        return VideoFile::Unknown;
    };

    with_state(|state| {
        if let Some(file) = state.files.get(token) {
            return VideoFile::Cached(file.clone());
        }

        state
            .tokens
            .get(token)
            .map_or(VideoFile::Unknown, |source| {
                VideoFile::Source(source.clone())
            })
    })
    .unwrap_or(VideoFile::Unknown)
}

pub fn remember_video_file(url: &str, file: &str) {
    let Some(token) = token_of(url) else { return };
    with_state(|state| state.remember(token, file));
}

pub fn byte_range(header: &str, length: u64) -> Option<(u64, u64)> {
    let bounds = header.strip_prefix(RANGE_PREFIX)?;

    if length == 0 {
        return None;
    }

    let (first, last) = bounds.split_once('-')?;
    let number = |text: &str| text.trim().parse::<u64>().ok();

    let (start, end) = match (first.is_empty(), last.is_empty()) {
        (true, false) => (length - number(last)?.min(length), length - 1),
        (false, _) => (
            number(first)?,
            if last.is_empty() {
                length - 1
            } else {
                number(last)?
            },
        ),
        (true, true) => return None,
    };

    if start >= length || end < start {
        return None;
    }

    let end = end.min(length - 1);

    Some((start, end - start + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_byte_ranges() {
        assert_eq!(byte_range("bytes=0-99", 1000), Some((0, 100)));
        assert_eq!(byte_range("bytes=900-", 1000), Some((900, 100)));
        assert_eq!(byte_range("bytes=-100", 1000), Some((900, 100)));
        assert_eq!(byte_range("bytes=990-2000", 1000), Some((990, 10)));
        assert_eq!(byte_range("bytes=1000-", 1000), None);
        assert_eq!(byte_range("items=0-1", 1000), None);
        assert_eq!(byte_range("bytes=0-1", 0), None);
    }

    #[test]
    fn fetches_in_batches_while_stale() {
        let now = Instant::now();
        let mut state = State::default();
        assert!(needs_fetch(&state, 0, now));
        state.fetched_at = Some(now);
        state.entries = vec![
            Entry {
                size: 1,
                duration: 0.0,
                kind: "image".into(),
                source: String::new(),
                url: None,
                width: 0,
                height: 0,
            };
            64
        ];
        assert!(!needs_fetch(&state, 3, now));
        assert!(needs_fetch(&state, 64, now));
        assert_eq!(fetch_limit(64, 64), 128);
        state.fetching = true;
        assert!(!needs_fetch(&state, 64, now));
    }

    fn library(names: &[&str]) -> Vec<Entry> {
        names
            .iter()
            .map(|name| Entry {
                size: -1,
                duration: if name.starts_with('v') { 4.5 } else { 0.0 },
                kind: if name.starts_with('v') { VIDEO } else { IMAGE }.into(),
                source: (*name).into(),
                url: None,
                width: 100,
                height: 50,
            })
            .collect()
    }

    fn list(state: &mut State, files: &[(u64, &str)]) {
        for (position, (number, mime)) in files.iter().enumerate() {
            let file = json!({
                "handle": format!("{PICKED_PREFIX}{number}"),
                "mime": mime,
                "width": 50,
                "height": 100,
            });
            let (slot, file) = Listed::parse(position, &file).expect("a library file");
            state.listed.insert(slot, file);
        }

        state.listing += 1;
    }

    fn fetch(state: &mut State, names: &[&str]) {
        assert!(state.wanted_fetch(0, Instant::now()).is_some());
        state.entries = library(names);
        state.entries_for = state.fetching_for;
        state.fetching = false;
    }

    fn source(state: &mut State, number: u64) -> Option<String> {
        state.resolve(number - 1).map(|entry| entry.source)
    }

    #[test]
    fn a_new_recording_keeps_every_number_on_its_own_file() {
        let mut state = State::default();
        list(&mut state, &[(1, "image/jpeg"), (2, "video/mp4")]);
        assert_eq!(source(&mut state, 2), None);
        fetch(&mut state, &["i1", "v2"]);
        assert_eq!(source(&mut state, 2).as_deref(), Some("v2"));

        list(
            &mut state,
            &[(3, "video/mp4"), (1, "image/jpeg"), (2, "video/mp4")],
        );
        assert_eq!(source(&mut state, 3), None);
        fetch(&mut state, &["v3", "i1", "v2"]);
        assert_eq!(source(&mut state, 3).as_deref(), Some("v3"));
        assert_eq!(source(&mut state, 1).as_deref(), Some("i1"));
        assert_eq!(source(&mut state, 2).as_deref(), Some("v2"));
    }

    #[test]
    fn a_file_out_of_place_is_found_only_when_nothing_else_fits() {
        let mut state = State::default();
        list(&mut state, &[(1, "video/mp4"), (2, "image/jpeg")]);
        fetch(&mut state, &["i1", "i2", "v3"]);
        assert_eq!(source(&mut state, 1).as_deref(), Some("v3"));
        assert_eq!(source(&mut state, 2).as_deref(), Some("i2"));

        let mut state = State::default();
        list(&mut state, &[(1, "video/mp4")]);
        fetch(&mut state, &["i1", "v2", "v3"]);
        assert_eq!(source(&mut state, 1), None);
    }

    #[test]
    fn a_file_that_is_hard_to_find_is_looked_up_a_few_times_per_listing() {
        let mut state = State::default();
        assert!(state.wants_file("a"));
        assert!(!state.wants_file("a"));

        assert!(state.found("a", None));
        assert!(state.wants_file("a"));
        assert!(state.found("a", None));
        assert!(state.wants_file("a"));
        assert!(!state.found("a", None));
        assert!(!state.wants_file("a"));

        state.misses.clear();
        assert!(state.wants_file("a"));
        assert!(state.found("a", Some("/a.mp4")));
        assert_eq!(state.files["a"], "/a.mp4");
    }

    #[test]
    fn video_tokens_are_stable_and_recognised() {
        assert_eq!(token("abc"), token("abc"));
        assert_ne!(token("abc"), token("abd"));
        let url = format!(
            "https://{VIDEO_HOST}{VIDEO_PATH}{}{VIDEO_EXTENSION}",
            token("abc")
        );
        assert!(is_video_url(&url));
        assert!(!is_video_url(
            "https://media.discordapp.net/attachments/1.mp4"
        ));
    }
}

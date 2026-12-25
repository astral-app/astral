use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::SystemTime;

use astral_base::crypto::{hex, sha256};
use astral_base::files::{read_toml, write_toml};
use astral_base::thread_priority::{Priority, spawn};
use serde_json::Value;

const DIRECTORY: &str = "web-answers";
const EXTENSION: &str = "toml";
const MAX_FILES: usize = 256;
const MAX_BYTES: u64 = 16 << 20;
const PLAIN_HEADERS: [&str; 4] = ["accept", "accept-language", "content-type", "user-agent"];
const SECRET_WORDS: [&str; 9] = [
    "auth",
    "code",
    "credential",
    "key",
    "pass",
    "secret",
    "session",
    "sig",
    "token",
];

enum Job {
    Write(PathBuf, Value),
    Remove(PathBuf),
}

struct Store {
    root: PathBuf,
    kept: Mutex<BTreeSet<String>>,
    jobs: Mutex<Sender<Job>>,
}

static STORE: OnceLock<Store> = OnceLock::new();

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work(job: Job) {
    match job {
        Job::Write(file, response) => {
            write_toml(&file, &response);
        }
        Job::Remove(file) => {
            let _ = fs::remove_file(file);
        }
    }
}

/// The newest answers that fit; the rest are deleted.
fn trimmed(root: &Path) -> BTreeSet<String> {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let facts = entry.metadata().ok()?;

            Some((facts.modified().ok()?, facts.len(), entry.path()))
        })
        .collect();
    files.sort_unstable_by_key(|file| std::cmp::Reverse(file.0));

    let mut total = 0;
    let mut kept = BTreeSet::new();

    for (position, (_, bytes, path)) in files.into_iter().enumerate() {
        total += bytes;
        let name = path.file_stem().and_then(|name| name.to_str());

        match name {
            Some(name) if position < MAX_FILES && total <= MAX_BYTES => {
                kept.insert(name.to_owned());
            }
            _ => {
                let _ = fs::remove_file(path);
            }
        }
    }

    kept
}

/// Keeps web answers under astral's folder, so the next launch can ask whether they changed.
pub fn configure(state: &Path) {
    let root = state.join(DIRECTORY);
    let (jobs, waiting) = mpsc::channel();
    let store = Store {
        root: root.clone(),
        kept: Mutex::default(),
        jobs: Mutex::new(jobs),
    };

    if STORE.set(store).is_err() {
        return;
    }

    let _ = spawn("astral-web-answers", Priority::Background, move || {
        let _ = fs::create_dir_all(&root);
        let found = trimmed(&root);

        if let Some(store) = STORE.get() {
            held(&store.kept).extend(found);
        }

        waiting.into_iter().for_each(work);
    });
}

fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    SECRET_WORDS.iter().any(|word| name.contains(word))
}

fn asks_plainly(options: &Value) -> bool {
    let headers = options.get("headers").and_then(Value::as_object);
    let url = options.get("url").and_then(Value::as_str).unwrap_or("");
    let (address, query) = url.split_once('?').unwrap_or((url, ""));

    headers
        .into_iter()
        .flatten()
        .all(|(name, _)| PLAIN_HEADERS.contains(&name.to_ascii_lowercase().as_str()))
        && !address.contains('@')
        && !query
            .split('&')
            .filter_map(|pair| pair.split('=').next())
            .any(is_secret)
}

fn answers_everyone(response: &Value) -> bool {
    response
        .get("headers")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .all(|(name, value)| match name.to_ascii_lowercase().as_str() {
            "set-cookie" => false,
            "cache-control" => !value
                .as_str()
                .is_some_and(|control| control.to_ascii_lowercase().contains("private")),
            _ => true,
        })
}

/// Whether an answer may outlive this launch: nothing in it or its request belongs to one person.
pub fn may_keep(options: &Value, response: &Value) -> bool {
    asks_plainly(options) && answers_everyone(response)
}

fn name_of(key: &str) -> String {
    hex(&sha256(key.as_bytes()))
}

fn send(store: &Store, job: Job) {
    let _ = held(&store.jobs).send(job);
}

pub fn read(key: &str) -> Option<Value> {
    let store = STORE.get()?;
    let name = name_of(key);

    if !held(&store.kept).contains(&name) {
        return None;
    }

    read_toml(&store.root.join(name).with_extension(EXTENSION))
}

pub fn remember(key: &str, response: &Value) {
    if let Some(store) = STORE.get() {
        let name = name_of(key);
        let file = store.root.join(&name).with_extension(EXTENSION);
        held(&store.kept).insert(name);
        send(store, Job::Write(file, response.clone()));
    }
}

pub fn forget(key: &str) {
    if let Some(store) = STORE.get() {
        let name = name_of(key);

        if held(&store.kept).remove(&name) {
            send(
                store,
                Job::Remove(store.root.join(name).with_extension(EXTENSION)),
            );
        }
    }
}

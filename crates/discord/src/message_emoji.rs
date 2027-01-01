use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use astral_base::sqlite_api as sqlite;

use crate::cache::{emoji_in_content, emoji_in_reactions, open_read_only, parsed};
use crate::guild_index::in_background;

const SEARCHED_AGAIN_AFTER: Duration = Duration::from_secs(60);
const SEARCHED_AT_ONCE: usize = 32;
const MAX_ANSWERS: usize = 1024;

struct Answer {
    since: Instant,
    emoji: Option<Value>,
}

#[derive(Default)]
struct Search {
    store: PathBuf,
    answers: HashMap<String, Answer>,
    wanted: BTreeSet<String>,
    is_running: bool,
}

static SEARCH: Mutex<Option<Search>> = Mutex::new(None);

fn locked() -> MutexGuard<'static, Option<Search>> {
    SEARCH.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An emoji of a server the user is not in, as the stored messages describe it. Reading them all takes seconds in
/// a large store, so that happens in the background and the first question gets no answer.
pub(crate) fn find(store: &Path, emoji_id: &str) -> Option<Value> {
    if ask(store, emoji_id) {
        in_background(answer_everything);
    }

    locked()
        .as_ref()
        .and_then(|search| search.answers.get(emoji_id)?.emoji.clone())
}

/// Whether a search has to be started for this question.
fn ask(store: &Path, emoji_id: &str) -> bool {
    let mut guard = locked();
    let search = guard.get_or_insert_with(Search::default);

    if search.store != store {
        search.store = store.to_path_buf();
        search.answers.clear();
        search.wanted.clear();
    }

    let is_known = search.answers.get(emoji_id).is_some_and(|answer| {
        answer.emoji.is_some() || answer.since.elapsed() < SEARCHED_AGAIN_AFTER
    });

    if is_known {
        return false;
    }

    search.wanted.insert(emoji_id.to_owned());

    !core::mem::replace(&mut search.is_running, true)
}

fn next_batch() -> Option<(PathBuf, Vec<String>)> {
    let mut guard = locked();
    let search = guard.as_mut()?;
    let batch: Vec<String> = search
        .wanted
        .iter()
        .take(SEARCHED_AT_ONCE)
        .cloned()
        .collect();

    if batch.is_empty() {
        search.is_running = false;
        return None;
    }

    Some((search.store.clone(), batch))
}

fn answer_everything() {
    while let Some((store, batch)) = next_batch() {
        let mut found = search_messages(&store, &batch);
        let mut guard = locked();

        let Some(search) = guard.as_mut().filter(|search| search.store == store) else {
            continue;
        };

        if search.answers.len() + batch.len() > MAX_ANSWERS {
            search.answers.clear();
        }

        for id in batch {
            search.wanted.remove(&id);
            let emoji = found.remove(&id);
            let since = Instant::now();
            search.answers.insert(id, Answer { since, emoji });
        }
    }
}

fn search_messages(store: &Path, ids: &[String]) -> HashMap<String, Value> {
    let mut found = HashMap::new();

    let Some(database) = open_read_only(store) else {
        return found;
    };

    let names_one = vec!["instr(v, ?) > 0"; ids.len()].join(" OR ");
    let values: Vec<&[u8]> = ids.iter().map(String::as_bytes).collect();
    let mut statement = database.prepare(
        &format!("SELECT v FROM messages WHERE {names_one} ORDER BY k DESC"),
        &values,
    );

    while found.len() < ids.len() && statement.step() == sqlite::ROW {
        let Some(record) = parsed(Some(statement.blob(0)), true) else {
            continue;
        };
        let content = record
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();

        for id in ids {
            if !found.contains_key(id)
                && let Some(emoji) =
                    emoji_in_content(content, id).or_else(|| emoji_in_reactions(&record, id))
            {
                found.insert(id.clone(), emoji);
            }
        }
    }

    found
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use astral_base::sqlite_api::{self as sqlite, Database};

use crate::cache::{guild_emojis, guild_stickers, open_read_only, parsed, unpadded, with_guild};

const FRESHNESS: Duration = Duration::from_secs(30);

/// Every server's emoji and stickers, by what a plugin looks them up with.
#[derive(Default)]
pub(crate) struct GuildIndex {
    pub(crate) emoji_names: HashMap<String, Value>,
    pub(crate) emoji_ids: HashMap<String, Value>,
    pub(crate) sticker_ids: HashMap<String, Value>,
}

struct Published {
    store: PathBuf,
    stamp: Option<SystemTime>,
    checked: Instant,
    index: Arc<GuildIndex>,
}

static PUBLISHED: Mutex<Option<Published>> = Mutex::new(None);
static BUILDING: Mutex<()> = Mutex::new(());
static REFRESHING: AtomicBool = AtomicBool::new(false);

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn published(store: &Path) -> Option<(Arc<GuildIndex>, bool)> {
    locked(&PUBLISHED)
        .as_ref()
        .filter(|published| published.store == store)
        .map(|published| {
            (
                published.index.clone(),
                published.checked.elapsed() <= FRESHNESS,
            )
        })
}

fn written_at(store: &Path) -> Option<SystemTime> {
    let mut log = store.as_os_str().to_owned();
    log.push("-wal");

    [store.to_path_buf(), PathBuf::from(log)]
        .iter()
        .filter_map(|path| std::fs::metadata(path).ok()?.modified().ok())
        .max()
}

fn lists(database: &Database, table: &str, object: bool) -> Vec<(String, Value)> {
    let mut statement = database.prepare(&format!("SELECT k, v FROM {table}"), &[]);
    let mut lists = Vec::new();

    while statement.step() == sqlite::ROW {
        if let Some(record) = parsed(Some(statement.blob(1)), object) {
            let guild_id = unpadded(&String::from_utf8_lossy(&statement.text(0)));
            lists.push((guild_id, record));
        }
    }

    lists
}

fn read(store: &Path) -> Option<GuildIndex> {
    let database = open_read_only(store)?;
    let mut records = lists(&database, "guilds", true);

    for (table, field) in [("guild_emojis", "emojis"), ("guild_stickers", "stickers")] {
        records.extend(
            lists(&database, table, false)
                .into_iter()
                .map(|(guild_id, list)| (guild_id, json!({ field: list }))),
        );
    }

    let mut index = GuildIndex::default();

    for (guild_id, record) in records {
        for emoji in guild_emojis(&record).as_array().into_iter().flatten() {
            if let Some(name) = emoji.get("name").and_then(Value::as_str) {
                index
                    .emoji_names
                    .entry(name.to_owned())
                    .or_insert_with(|| with_guild(emoji, &guild_id));
            }

            if let Some(id) = emoji.get("id").and_then(Value::as_str) {
                index
                    .emoji_ids
                    .insert(id.to_owned(), with_guild(emoji, &guild_id));
            }
        }

        for sticker in guild_stickers(&record).as_array().into_iter().flatten() {
            if let Some(id) = sticker.get("id").and_then(Value::as_str) {
                index
                    .sticker_ids
                    .insert(id.to_owned(), with_guild(sticker, &guild_id));
            }
        }
    }

    Some(index)
}

fn unchanged(store: &Path, stamp: Option<SystemTime>) -> bool {
    let mut published = locked(&PUBLISHED);
    let Some(published) = published
        .as_mut()
        .filter(|published| published.store == store && published.stamp == stamp)
    else {
        return false;
    };

    published.checked = Instant::now();
    true
}

fn build(store: &Path) -> Option<Arc<GuildIndex>> {
    let stamp = written_at(store);
    let index = Arc::new(read(store)?);
    *locked(&PUBLISHED) = Some(Published {
        store: store.to_path_buf(),
        stamp,
        checked: Instant::now(),
        index: index.clone(),
    });

    Some(index)
}

#[cfg(target_family = "wasm")]
pub(crate) fn in_background(work: impl FnOnce() + Send + 'static) {
    work();
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn in_background(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        astral_base::thread_priority::lower_current(
            astral_base::thread_priority::Priority::Utility,
        );
        work();
    });
}

fn refresh(store: &Path) {
    if REFRESHING.swap(true, Ordering::AcqRel) {
        return;
    }

    let store = store.to_path_buf();
    in_background(move || {
        if !unchanged(&store, written_at(&store)) {
            let _building = locked(&BUILDING);
            build(&store);
        }
        REFRESHING.store(false, Ordering::Release);
    });
}

/// The index for `store`; an old one is returned at once and renewed in the background.
pub(crate) fn current(store: &Path) -> Option<Arc<GuildIndex>> {
    if let Some((index, fresh)) = published(store) {
        if !fresh {
            refresh(store);
        }
        return Some(index);
    }

    let _building = locked(&BUILDING);

    match published(store) {
        Some((index, _)) => Some(index),
        None => build(store),
    }
}

/// Reads the index before anything asks for it, since the first read takes long with many servers.
pub(crate) fn warm(store: PathBuf) {
    in_background(move || {
        current(&store);
    });
}

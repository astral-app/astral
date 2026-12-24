use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

const FILE: &str = "drawn-messages";
const REMOVED: u64 = 1 << 63;
const RECORD: usize = size_of::<u64>();
const MOST_RECORDS: usize = 8192;

/// Messages that Discord stored with a layer drawn over them, so its copy is not the original.
#[derive(Default)]
struct Drawn {
    file: PathBuf,
    messages: HashSet<u64>,
}

static DRAWN: Mutex<Option<Drawn>> = Mutex::new(None);
static ANY: AtomicBool = AtomicBool::new(false);

fn drawn() -> MutexGuard<'static, Option<Drawn>> {
    DRAWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn records_in(bytes: &[u8]) -> Vec<u64> {
    bytes
        .chunks_exact(RECORD)
        .filter_map(|record| record.try_into().ok())
        .map(u64::from_le_bytes)
        .collect()
}

fn read(file: &Path) -> HashSet<u64> {
    let records = records_in(&std::fs::read(file).unwrap_or_default());
    let mut messages = HashSet::new();

    for record in &records {
        if record & REMOVED == 0 {
            messages.insert(*record);
        } else {
            messages.remove(&(record & !REMOVED));
        }
    }

    if records.len() > MOST_RECORDS {
        let mut newest: Vec<u64> = messages.iter().copied().collect();
        newest.sort_unstable();
        newest.drain(..newest.len().saturating_sub(MOST_RECORDS / 2));
        let kept: Vec<u8> = newest.iter().flat_map(|id| id.to_le_bytes()).collect();
        crate::support::files::write_atomically(file, &kept);
        messages = newest.into_iter().collect();
    }

    messages
}

pub fn load(storage: &str) {
    let file = Path::new(storage).with_file_name(FILE);

    let messages = if storage.is_empty() {
        HashSet::new()
    } else {
        read(&file)
    };

    ANY.store(!messages.is_empty(), Ordering::Release);
    *drawn() = (!storage.is_empty()).then_some(Drawn { file, messages });
}

pub fn any() -> bool {
    ANY.load(Ordering::Acquire)
}

pub fn has(id: &str) -> bool {
    let Ok(id) = id.parse() else {
        return false;
    };

    any()
        && drawn()
            .as_ref()
            .is_some_and(|drawn| drawn.messages.contains(&id))
}

/// Notes for each message whether Discord's copy now has a layer drawn over it.
pub fn note<'a>(changes: impl IntoIterator<Item = (&'a str, bool)>) {
    let mut guard = drawn();

    let Some(drawn) = guard.as_mut() else {
        return;
    };

    let mut records = Vec::new();

    for (id, is_drawn) in changes {
        let Ok(id) = id.parse::<u64>() else {
            continue;
        };

        let changed = if is_drawn {
            drawn.messages.insert(id)
        } else {
            drawn.messages.remove(&id)
        };

        if changed {
            let record = if is_drawn { id } else { id | REMOVED };
            records.extend(record.to_le_bytes());
        }
    }

    ANY.store(!drawn.messages.is_empty(), Ordering::Release);

    if records.is_empty() {
        return;
    }

    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&drawn.file)
        .and_then(|mut file| file.write_all(&records));

    if let Err(error) = written {
        crate::support::log::log(
            crate::support::log::ERROR,
            "messages",
            &format!("Failed to note drawn messages: {error}"),
        );
    }
}

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const MAX_KEPT_BYTES: u64 = 1 << 30;
pub const TOO_LARGE: &str = "file exceeds 1 GiB";
const UNREADABLE: &str = "the file could not be read";

pub struct Kept {
    pub handle: String,
    pub size: u64,
}

struct Entry {
    plugin: String,
    path: PathBuf,
}

static WANTED: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
static KEPT: Mutex<BTreeMap<String, Entry>> = Mutex::new(BTreeMap::new());
static UNCLAIMED: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);
static SWEPT: AtomicBool = AtomicBool::new(false);

fn locked<T, R>(mutex: &Mutex<T>, work: impl FnOnce(&mut T) -> R) -> R {
    work(
        &mut mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn root() -> Option<PathBuf> {
    let root = super::api::picked_files_root()?;

    if !SWEPT.swap(true, Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(&root);
    }

    std::fs::create_dir_all(&root).ok()?;

    Some(root)
}

pub fn want(request: u64) {
    locked(&WANTED, |wanted| wanted.insert(request));
}

pub fn wants(request: u64) -> bool {
    locked(&WANTED, |wanted| wanted.contains(&request))
}

pub fn unwant(request: u64) -> bool {
    locked(&WANTED, |wanted| wanted.remove(&request))
}

pub fn keep(file: impl Read) -> Result<Kept, &'static str> {
    let root = root().ok_or(UNREADABLE)?;
    let handle = format!("picked-{}", NEXT_HANDLE.fetch_add(1, Ordering::Relaxed));
    let path = root.join(&handle);
    let mut output = std::fs::File::create(&path).map_err(|_| UNREADABLE)?;
    let copied = std::io::copy(&mut file.take(MAX_KEPT_BYTES + 1), &mut output);

    match copied {
        Ok(size) if size <= MAX_KEPT_BYTES => {
            locked(&UNCLAIMED, |unclaimed| {
                unclaimed.insert(handle.clone(), path)
            });
            Ok(Kept { handle, size })
        }
        Ok(_) => {
            let _ = std::fs::remove_file(&path);
            Err(TOO_LARGE)
        }
        Err(_) => {
            let _ = std::fs::remove_file(&path);
            Err(UNREADABLE)
        }
    }
}

pub fn claim(plugin: &str, handle: &str) {
    let Some(path) = locked(&UNCLAIMED, |unclaimed| unclaimed.remove(handle)) else {
        return;
    };

    locked(&KEPT, |kept| {
        kept.insert(
            handle.to_owned(),
            Entry {
                plugin: plugin.to_owned(),
                path,
            },
        )
    });
}

pub fn discard(handle: &str) {
    if let Some(path) = locked(&UNCLAIMED, |unclaimed| unclaimed.remove(handle)) {
        let _ = std::fs::remove_file(path);
    }
}

pub fn path_of(plugin: &str, handle: &str) -> Option<PathBuf> {
    locked(&KEPT, |kept| {
        kept.get(handle)
            .filter(|entry| entry.plugin == plugin)
            .map(|entry| entry.path.clone())
    })
}

pub fn release(plugin: &str, handle: &str) -> bool {
    let removed = locked(&KEPT, |kept| {
        if kept.get(handle).is_some_and(|entry| entry.plugin == plugin) {
            kept.remove(handle)
        } else {
            None
        }
    });

    removed.is_some_and(|entry| std::fs::remove_file(entry.path).is_ok())
}

pub fn forget(plugin: &str) {
    let removed: Vec<PathBuf> = locked(&KEPT, |kept| {
        let handles: Vec<String> = kept
            .iter()
            .filter(|(_, entry)| entry.plugin == plugin)
            .map(|(handle, _)| handle.clone())
            .collect();

        handles
            .iter()
            .filter_map(|handle| kept.remove(handle))
            .map(|entry| entry.path)
            .collect()
    });

    for path in removed {
        let _ = std::fs::remove_file(path);
    }
}

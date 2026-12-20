use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub type Emptied = Arc<dyn Fn() + Send + Sync>;

struct Slot {
    open: bool,
    generation: u64,
    next: u64,
    held: BTreeMap<u64, String>,
    emptied: Option<Emptied>,
}

static SLOT: Mutex<Slot> = Mutex::new(Slot {
    open: false,
    generation: 0,
    next: 1,
    held: BTreeMap::new(),
    emptied: None,
});

fn slot() -> std::sync::MutexGuard<'static, Slot> {
    SLOT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn emptied_if_done(mut guard: std::sync::MutexGuard<'static, Slot>) {
    if !guard.open || !guard.held.is_empty() {
        return;
    }

    guard.open = false;
    let emptied = guard.emptied.take();
    drop(guard);

    if let Some(emptied) = emptied {
        emptied();
    }
}

pub fn open(emptied: Emptied) -> u64 {
    let mut guard = slot();
    guard.generation += 1;
    guard.open = true;
    guard.held.clear();
    guard.emptied = Some(emptied);
    guard.generation
}

pub fn settle() {
    emptied_if_done(slot());
}

pub fn close(generation: u64) {
    let mut guard = slot();

    if guard.generation != generation {
        return;
    }

    guard.open = false;
    guard.held.clear();
    guard.emptied = None;
}

pub fn hold(plugin: &str) -> Option<u64> {
    let mut guard = slot();

    if !guard.open {
        return None;
    }

    let token = guard.next;
    guard.next += 1;
    guard.held.insert(token, plugin.to_owned());

    Some(token)
}

pub fn release(plugin: &str, token: u64) -> bool {
    let mut guard = slot();
    let owned = guard.held.get(&token).is_some_and(|owner| owner == plugin);

    if owned {
        guard.held.remove(&token);
        emptied_if_done(guard);
    }

    owned
}

pub fn forget(plugin: &str) {
    let mut guard = slot();
    guard.held.retain(|_, owner| owner != plugin);
    emptied_if_done(guard);
}

pub fn held() -> usize {
    slot().held.len()
}

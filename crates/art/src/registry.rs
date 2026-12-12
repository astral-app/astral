use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard};

use crate::method::ArtMethod;

#[derive(Default)]
struct Hooks {
    backups: HashMap<ArtMethod, ArtMethod>,
    targets: HashMap<ArtMethod, ArtMethod>,
    statics: HashMap<usize, Vec<ArtMethod>>,
}

type EntryPoints = Vec<(ArtMethod, usize)>;

static HOOKS: RwLock<Option<Hooks>> = RwLock::new(None);
static MOVED: Mutex<Vec<(ArtMethod, ArtMethod)>> = Mutex::new(Vec::new());
static SAVED: Mutex<Vec<Saved>> = Mutex::new(Vec::new());

struct Saved {
    thread: usize,
    class: usize,
    entries: EntryPoints,
}

fn hooks() -> RwLockReadGuard<'static, Option<Hooks>> {
    HOOKS.read().unwrap_or_else(PoisonError::into_inner)
}

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn backup_of(target: ArtMethod) -> Option<ArtMethod> {
    hooks().as_ref()?.backups.get(&target).copied()
}

pub fn target_of(backup: ArtMethod) -> Option<ArtMethod> {
    hooks().as_ref()?.targets.get(&backup).copied()
}

pub struct Record {
    pub target: ArtMethod,
    pub backup: ArtMethod,
    pub target_class: usize,
    pub hooker_class: usize,
}

pub fn record(record: &Record) {
    {
        let mut hooks = HOOKS.write().unwrap_or_else(PoisonError::into_inner);
        let hooks = hooks.get_or_insert_default();
        hooks.backups.insert(record.target, record.backup);
        hooks.targets.insert(record.backup, record.target);

        for (class, method) in [
            (record.target_class, record.target),
            (record.hooker_class, record.backup),
        ] {
            if class != 0 && method.is_static() {
                hooks.statics.entry(class).or_default().push(method);
            }
        }
    }
    locked(&MOVED).push((record.target, record.backup));
}

pub fn take_moved() -> Vec<(ArtMethod, ArtMethod)> {
    std::mem::take(&mut *locked(&MOVED))
}

pub fn save_entry_points(class: usize, thread: usize) {
    if class == 0 {
        return;
    }

    let entries: EntryPoints = hooks()
        .as_ref()
        .and_then(|hooks| hooks.statics.get(&class))
        .into_iter()
        .flatten()
        .map(|method| (*method, method.entry_point()))
        .collect();

    if !entries.is_empty() {
        locked(&SAVED).push(Saved {
            thread,
            class,
            entries,
        });
    }
}

#[derive(Clone, Copy)]
pub enum Scope {
    Class(usize),
    Thread(usize),
}

pub fn restore_entry_points(scope: Scope) {
    let mut restored = Vec::new();
    locked(&SAVED).retain_mut(|saved| {
        let matches = match scope {
            Scope::Class(class) => saved.class == class,
            Scope::Thread(thread) => saved.thread == thread,
        };

        if matches {
            restored.append(&mut saved.entries);
        }

        !matches
    });

    for (method, saved) in restored {
        let updated = method.entry_point();
        method.set_entry_point(saved);

        if updated != saved
            && let Some(backup) = backup_of(method)
        {
            backup.set_entry_point(updated);
        }
    }
}

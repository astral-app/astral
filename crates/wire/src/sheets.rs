use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};

use super::fast_map::HashMap;

const SHEET_KIND: &str = "sheet";
const IDENTIFIER_DEPTH: usize = 6;
const MAX_OPEN: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetChange {
    pub node: i32,
    pub opened: bool,
    pub identifier: String,
}

#[derive(Default)]
struct Sheets {
    created: Vec<i32>,
    removed: Vec<i32>,
    open: HashMap<i32, String>,
}

static SHEETS: Mutex<Option<Sheets>> = Mutex::new(None);
static LISTENER: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

fn with_sheets<T>(work: impl FnOnce(&mut Sheets) -> T) -> Option<T> {
    let mut guard = SHEETS.lock().ok()?;
    Some(work(guard.get_or_insert_with(Sheets::default)))
}

pub fn on_sheet_change(listener: fn(SheetChange)) {
    LISTENER.store(listener as *mut (), Ordering::Release);
}

pub fn is_sheet(kind: &str) -> bool {
    kind == SHEET_KIND
}

pub fn note_created(node: i32) {
    with_sheets(|sheets| sheets.created.push(node));
}

pub fn note_removed(node: i32) {
    with_sheets(|sheets| sheets.removed.push(node));
}

pub fn open_sheets() -> Vec<(i32, String)> {
    with_sheets(|sheets| {
        let mut open: Vec<(i32, String)> = sheets
            .open
            .iter()
            .map(|(node, identifier)| (*node, identifier.clone()))
            .collect();
        open.sort_unstable();
        open
    })
    .unwrap_or_default()
}

fn first_identifier(node: i32) -> String {
    let mut level = vec![node];

    for _ in 0..IDENTIFIER_DEPTH {
        let mut next = Vec::new();

        for current in level {
            if let Some(record) = super::children::node_record(current)
                && !record.identifier.is_empty()
            {
                return record.identifier;
            }

            next.extend(super::children::discord_children(current));
        }

        if next.is_empty() {
            break;
        }

        level = next;
    }

    String::new()
}

fn settle() -> Vec<SheetChange> {
    let Some((created, removed)) = with_sheets(|sheets| {
        (
            core::mem::take(&mut sheets.created),
            core::mem::take(&mut sheets.removed),
        )
    }) else {
        return Vec::new();
    };

    let mut changes = Vec::new();

    for node in removed {
        if let Some(identifier) = with_sheets(|sheets| sheets.open.remove(&node)).flatten() {
            changes.push(SheetChange {
                node,
                opened: false,
                identifier,
            });
        }
    }

    for node in created {
        if super::children::node_record(node).is_none() {
            continue;
        }

        let identifier = first_identifier(node);
        let kept = with_sheets(|sheets| {
            if sheets.open.len() >= MAX_OPEN {
                return false;
            }

            sheets.open.insert(node, identifier.clone());
            true
        })
        .unwrap_or(false);

        if kept {
            changes.push(SheetChange {
                node,
                opened: true,
                identifier,
            });
        }
    }

    changes
}

pub fn deliver_changes() {
    let changes = settle();

    if changes.is_empty() {
        return;
    }

    let listener = LISTENER.load(Ordering::Acquire);

    if listener.is_null() {
        return;
    }

    let listener: fn(SheetChange) = unsafe { core::mem::transmute(listener) };

    for change in changes {
        listener(change);
    }
}

pub fn reset() {
    with_sheets(|sheets| *sheets = Sheets::default());
}

use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use super::decorate::wire_observe_removals;
use super::format::{MAX_SPANS, Span, known_operations, known_until, spans_of, wire_scan};
use super::index;
use super::out::Out;
use super::tag::Op;

pub const MOST_BAD_PIECES: u8 = 3;

pub type StageRun = unsafe fn(*const u8, *const Span, usize, *mut Out, *mut c_int, usize);

pub type PassRun = unsafe fn(*const u8, usize, *mut Span, *mut usize, *mut usize) -> *mut u8;

unsafe extern "C" {
    fn free(pointer: *mut c_void);
}

/// How often what a step wrote couldn't be read, and whether the step is off for that.
pub struct Health {
    pub name: &'static str,
    bad_pieces: AtomicU8,
}

static TURNED_OFF: OnceLock<fn(&'static str)> = OnceLock::new();

pub fn on_turned_off(listener: fn(&'static str)) {
    let _ = TURNED_OFF.set(listener);
}

impl Health {
    const fn new(name: &'static str) -> Self {
        Health {
            name,
            bad_pieces: AtomicU8::new(0),
        }
    }

    pub fn bad_pieces(&self) -> u32 {
        u32::from(self.bad_pieces.load(Ordering::Relaxed))
    }

    pub fn is_off(&self) -> bool {
        self.bad_pieces.load(Ordering::Relaxed) >= MOST_BAD_PIECES
    }

    pub fn turn_off(&self) {
        self.bad_pieces.store(MOST_BAD_PIECES, Ordering::Relaxed);
    }

    fn note_bad_piece(&self) {
        let count = self
            .bad_pieces
            .load(Ordering::Relaxed)
            .saturating_add(1)
            .min(MOST_BAD_PIECES);
        self.bad_pieces.store(count, Ordering::Relaxed);
        astral_base::log::write_host(&format!(
            "phoenix: dropped unreadable changes of the step \"{}\" ({count} of {MOST_BAD_PIECES})",
            self.name
        ));

        if count == MOST_BAD_PIECES
            && let Some(listener) = TURNED_OFF.get()
        {
            listener(self.name);
        }
    }
}

/// A step that only adds operations after the batch.
pub struct Stage {
    pub health: Health,
    run: StageRun,
}

/// A step that writes the whole batch again.
pub struct Pass {
    pub health: Health,
    run: PassRun,
}

/// A scanned batch and the operations in it.
pub struct Scanned {
    pub bytes: *const u8,
    pub length: usize,
    pub spans: *const Span,
    pub count: usize,
}

fn created_nodes(batch: &Scanned) -> impl Iterator<Item = i32> {
    spans_of(batch.spans, batch.count)
        .iter()
        .filter(|span| span.op == Op::Create)
        .map(|span| span.id)
}

impl Stage {
    pub const fn new(name: &'static str, run: StageRun) -> Self {
        Stage {
            health: Health::new(name),
            run,
        }
    }

    unsafe fn run_on(&self, batch: &Scanned, out: &mut Out, changed: &mut c_int) {
        unsafe {
            (self.run)(
                batch.bytes,
                batch.spans,
                batch.count,
                out,
                changed,
                batch.length,
            )
        };
    }

    /// Adds what this step writes, or nothing if it can't be read.
    pub unsafe fn add(&self, batch: &Scanned, out: &mut Out, changed: &mut c_int) {
        if self.health.is_off() {
            return;
        }

        let start = out.length;
        let changed_before = *changed;
        unsafe { self.run_on(batch, out, changed) };

        if out.failed == 0 && out.length == start && *changed == changed_before {
            return;
        }

        let holds_batch = changed_before == 0 && *changed != 0;

        let piece_start = if holds_batch {
            start + batch.length
        } else {
            start
        };

        let piece = out.written().get(piece_start..).unwrap_or_default();
        let is_complete = out.length >= piece_start && (*changed != 0 || piece.is_empty());

        if out.failed == 0 && is_complete && known_operations(piece) {
            return;
        }

        let nodes: Vec<i32> = created_nodes(batch).chain(known_until(piece)).collect();
        let ran_out_of_memory = out.failed != 0;
        out.failed = 0;
        out.length = start;
        *changed = changed_before;
        unsafe { self.forget(&nodes) };

        if !ran_out_of_memory {
            self.health.note_bad_piece();
        }
    }

    unsafe fn forget(&self, nodes: &[i32]) {
        let mut removal = Out::batch();
        removal.remove(nodes);
        let mut spans = vec![Span::default(); MAX_SPANS];
        let mut count = 0;

        if removal.failed == 0
            && unsafe {
                wire_scan(
                    removal.bytes,
                    removal.length,
                    spans.as_mut_ptr(),
                    &mut count,
                )
            } == 0
        {
            let batch = Scanned {
                bytes: removal.bytes,
                length: removal.length,
                spans: spans.as_ptr(),
                count,
            };

            let mut ignored = Out::default();
            let mut changed = 1;

            unsafe {
                self.run_on(&batch, &mut ignored, &mut changed);
                wire_observe_removals(
                    batch.bytes,
                    batch.spans,
                    batch.count,
                    &mut ignored,
                    &mut changed,
                    batch.length,
                );
            }

            ignored.discard();
        }

        index::forget(spans.as_ptr());
        removal.discard();
    }
}

impl Pass {
    pub const fn new(name: &'static str, run: PassRun) -> Self {
        Pass {
            health: Health::new(name),
            run,
        }
    }

    /// The batch as this step wrote it, or nothing if it changed nothing or can't be read.
    pub unsafe fn rewritten(
        &self,
        batch: &[u8],
        spans: *mut Span,
        count: &mut usize,
        unknown: Option<u8>,
    ) -> Option<(*mut u8, usize)> {
        if self.health.is_off() {
            return None;
        }

        let mut length = 0;
        let bytes = unsafe { (self.run)(batch.as_ptr(), batch.len(), spans, count, &mut length) };

        if bytes.is_null() {
            return None;
        }

        let written = unsafe { core::slice::from_raw_parts(bytes, length) };

        if super::format::ending(written) == Some(unknown) {
            return Some((bytes, length));
        }

        unsafe {
            free(bytes.cast());
            wire_scan(batch.as_ptr(), batch.len(), spans, count);
        }

        self.health.note_bad_piece();

        None
    }
}

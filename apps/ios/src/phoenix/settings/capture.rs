use std::sync::atomic::Ordering;

use dispatch2::DispatchQueue;

use super::{CAPTURE, CAPTURED, MAX_CAPTURED, state_path};

fn capture_named(batch: Vec<u8>, sequence: usize, suffix: &'static str) {
    let Some((directory, queue)) = CAPTURE.get() else {
        return;
    };

    let path = format!("{directory}/{sequence:04}{suffix}");
    queue.exec_async(move || {
        let _ = std::fs::write(path, batch);
    });
}

fn capture_property_names() {
    let Some((directory, queue)) = CAPTURE.get() else {
        return;
    };

    let path = format!("{directory}/{}", astral_core::wire::properties::NAMES_FILE);
    let names = astral_core::wire::properties::names_json();
    queue.exec_async(move || {
        let _ = std::fs::write(path, names);
    });
}

pub(super) fn capture(batch: &[u8]) -> usize {
    if CAPTURE.get().is_none() || CAPTURED.load(Ordering::Relaxed) >= MAX_CAPTURED {
        return 0;
    }

    let sequence = CAPTURED.fetch_add(1, Ordering::Relaxed) + 1;

    if sequence == 1 {
        capture_property_names();
    }

    capture_named(batch.to_vec(), sequence, ".bin");

    sequence
}

pub(super) fn capture_rewrite(bytes: &[u8], sequence: usize) {
    if sequence != 0 {
        capture_named(bytes.to_vec(), sequence, ".bin.out");
    }
}

pub(super) fn start_capture() {
    if !std::path::Path::new(&state_path("capture-wire")).exists() {
        return;
    }

    let directory = state_path("wire");
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::create_dir_all(&directory);
    let _ = CAPTURE.set((
        directory,
        DispatchQueue::new("app.astral.wire-capture", None),
    ));
}

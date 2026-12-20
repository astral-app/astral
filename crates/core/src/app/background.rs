use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::lua::host::background_holds as holds;

pub const DEADLINE: Duration = Duration::from_secs(25);

pub type Finish = Box<dyn FnOnce() + Send>;

static PLATFORM_LAUNCH: OnceLock<fn() -> bool> = OnceLock::new();

pub fn set_platform_launch(launch: fn() -> bool) {
    let _ = PLATFORM_LAUNCH.set(launch);
}

pub fn launch_platform_task() -> Option<bool> {
    PLATFORM_LAUNCH.get().map(|launch| launch())
}

pub fn once(finish: Finish) -> Arc<dyn Fn() + Send + Sync> {
    let finish = Mutex::new(Some(finish));

    Arc::new(move || {
        let taken = finish
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();

        if let Some(finish) = taken {
            finish();
        }
    })
}

fn after_parts(parts: usize, finish: Arc<dyn Fn() + Send + Sync>) -> Arc<dyn Fn() + Send + Sync> {
    let remaining = AtomicUsize::new(parts);

    Arc::new(move || {
        if remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
            finish();
        }
    })
}

pub fn refresh(finish: impl FnOnce() + Send + 'static) {
    let finish = once(Box::new(finish));
    let part_done = after_parts(2, finish.clone());
    let holds_done = part_done.clone();
    let slot = holds::open(Arc::new(move || holds_done()));
    crate::lua::host::emit_event("background.refresh");

    let catalog_done = part_done.clone();
    let started = crate::settings::pages::refresh_catalog_in_background(
        super::now_seconds(),
        Arc::new(move || catalog_done()),
    );

    if !started {
        part_done();
    }

    holds::settle();
    crate::support::executor::after(DEADLINE, move || {
        holds::close(slot);
        finish();
    });
}

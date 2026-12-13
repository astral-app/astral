use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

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

pub fn refresh(finish: impl FnOnce() + Send + 'static) {
    let finish = once(Box::new(finish));
    crate::lua::host::emit_event("background.refresh");

    let finished = finish.clone();
    let started = crate::settings::pages::refresh_catalog_in_background(
        super::now_seconds(),
        Arc::new(move || finished()),
    );

    if !started {
        finish();
        return;
    }

    crate::support::executor::spawn(move || {
        std::thread::sleep(DEADLINE);
        finish();
    });
}

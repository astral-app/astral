use core::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

use arc_swap::ArcSwapOption;

pub const DEBUG: c_int = 0;
pub const INFO: c_int = 1;
pub const WARNING: c_int = 2;
pub const ERROR: c_int = 3;
pub const DEFAULT_CATEGORY: &str = "default";

pub type LogCallback = unsafe fn(*mut c_void, c_int, *const c_char, usize, *const c_char, usize);

pub type SystemLogCallback = unsafe fn(*mut c_void, c_int, *const c_char, usize);
pub type Release = unsafe fn(*mut c_void);

struct Sink<F> {
    callback: F,
    context: *mut c_void,
    release: Option<Release>,
}

unsafe impl<F> Send for Sink<F> {}

unsafe impl<F> Sync for Sink<F> {}

impl<F> Drop for Sink<F> {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            unsafe { release(self.context) };
        }
    }
}

static SINK: ArcSwapOption<Sink<LogCallback>> = ArcSwapOption::const_empty();
static HOST_WRITER: OnceLock<fn(&str)> = OnceLock::new();

pub fn set_host_writer(writer: fn(&str)) {
    let _ = HOST_WRITER.set(writer);
}

pub fn write_host(line: &str) {
    if let Some(writer) = HOST_WRITER.get() {
        writer(line);
    }
}

fn current<F>(slot: &ArcSwapOption<Sink<F>>) -> Option<std::sync::Arc<Sink<F>>> {
    slot.load_full()
}

fn replace<F>(slot: &ArcSwapOption<Sink<F>>, sink: Option<Sink<F>>) {
    drop(slot.swap(sink.map(std::sync::Arc::new)));
}

pub fn log(level: c_int, category: &str, message: &str) {
    if let Some(sink) = current(&SINK) {
        let message = crate::secret_mask::mask(message);

        unsafe {
            (sink.callback)(
                sink.context,
                level,
                category.as_ptr().cast(),
                category.len(),
                message.as_ptr().cast(),
                message.len(),
            )
        };
    }
}

pub unsafe fn astral_set_log_sink(
    callback: Option<LogCallback>,
    context: *mut c_void,
    release: Option<Release>,
) {
    replace(
        &SINK,
        callback.map(|callback| Sink {
            callback,
            context,
            release,
        }),
    );
}

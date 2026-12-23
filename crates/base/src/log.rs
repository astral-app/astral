use core::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

use arc_swap::ArcSwapOption;

use crate::bridge::{AstralRustString, bytes};

pub const DEBUG: c_int = 0;
pub const INFO: c_int = 1;
pub const WARNING: c_int = 2;
pub const ERROR: c_int = 3;
pub const DEFAULT_CATEGORY: &str = "default";

const CATEGORIES: [&str; 12] = [
    "default",
    "runtime",
    "updater",
    "themes",
    "fonts",
    "plugins",
    "settings",
    "toolbox",
    "hooks",
    "filesystem",
    "utilities",
    "debugger",
];

pub type LogCallback =
    unsafe extern "C" fn(*mut c_void, c_int, *const c_char, usize, *const c_char, usize);

pub type SystemLogCallback = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, usize);
pub type Release = unsafe extern "C" fn(*mut c_void);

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
static SYSTEM_SINK: ArcSwapOption<Sink<SystemLogCallback>> = ArcSwapOption::const_empty();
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

pub fn write_system(level: c_int, line: &[u8]) {
    if let Some(sink) = current(&SYSTEM_SINK) {
        let line = crate::secret_mask::mask_bytes(line);
        unsafe { (sink.callback)(sink.context, level, line.as_ptr().cast(), line.len()) };
    }
}

pub fn is_category(category: &[u8]) -> bool {
    CATEGORIES.iter().any(|known| known.as_bytes() == category)
}

pub fn level_from_index(index: c_int) -> c_int {
    if matches!(index, DEBUG | WARNING | ERROR) {
        index
    } else {
        INFO
    }
}

pub fn format_line(category: &[u8], message: &[u8]) -> Vec<u8> {
    let mut line = Vec::with_capacity(category.len() + message.len() + 3);
    line.push(b'[');
    line.extend_from_slice(category);
    line.extend_from_slice(b"] ");
    line.extend_from_slice(message);

    line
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

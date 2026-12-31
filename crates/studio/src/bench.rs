use astral_core::lua::host::{self as lua_host, Config};
use std::sync::Mutex;

static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn bytes<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if pointer.is_null() || length == 0 {
        return &[];
    }

    unsafe { std::slice::from_raw_parts(pointer, length) }
}

#[unsafe(no_mangle)]
extern "C" fn bench_alloc(size: usize) -> *mut u8 {
    let mut buffer = vec![0u8; size.max(1)];
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
unsafe extern "C" fn bench_free(pointer: *mut u8, size: usize) {
    if !pointer.is_null() {
        drop(unsafe { Vec::from_raw_parts(pointer, size.max(1), size.max(1)) });
    }
}

#[unsafe(no_mangle)]
extern "C" fn bench_start(root: *const u8, length: usize) -> u32 {
    astral_data::give_to_app();
    let root = String::from_utf8_lossy(bytes(root, length)).into_owned();
    let settings = format!("{root}/settings.toml");

    let handle = unsafe {
        astral_core::settings::store::astral_settings_open(
            settings.as_ptr().cast(),
            settings.len(),
            0,
        )
    };

    if let Some(mut store) = unsafe { astral_core::settings::store::store(handle) } {
        store.set("astral", "developer-mode", serde_json::Value::Bool(true));
    }

    lua_host::start(
        vec![format!("{root}/plugins")],
        handle,
        true,
        Config {
            storage_path: ":memory:".to_owned(),
            ..Config::default()
        },
    );
    astral_core::app::install_decorators();
    lua_host::plugin_list().as_array().map_or(0, Vec::len) as u32
}

#[unsafe(no_mangle)]
extern "C" fn bench_rewrite(batch: *const u8, length: usize) -> i32 {
    let changed = astral_core::app::rewrite(bytes(batch, length));
    let size = changed.as_ref().map_or(-1, |output| output.len() as i32);

    if let Some(output) = changed {
        *OUTPUT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = output;
    }

    size
}

#[unsafe(no_mangle)]
extern "C" fn bench_pump() {
    astral_core::support::executor::run_due();
    astral_core::lua::host::timers::fire_due();
}

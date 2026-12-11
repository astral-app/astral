use core::ffi::{CStr, c_char, c_void};
use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use astral_core::app::bridge_discovery::{self, Found};
use astral_core::app::host::Reply;
use block2::{DynBlock, RcBlock};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::runtime::Bool;

const SERVICE: &CStr = c"_astral-bridge._tcp";
const BRIDGE_KEY: &CStr = c"bridge";
const FALLBACK_KEY: &CStr = c"fallback";

unsafe extern "C" {
    fn nw_browse_descriptor_create_bonjour_service(
        kind: *const c_char,
        domain: *const c_char,
    ) -> *mut c_void;
    fn nw_browse_descriptor_set_include_txt_record(descriptor: *mut c_void, include: bool);
    fn nw_parameters_create() -> *mut c_void;
    fn nw_browser_create(descriptor: *mut c_void, parameters: *mut c_void) -> *mut c_void;
    fn nw_browser_set_queue(browser: *mut c_void, queue: &DispatchQueue);
    fn nw_browser_set_browse_results_changed_handler(
        browser: *mut c_void,
        handler: &DynBlock<dyn Fn(*mut c_void, *mut c_void, Bool)>,
    );
    fn nw_browser_start(browser: *mut c_void);
    fn nw_browser_cancel(browser: *mut c_void);
    fn nw_browse_result_copy_endpoint(result: *mut c_void) -> *mut c_void;
    fn nw_endpoint_get_bonjour_service_name(endpoint: *mut c_void) -> *const c_char;
    fn nw_browse_result_copy_txt_record_object(result: *mut c_void) -> *mut c_void;
    fn nw_txt_record_access_key(
        record: *mut c_void,
        key: *const c_char,
        access: &DynBlock<dyn Fn(*const c_char, i32, *const u8, usize) -> Bool>,
    ) -> bool;
    fn nw_release(object: *mut c_void);
}

static BROWSER: Mutex<usize> = Mutex::new(0);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static RESULTS: Mutex<BTreeMap<String, Found>> = Mutex::new(BTreeMap::new());

fn service_name(result: *mut c_void) -> Option<String> {
    let endpoint = unsafe { nw_browse_result_copy_endpoint(result) };

    if endpoint.is_null() {
        return None;
    }

    let name = unsafe { nw_endpoint_get_bonjour_service_name(endpoint) };
    let name = (!name.is_null()).then(|| {
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    });
    unsafe { nw_release(endpoint) };

    name
}

fn text_value(record: *mut c_void, key: &CStr) -> String {
    let value = Arc::new(Mutex::new(String::new()));
    let written = Arc::clone(&value);
    let access = RcBlock::new(
        move |_: *const c_char, _: i32, bytes: *const u8, length: usize| {
            if !bytes.is_null() {
                let read = unsafe { core::slice::from_raw_parts(bytes, length) };
                *written
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    String::from_utf8_lossy(read).into_owned();
            }

            Bool::YES
        },
    );
    unsafe { nw_txt_record_access_key(record, key.as_ptr(), &access) };
    drop(access);

    value
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn found(result: *mut c_void) -> Option<Found> {
    let name = service_name(result)?;
    let record = unsafe { nw_browse_result_copy_txt_record_object(result) };

    if record.is_null() {
        return None;
    }

    let (bridge, fallback) = (
        text_value(record, BRIDGE_KEY),
        text_value(record, FALLBACK_KEY),
    );
    unsafe { nw_release(record) };

    (!bridge.is_empty()).then_some(Found {
        name,
        bridge,
        fallback,
    })
}

fn changed(old: *mut c_void, new: *mut c_void, complete: bool) {
    let mut results = RESULTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if !old.is_null()
        && let Some(name) = service_name(old)
    {
        results.remove(&name);
    }

    if !new.is_null()
        && let Some(found) = found(new)
    {
        results.insert(found.name.clone(), found);
    }

    let list: Vec<Found> = results.values().cloned().collect();
    drop(results);

    if complete && bridge_discovery::set_found(list) {
        astral_core::settings::navigator::refresh();
    }
}

fn stop() {
    let mut browser = BROWSER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if *browser != 0 {
        let running = *browser as *mut c_void;
        unsafe {
            nw_browser_cancel(running);
            nw_release(running);
        }
        *browser = 0;
    }
}

fn start(seconds: u64) {
    stop();
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;

    let descriptor =
        unsafe { nw_browse_descriptor_create_bonjour_service(SERVICE.as_ptr(), core::ptr::null()) };

    if descriptor.is_null() {
        return;
    }

    unsafe { nw_browse_descriptor_set_include_txt_record(descriptor, true) };
    let parameters = unsafe { nw_parameters_create() };
    let browser = unsafe { nw_browser_create(descriptor, parameters) };
    unsafe {
        nw_release(descriptor);
        nw_release(parameters);
    }

    if browser.is_null() {
        return;
    }

    let handler = RcBlock::new(|old: *mut c_void, new: *mut c_void, complete: Bool| {
        changed(old, new, complete.as_bool());
    });
    unsafe {
        nw_browser_set_queue(browser, DispatchQueue::main());
        nw_browser_set_browse_results_changed_handler(browser, &handler);
        nw_browser_start(browser);
    }
    *BROWSER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = browser as usize;

    if let Ok(when) = DispatchTime::try_from(Duration::from_secs(seconds)) {
        let _ = DispatchQueue::main().after(when, move || {
            if GENERATION.load(Ordering::Relaxed) == generation {
                stop();
            }
        });
    }
}

pub fn browse(seconds: u64) -> Reply {
    DispatchQueue::main().exec_async(move || start(seconds));

    Reply::Done
}

use core::ffi::{c_char, c_int, c_void};
use core::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use astral_core::app;
use astral_core::app::guest_event::{self, Remaining};

use astral_core::diagnostics::locate::{
    AstralImageView, astral_locate_host_vtable, astral_read_property_names, guest_vtable,
    hook_points,
};

use astral_core::diagnostics::open_tables;
use astral_core::wire::{host_calls, host_names, host_send, properties, send_event};
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use serde_json::json;

use crate::phoenix::host_call;
use crate::runtime::shared::Sendable;

use super::rewrite::{empty_buffer, is_batch, rewrite_batch, take_buffer, wait_for_plugins};
use super::route::set_route;
use super::timings::{record_moment_now, record_timing, rounded};

use super::{
    FAST_ATTEMPTS, FAST_RETRY, GUEST_DISPATCH_ORIGINAL, GuestDispatch, HOST_CALL_ATTEMPTS,
    HOST_CALL_SLOT, HOST_CALLBACKS, HOST_CONTEXT, HOST_ORIGINAL, HOST_VTABLE_ORIGINAL,
    HOST_VTABLE_WORDS, HostAnswer, HostCall, HostVtableCall, LOAD_COMMAND_SEGMENT_64, LOCK,
    MACH_HEADER_64_SIZE, NO_ANSWER, PROPERTY_CAPACITY, PROPERTY_STORAGE, ROUTE, SLOW_RETRY,
    VTABLE_ATTEMPTS, VTABLE_RETRY, hooks_path, log, phoenix_uuid,
};

const HOST_VTABLE_CACHE: &str = "host_vtable";
const GUEST_VTABLE_CACHE: &str = "guest_vtable";
const GUEST_DISPATCH_SLOT: usize = 4;

fn image_view(image: *const c_void) -> AstralImageView {
    AstralImageView {
        image: image.cast(),
        length: 0,
        slide: 0,
        file: 0,
    }
}

pub(super) fn locate_hook_points(image: *const c_void) -> (u64, u64) {
    let uuid = phoenix_uuid();
    let path = hooks_path();

    if !uuid.is_empty()
        && let Some(points) = app::hook_cache::hook_points(&path, &uuid)
    {
        return points;
    }

    let (ops_arrived, host_call) = hook_points(&image_view(image));

    if ops_arrived != 0 && !uuid.is_empty() {
        app::hook_cache::remember_hook_points(&path, &uuid, ops_arrived, host_call);
    }

    (ops_arrived, host_call)
}

pub(super) fn host_original() -> Option<HostCall> {
    let address = HOST_ORIGINAL.load(Ordering::Acquire);

    (address != 0).then(|| unsafe { core::mem::transmute::<usize, HostCall>(address) })
}

fn guest_dispatch_original() -> Option<GuestDispatch> {
    let address = GUEST_DISPATCH_ORIGINAL.load(Ordering::Acquire);

    (address != 0).then(|| unsafe { core::mem::transmute::<usize, GuestDispatch>(address) })
}

pub(super) fn host_vtable_original() -> Option<HostVtableCall> {
    let address = HOST_VTABLE_ORIGINAL.load(Ordering::Acquire);

    (address != 0).then(|| unsafe { core::mem::transmute::<usize, HostVtableCall>(address) })
}

pub(super) fn frame_of<'a>(frame: *const u8, length: usize) -> &'a [u8] {
    if frame.is_null() || length == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(frame, length) }
    }
}

unsafe extern "C" fn intercept_host_call(
    context: *mut c_void,
    frame: *const u8,
    length: usize,
    result: *mut c_void,
) -> bool {
    wait_for_plugins();

    let Some(original) = host_original() else {
        return false;
    };

    let bytes = frame_of(frame, length);

    if host_vtable_original().is_some() || !is_batch(bytes) {
        return unsafe { original(context, frame, length, result) };
    }

    LOCK.held(|| HOST_CONTEXT.store(context, Ordering::Release));

    rewrite_batch(bytes, |forwarded| unsafe {
        original(context, forwarded.as_ptr(), forwarded.len(), result)
    })
}

pub(super) fn resolve_properties(image: *const c_void) -> Option<String> {
    let names: &'static mut [*const c_char] =
        Box::leak(vec![core::ptr::null(); PROPERTY_CAPACITY].into_boxed_slice());
    let storage: &'static mut [c_char] = Box::leak(vec![0; PROPERTY_STORAGE].into_boxed_slice());
    let view = image_view(image);
    let started = Instant::now();

    let count = unsafe {
        astral_read_property_names(
            &view,
            names.as_mut_ptr(),
            PROPERTY_CAPACITY,
            storage.as_mut_ptr(),
            PROPERTY_STORAGE,
        )
    };

    if count == 0 {
        return Some("property-table-not-found".into());
    }

    let resolution = unsafe { properties::astral_wire_resolve_properties(names.as_ptr(), count) };
    app::log_absent_properties(&resolution);
    let known: Vec<String> = properties::all_names()
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
    guest_event::remember(&known);

    if let Some(name) = resolution.refusal() {
        return Some(format!("property-missing:{name}"));
    }

    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    record_timing("propertiesMs", json!(rounded(elapsed)));
    log(&format!(
        "phoenix: {count} view properties resolved in {elapsed:.1} ms"
    ));

    None
}

unsafe extern "C" fn intercept_host_vtable_call(
    callbacks: *mut c_void,
    frame: *const u8,
    length: usize,
) -> HostAnswer {
    HOST_CALLBACKS.store(callbacks, Ordering::Release);

    let Some(original) = host_vtable_original() else {
        return HostAnswer {
            capacity: NO_ANSWER,
            bytes: core::ptr::null_mut(),
            length: 0,
        };
    };

    let forward = |bytes: &[u8]| unsafe { original(callbacks, bytes.as_ptr(), bytes.len()) };
    let bytes = frame_of(frame, length);

    if is_batch(bytes) {
        wait_for_plugins();
        return rewrite_batch(bytes, forward);
    }

    if bytes.len() >= 16 && bytes[0] == 1 {
        if unsafe { host_calls::astral_host_call_claimed(frame, length) } != 0 {
            return HostAnswer {
                capacity: NO_ANSWER,
                bytes: core::ptr::null_mut(),
                length: 0,
            };
        }

        let mut call = empty_buffer();

        if unsafe { host_calls::astral_host_call_rewrite(frame, length, &mut call) } != 0 {
            let rewritten = take_buffer(&mut call);
            return forward(&rewritten);
        }
    }

    unsafe { original(callbacks, frame, length) }
}

fn cached_offset(image: *const c_void, name: &str, locate: fn(&AstralImageView) -> u64) -> u64 {
    let uuid = phoenix_uuid();
    let path = hooks_path();

    if !uuid.is_empty()
        && let Some(found) = app::hook_cache::offsets(&path, &uuid, name)
    {
        return found[0];
    }

    let offset = locate(&image_view(image));

    if !uuid.is_empty() {
        app::hook_cache::remember_offsets(&path, &uuid, name, &[offset]);
    }

    offset
}

unsafe extern "C" fn intercept_guest_dispatch(
    guest: *mut c_void,
    bytes: *const u8,
    length: usize,
    context: *mut c_void,
) -> *mut c_void {
    let Some(original) = guest_dispatch_original() else {
        return core::ptr::null_mut();
    };

    let remaining = if bytes.is_null() {
        Remaining::Everything
    } else {
        guest_event::filter(frame_of(bytes, length), guest_event::handle_beside_native)
    };

    let send = |frame: &[u8]| unsafe { original(guest, frame.as_ptr(), frame.len(), context) };

    let outcome = match remaining {
        Remaining::Everything => unsafe { original(guest, bytes, length, context) },
        Remaining::Nothing => core::ptr::null_mut(),
        Remaining::Only(kept) => send(&kept),
    };

    if !outcome.is_null() {
        return outcome;
    }

    guest_event::send_queued(|dispatch| Some(send(dispatch)).filter(|outcome| !outcome.is_null()))
        .unwrap_or(core::ptr::null_mut())
}

fn copied_vtable(vtable: usize) -> &'static mut [usize; HOST_VTABLE_WORDS] {
    let copy = Box::leak(Box::new([0; HOST_VTABLE_WORDS]));

    unsafe {
        core::ptr::copy_nonoverlapping(vtable as *const usize, copy.as_mut_ptr(), HOST_VTABLE_WORDS)
    };

    copy
}

/// The tables this Phoenix build leaves open to changes, as offsets into the image.
fn open_tables(image: *const c_void) -> Option<Range<usize>> {
    let commands = read_u32(image as usize + 20) as usize;
    let header = frame_of(image.cast(), MACH_HEADER_64_SIZE + commands);

    open_tables::place(header)
}

/// Puts `replacement` into a table that is open to changes. Without one, the caller looks for the objects using it.
fn replace_entry(image: *const c_void, vtable: usize, slot: usize, replacement: usize) -> bool {
    let entry = vtable + slot * size_of::<usize>();

    if !open_tables(image).is_some_and(|open| open.contains(&(entry - image as usize))) {
        return false;
    }

    unsafe { AtomicUsize::from_ptr(entry as *mut usize) }.store(replacement, Ordering::SeqCst);

    true
}

/// Lets addons send events, which the rerouted dispatch hands to Discord.
fn accept_events() {
    send_event::set_act_queue(Some(guest_event::queue_act));
    send_event::set_sender(Some(guest_event::queue));
}

fn install_guest_vtable(image: *const c_void) {
    let offset = cached_offset(image, GUEST_VTABLE_CACHE, |view| {
        guest_vtable(view).unwrap_or(0)
    });

    if offset == 0 {
        log("phoenix: guest vtable not found; view events stay unseen");
        return;
    }

    let vtable = image as usize + usize::try_from(offset).unwrap_or(0);
    let copy = copied_vtable(vtable);
    GUEST_DISPATCH_ORIGINAL.store(copy[GUEST_DISPATCH_SLOT], Ordering::Release);
    let replacement = intercept_guest_dispatch as *const () as usize;

    if replace_entry(image, vtable, GUEST_DISPATCH_SLOT, replacement) {
        log("phoenix: guest events rerouted in the open table");
        accept_events();
        return;
    }

    copy[GUEST_DISPATCH_SLOT] = replacement;

    for attempt in 0..VTABLE_ATTEMPTS {
        let swap = host_call::swap_host_vtable(vtable, copy.as_ptr() as usize, attempt % 5 == 4);

        if let Some((swapped, _)) = swap {
            log(&format!(
                "phoenix: guest events rerouted ({swapped} reference(s), attempt {})",
                attempt + 1
            ));
            accept_events();
            return;
        }

        std::thread::sleep(VTABLE_RETRY);
    }

    log("phoenix: guest reference not found; view events stay unseen");
}

/// Reroutes what the guest asks of the host and says whether that worked.
fn install_host_vtable(image: *const c_void) -> bool {
    let offset = cached_offset(image, HOST_VTABLE_CACHE, |view| unsafe {
        astral_locate_host_vtable(view)
    });

    if offset == 0 {
        log("phoenix: host callbacks vtable not found; astral cannot send host calls");
        return false;
    }

    let vtable = image as usize + usize::try_from(offset).unwrap_or(0);
    let copy = copied_vtable(vtable);
    HOST_VTABLE_ORIGINAL.store(copy[HOST_CALL_SLOT], Ordering::Release);
    let replacement = intercept_host_vtable_call as *const () as usize;

    if replace_entry(image, vtable, HOST_CALL_SLOT, replacement) {
        log("phoenix: host callbacks rerouted in the open table");
        return true;
    }

    copy[HOST_CALL_SLOT] = replacement;

    for attempt in 0..VTABLE_ATTEMPTS {
        let swap = host_call::swap_host_vtable(vtable, copy.as_ptr() as usize, attempt % 5 == 4);

        if let Some((swapped, callbacks)) = swap {
            HOST_CALLBACKS.store(callbacks, Ordering::Release);
            log(&format!(
                "phoenix: host callbacks rerouted ({swapped} reference(s), attempt {})",
                attempt + 1
            ));
            return true;
        }

        std::thread::sleep(VTABLE_RETRY);
    }

    log("phoenix: host callbacks reference not found; astral cannot send host calls");
    false
}

unsafe fn invoke_host_call(frame: *const u8, length: usize) -> c_int {
    let callbacks = HOST_CALLBACKS.load(Ordering::Acquire);

    if host_vtable_original().is_none() || callbacks.is_null() || frame.is_null() || length == 0 {
        return 0;
    }

    let call = frame_of(frame, length).to_vec();
    DispatchQueue::main().exec_async(move || {
        let callbacks = HOST_CALLBACKS.load(Ordering::Acquire);

        if let (false, Some(original)) = (callbacks.is_null(), host_vtable_original()) {
            unsafe { original(callbacks, call.as_ptr(), call.len()) };
        }
    });

    1
}

unsafe fn invoke_answered_host_call(frame: *const u8, length: usize, token: u64) -> c_int {
    let callbacks = HOST_CALLBACKS.load(Ordering::Acquire);

    if host_vtable_original().is_none() || callbacks.is_null() || frame.is_null() || length == 0 {
        return 0;
    }

    let call = frame_of(frame, length).to_vec();
    DispatchQueue::main().exec_async(move || {
        let callbacks = HOST_CALLBACKS.load(Ordering::Acquire);

        let answer = match (callbacks.is_null(), host_vtable_original()) {
            (false, Some(original)) => unsafe { original(callbacks, call.as_ptr(), call.len()) },
            _ => HostAnswer {
                capacity: NO_ANSWER,
                bytes: core::ptr::null_mut(),
                length: 0,
            },
        };

        deliver_answer(token, &answer);
    });
    1
}

fn deliver_answer(token: u64, answer: &HostAnswer) {
    if answer.capacity == NO_ANSWER || answer.bytes.is_null() {
        unsafe { host_send::astral_host_call_answered(token, core::ptr::null(), 0) };
        return;
    }

    unsafe { host_send::astral_host_call_answered(token, answer.bytes, answer.length) };

    if answer.capacity > 0 {
        unsafe { libc::free(answer.bytes.cast()) };
    }
}

fn resolve_host_names(image: *const c_void) -> bool {
    let started = Instant::now();
    let view = image_view(image);
    let count = unsafe { host_names::astral_host_names_resolve_image(&view) };
    record_timing("hostNames", json!(count));
    let rerouted = install_host_vtable(image);
    install_guest_vtable(image);

    if count != 0 {
        host_send::astral_host_calls_set_invoker(Some(invoke_host_call));
        host_send::astral_host_calls_set_answering_invoker(Some(invoke_answered_host_call));
    }

    log(&format!(
        "phoenix: {count} host names resolved in {:.1} ms",
        started.elapsed().as_secs_f64() * 1000.0
    ));

    rerouted
}

fn read_u32(address: usize) -> u32 {
    unsafe { core::ptr::read_unaligned(address as *const u32) }
}

fn text_segment_size(image: *const c_void) -> usize {
    let base = image as usize;
    let commands = read_u32(base + 16);
    let mut cursor = base + MACH_HEADER_64_SIZE;
    let mut size = 0;

    for _ in 0..commands {
        let command = read_u32(cursor);
        let command_size = read_u32(cursor + 4) as usize;
        let name = unsafe { core::slice::from_raw_parts((cursor + 8) as *const u8, 16) };

        if command == LOAD_COMMAND_SEGMENT_64 && name.starts_with(b"__TEXT\0") {
            size = unsafe { core::ptr::read_unaligned((cursor + 32) as *const u64) } as usize;
        }

        cursor += command_size;
    }

    size
}

pub(super) fn install_host_call(image: *const c_void, host_call: u64) {
    let base = image as usize;
    let call = base + usize::try_from(host_call).unwrap_or(0);

    let target = host_call::HostCallImage {
        text_start: base,
        text_end: base + text_segment_size(image),
        call,
    };

    HOST_ORIGINAL.store(call, Ordering::Release);

    if let Ok(mut route) = ROUTE.lock() {
        "host-call-pending".clone_into(&mut route);
    }

    record_moment_now("routeStartMs");
    let job = Sendable((target, image));
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ))
    .exec_async(move || {
        let (target, image) = job.into_inner();

        if open_tables(image).is_some() && resolve_host_names(image) {
            record_moment_now("swapMs");
            set_route("host-call");
            return;
        }

        for attempt in 0..HOST_CALL_ATTEMPTS {
            let scan_started = Instant::now();
            let swap = host_call::swap_host_call(
                &target,
                intercept_host_call as *const () as usize,
                attempt % 10 == 9,
            );
            record_timing(
                "lastScanMs",
                json!(rounded(scan_started.elapsed().as_secs_f64() * 1000.0)),
            );

            if let Some((swapped, context)) = swap {
                record_moment_now("swapMs");
                record_timing("swapAttempt", json!(attempt + 1));
                record_timing("recordRegionTag", json!(host_call::last_tag()));
                LOCK.held(|| {
                    if HOST_CONTEXT.load(Ordering::Acquire).is_null() {
                        HOST_CONTEXT.store(context, Ordering::Release);
                    }
                });
                set_route("host-call");
                log(&format!(
                    "phoenix: host call route installed ({swapped} record(s), attempt {})",
                    attempt + 1
                ));
                resolve_host_names(image);
                return;
            }

            std::thread::sleep(if attempt < FAST_ATTEMPTS {
                FAST_RETRY
            } else {
                SLOW_RETRY
            });
        }

        set_route("host-call-missing");
        log("phoenix: host call record not found");
    });
}

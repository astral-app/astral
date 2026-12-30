use core::ffi::{CStr, c_void};

use astral_core::app::{self, DiscordBuild};
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};

use super::capture::start_capture;
use super::rewrite::rewrite_disabled_for_build;
use super::timings::record_moment_now;
use super::wire_hooks::{install_host_call, locate_hook_points, resolve_properties};

use super::{
    _dyld_register_func_for_add_image, PHOENIX_FRAMEWORK, ROUTE, ROUTE_CHANGED, ROUTE_REFUSAL,
    ROUTE_STARTED, phoenix_uuid,
};

pub(super) fn notify_route_changed() {
    if let Some(changed) = ROUTE_CHANGED.get().copied() {
        DispatchQueue::main().exec_async(changed);
    }
}

pub(super) fn set_route(route: &str) {
    if let Ok(mut current) = ROUTE.lock() {
        route.clone_into(&mut current);
    }

    notify_route_changed();
}

pub fn on_route_change(changed: fn()) {
    let _ = ROUTE_CHANGED.set(changed);
}

pub fn route() -> String {
    ROUTE
        .lock()
        .ok()
        .map(|route| route.clone())
        .filter(|route| !route.is_empty())
        .unwrap_or_else(|| "none".into())
}

fn start_route() -> Option<String> {
    let image = crate::phoenix::image::astral_phoenix_image();

    if image.is_null() {
        return Some("unsupported-image".into());
    }

    if let Some(stopped) = app::stop_list_reason(DiscordBuild::PhoenixImage(&phoenix_uuid())) {
        set_route("stopped-by-catalog");
        return Some(format!("stopped-by-catalog: {stopped}"));
    }

    let (ops_arrived, host_call) = locate_hook_points(image);

    if ops_arrived == 0 {
        return Some("ops-entry-not-found".into());
    }

    if host_call == 0 {
        return Some("host-call-not-found".into());
    }

    if rewrite_disabled_for_build() {
        set_route("rewrite-disabled");
        return Some("rewrite-disabled".into());
    }

    if let Some(refusal) = resolve_properties(image) {
        return Some(refusal);
    }

    app::prepare_wire_tracking();
    start_capture();
    install_host_call(image, host_call);

    None
}

pub(super) fn start_phoenix_route() -> Option<String> {
    ROUTE_REFUSAL.get_or_init(start_route).clone()
}

extern "C" fn phoenix_image_added(header: *const c_void, _slide: isize) {
    let mut info: libc::Dl_info = unsafe { core::mem::zeroed() };

    if unsafe { libc::dladdr(header, &mut info) } == 0 || info.dli_fname.is_null() {
        return;
    }

    let path = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();

    if !path.contains(PHOENIX_FRAMEWORK) {
        return;
    }

    record_moment_now("phoenixLoadedMs");
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInteractive,
    ))
    .exec_async(|| {
        start_phoenix_route();

        if let Some(started) = ROUTE_STARTED.get().copied() {
            DispatchQueue::main().exec_async(started);
        }
    });
}

pub fn start_route_when_loaded(started: fn()) {
    let _ = ROUTE_STARTED.set(started);
    unsafe { _dyld_register_func_for_add_image(phoenix_image_added) };
}

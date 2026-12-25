use core::ffi::CStr;

use astral_core::wire::motion::{Motion, enabled, on_transitions_change};
use dispatch2::DispatchQueue;
use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};

const STATUS_NOTIFICATIONS: [&CStr; 2] = [
    c"UIAccessibilityReduceMotionStatusDidChangeNotification",
    c"UIAccessibilityPrefersCrossFadeTransitionsStatusDidChangeNotification",
];

unsafe extern "C" {
    fn UIAccessibilityIsReduceMotionEnabled() -> bool;
}

fn notification_name(name: &CStr) -> Option<*mut AnyObject> {
    let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };

    (!address.is_null()).then(|| unsafe { *address.cast::<*mut AnyObject>() })
}

fn post_status_changes() {
    let Some(center_class) = AnyClass::get(c"NSNotificationCenter") else {
        return;
    };

    let center: *mut AnyObject = unsafe { msg_send![center_class, defaultCenter] };
    let sender: *mut AnyObject = core::ptr::null_mut();

    for name in STATUS_NOTIFICATIONS
        .into_iter()
        .filter_map(notification_name)
    {
        let _: () = unsafe { msg_send![center, postNotificationName: name, object: sender] };
    }
}

fn reduce_motion_override(reduce: bool) -> *mut AnyObject {
    if !reduce {
        return core::ptr::null_mut();
    }

    AnyClass::get(c"NSNumber").map_or(core::ptr::null_mut(), |number| unsafe {
        msg_send![number, numberWithBool: true]
    })
}

fn apply(reduce: bool) {
    let Some(overrides_class) = AnyClass::get(c"AccessibilitySupportOverrides") else {
        return;
    };

    let overrides: *mut AnyObject = unsafe { msg_send![overrides_class, shared] };

    if overrides.is_null() {
        return;
    }

    let value = reduce_motion_override(reduce);
    let _: () = unsafe { msg_send![overrides, setReduceMotion: value] };
    post_status_changes();
}

fn transitions_changed(off: bool) {
    DispatchQueue::main().exec_async(move || apply(off));
}

pub fn read() {
    astral_core::app::set_reduced_motion(unsafe { UIAccessibilityIsReduceMotionEnabled() });
}

pub fn astral_install_reduced_motion() {
    on_transitions_change(transitions_changed);

    if !enabled(Motion::Transitions) {
        transitions_changed(true);
    }
}

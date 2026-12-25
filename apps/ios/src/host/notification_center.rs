use std::path::Path;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSBundle, NSString};

use astral_core::support::refresh_task::app_folder;

use crate::launch::environment_report::in_live_container;

fn live_container() -> Option<Retained<NSBundle>> {
    let defaults = class!(NSUserDefaults);
    defaults.class_method(sel!(lcMainBundle))?;

    unsafe { msg_send![defaults, lcMainBundle] }
}

fn host_app_id() -> Option<Retained<NSString>> {
    if !in_live_container() {
        return None;
    }

    let bundle = live_container()?;
    let path = bundle.bundlePath().to_string();
    let app = app_folder(Path::new(&path)).to_string_lossy().into_owned();

    NSBundle::bundleWithPath(&NSString::from_str(&app))
        .and_then(|app| app.bundleIdentifier())
        .or_else(|| bundle.bundleIdentifier())
}

fn use_host_app(center: &AnyObject) {
    let named: Bool = unsafe { msg_send![center, respondsToSelector: sel!(setBundleIdentifier:)] };

    if !named.as_bool() {
        return;
    }

    if let Some(identifier) = host_app_id() {
        let _: () = unsafe { msg_send![center, setBundleIdentifier: &*identifier] };
    }
}

pub fn notification_center() -> Retained<AnyObject> {
    static NAMED: OnceLock<()> = OnceLock::new();

    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(UNUserNotificationCenter), currentNotificationCenter] };

    NAMED.get_or_init(|| use_host_app(&center));

    center
}

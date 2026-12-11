use astral_core::app;
use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use serde_json::{Value, json};

use std::sync::Mutex;

use super::main_thread::{background, is_main_thread, main_async};
use super::{ICON_PREFIX, application, ns};

static ICON_STATE: Mutex<Option<(bool, String)>> = Mutex::new(None);

fn read_icon_state() -> (bool, String) {
    let application = application();
    let supported: bool = unsafe { msg_send![&*application, supportsAlternateIcons] };

    let current: Option<Retained<NSString>> =
        unsafe { msg_send![&*application, alternateIconName] };

    (
        supported,
        current
            .map(|current| current.to_string())
            .unwrap_or_default(),
    )
}

fn store_icon_state(state: (bool, String)) {
    if let Ok(mut slot) = ICON_STATE.lock() {
        *slot = Some(state);
    }
}

fn cached_icon_state() -> Option<(bool, String)> {
    ICON_STATE.lock().ok().and_then(|slot| slot.clone())
}

fn refresh_icon_state() {
    main_async(|| {
        store_icon_state(read_icon_state());
        background(app::refresh_settings);
    });
}

pub(super) fn prime_icon_state() {
    main_async(|| store_icon_state(read_icon_state()));
}

fn app_icons() -> Vec<String> {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };

    let icons: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*bundle, objectForInfoDictionaryKey: &*ns("CFBundleIcons")] };

    let icons = icons.map_or(Value::Null, |icons| {
        crate::runtime::bridging::json_value(&icons)
    });
    let mut names: Vec<String> = icons
        .get("CFBundleAlternateIcons")
        .and_then(Value::as_object)
        .map(|alternates| {
            alternates
                .keys()
                .filter(|name| name.starts_with(ICON_PREFIX))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    names.sort();

    names
}

pub(super) fn app_icon_state() -> Reply {
    if is_main_thread() {
        store_icon_state(read_icon_state());
    }

    let Some((supported, current)) = cached_icon_state() else {
        refresh_icon_state();
        return Reply::Text(None);
    };

    Reply::Text(Some(
        json!({ "supported": supported, "current": current, "icons": app_icons() }).to_string(),
    ))
}

pub(super) fn set_app_icon(name: &str) -> Reply {
    if !name.is_empty() && !app_icons().iter().any(|icon| icon == name) {
        return Reply::Flag(false);
    }

    let name = (!name.is_empty()).then(|| ns(name));
    main_async(move || {
        let handler = RcBlock::new(|_error: *mut AnyObject| refresh_icon_state());

        let _: () = unsafe {
            msg_send![&*application(), setAlternateIconName: name.as_deref(), completionHandler: &*handler]
        };
    });

    Reply::Flag(true)
}

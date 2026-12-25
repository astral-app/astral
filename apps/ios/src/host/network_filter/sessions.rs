use std::sync::{Mutex, PoisonError};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{ClassType, class, msg_send};

use crate::runtime::shared::Shared;

use super::request_fields::{as_pointer, retained};
use super::url_protocol::NetworkFilter;
use super::{ORIGINAL_SESSION_WITH_CONFIGURATION, ORIGINAL_SESSION_WITH_CONFIGURATION_DELEGATE};

static CACHE: Mutex<Option<Shared<AnyObject>>> = Mutex::new(None);

fn filter_class() -> *mut AnyObject {
    core::ptr::from_ref(NetworkFilter::class())
        .cast_mut()
        .cast()
}

fn disk_capacity(cache: &AnyObject) -> usize {
    unsafe { msg_send![cache, diskCapacity] }
}

fn remember_cache(configuration: &AnyObject) {
    let cache: Option<Retained<AnyObject>> = unsafe { msg_send![configuration, URLCache] };

    let Some(cache) = cache else {
        return;
    };

    let mut known = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    let larger = known
        .as_ref()
        .is_none_or(|known| disk_capacity(&cache) > disk_capacity(known.get()));

    if larger {
        *known = Some(Shared(cache));
    }
}

/// The largest cache of Discord's own sessions, which is the one for its pictures and videos.
pub(super) fn discord_cache() -> Option<Retained<AnyObject>> {
    CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|cache| cache.0.clone())
}

fn filtered(configuration: *mut AnyObject) -> Option<Retained<AnyObject>> {
    let configuration = retained(configuration)?;
    remember_cache(&configuration);

    let classes: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*configuration, protocolClasses] };

    let classes = classes.unwrap_or_else(|| unsafe { msg_send![class!(NSArray), array] });
    let contains: Bool = unsafe { msg_send![&*classes, containsObject: filter_class()] };

    if contains.as_bool() {
        return Some(configuration);
    }

    let copy: Retained<AnyObject> = unsafe { msg_send![&*configuration, copy] };

    let first: Retained<AnyObject> =
        unsafe { msg_send![class!(NSArray), arrayWithObject: filter_class()] };

    let joined: Retained<AnyObject> =
        unsafe { msg_send![&*first, arrayByAddingObjectsFromArray: &*classes] };

    let _: () = unsafe { msg_send![&*copy, setProtocolClasses: &*joined] };

    Some(copy)
}

pub(super) fn pointer_of(object: Option<&Retained<AnyObject>>) -> *mut AnyObject {
    as_pointer(object.map(|object| &**object))
}

pub(super) unsafe extern "C-unwind" fn session_with_configuration_delegate(
    this: *mut AnyObject,
    selector: Sel,
    configuration: *mut AnyObject,
    delegate: *mut AnyObject,
    queue: *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_SESSION_WITH_CONFIGURATION_DELEGATE.get() else {
        return core::ptr::null_mut();
    };

    let configuration = filtered(configuration);

    unsafe {
        original(
            this,
            selector,
            pointer_of(configuration.as_ref()),
            delegate,
            queue,
        )
    }
}

pub(super) unsafe extern "C-unwind" fn session_with_configuration(
    this: *mut AnyObject,
    selector: Sel,
    configuration: *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_SESSION_WITH_CONFIGURATION.get() else {
        return core::ptr::null_mut();
    };

    let configuration = filtered(configuration);

    unsafe { original(this, selector, pointer_of(configuration.as_ref())) }
}

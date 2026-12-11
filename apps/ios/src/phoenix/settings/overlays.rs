use std::sync::OnceLock;

use astral_core::app;
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::CGPoint;

use crate::runtime::shared::Sendable;
use crate::runtime::swizzle;

use super::rewrite::later;
use super::targets::{identifier_of, superview};

use super::{
    HitTest, ORIGINAL_DID_MOVE_TO_WINDOW, ORIGINAL_WINDOW_HIT_TEST, OVERLAY_GONE_DELAY,
    OVERLAY_PREFIX, TOAST_PREFIX, class_getMethodImplementation,
};

fn toast_target(view: Option<Retained<AnyObject>>) -> Option<Retained<AnyObject>> {
    let mut current = view;

    while let Some(view) = current {
        if identifier_of(&view).starts_with(TOAST_PREFIX) {
            return Some(view);
        }

        current = superview(&view);
    }

    None
}

unsafe extern "C-unwind" fn toast_window_hit_test(
    this: *mut AnyObject,
    selector: Sel,
    point: CGPoint,
    event: *mut AnyObject,
) -> *mut AnyObject {
    static VIEW_HIT_TEST: OnceLock<Option<HitTest>> = OnceLock::new();
    let view_hit_test = VIEW_HIT_TEST.get_or_init(|| {
        unsafe { class_getMethodImplementation(class!(UIView), selector) }
            .map(|implementation| unsafe { core::mem::transmute::<Imp, HitTest>(implementation) })
    });

    if let Some(view_hit_test) = view_hit_test {
        let hit = unsafe { Retained::retain(view_hit_test(this, selector, point, event)) };

        if let Some(toast) = toast_target(hit) {
            return Retained::autorelease_return(toast);
        }
    }

    match ORIGINAL_WINDOW_HIT_TEST.get() {
        Some(original) => unsafe { original(this, selector, point, event) },
        None => core::ptr::null_mut(),
    }
}

pub(super) fn route_toast_touches(window_class: &AnyClass) {
    static ROUTED: std::sync::Once = std::sync::Once::new();
    ROUTED.call_once(|| {
        let replacement = unsafe { core::mem::transmute::<HitTest, Imp>(toast_window_hit_test) };

        if let Some(original) =
            unsafe { swizzle::install(window_class, sel!(hitTest:withEvent:), replacement) }
        {
            let _ = ORIGINAL_WINDOW_HIT_TEST
                .set(unsafe { core::mem::transmute::<Imp, HitTest>(original) });
        }
    });
}

pub(super) fn window_of(view: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![view, window] }
}

pub(super) unsafe extern "C-unwind" fn overlay_did_move_to_window(
    view: *mut AnyObject,
    selector: Sel,
) {
    if let Some(original) = ORIGINAL_DID_MOVE_TO_WINDOW.get() {
        unsafe { original(view, selector) };
    }

    let Some(view) = (unsafe { view.as_ref() }) else {
        return;
    };

    if window_of(view).is_some() {
        return;
    }

    let identifier = identifier_of(view);

    if !identifier.starts_with(OVERLAY_PREFIX) {
        return;
    }

    let weak = Sendable(Weak::from_retained(&view.retain()));
    let _ = DispatchQueue::main().after(later(OVERLAY_GONE_DELAY), move || {
        let view = weak.into_inner().load();

        if view.as_deref().and_then(window_of).is_some() {
            return;
        }

        app::overlay_view_gone(&identifier);
    });
}

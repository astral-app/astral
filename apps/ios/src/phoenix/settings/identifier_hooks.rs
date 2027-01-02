use core::ffi::CStr;

use astral_core::app;
use astral_core::app::pressable::Pressable;
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSString;

use crate::runtime::shared::Sendable;
use crate::runtime::swizzle::{self, Kind};

use super::overlays::{route_toast_touches, window_of};
use super::targets::{identifier_of, is_kind, page_depth, target, view_of};
use super::view_routing::{route_expression_tap, route_slider, route_view};

use super::{
    EDGE_SWIPE_KEY, EXPRESSION_PREFIXES, LEFT_EDGE, ORIGINAL_SET_IDENTIFIER,
    ORIGINAL_SHOULD_RECEIVE, RETAIN_NONATOMIC, SHOULD_RECEIVE_ENCODING, ShouldReceive,
    TOAST_PREFIX, associate, associated, class_getInstanceMethod, method_getTypeEncoding,
};

fn is_expression(identifier: &str) -> bool {
    EXPRESSION_PREFIXES
        .iter()
        .any(|prefix| identifier.starts_with(prefix))
}

fn still_identified(view: &Weak<AnyObject>, identifier: &str) -> Option<Retained<AnyObject>> {
    view.load().filter(|view| identifier_of(view) == identifier)
}

pub(super) unsafe extern "C-unwind" fn set_identifier(
    view: *mut AnyObject,
    selector: Sel,
    identifier: *mut NSString,
) {
    if let Some(original) = ORIGINAL_SET_IDENTIFIER.get() {
        unsafe { original(view, selector, identifier) };
    }

    let (Some(view), Some(identifier)) = (unsafe { view.as_ref() }, unsafe { identifier.as_ref() })
    else {
        return;
    };

    let identifier = identifier.to_string();
    let weak = Sendable(Weak::from_retained(&view.retain()));

    if identifier.starts_with(TOAST_PREFIX) {
        let toast = Sendable(Weak::from_retained(&view.retain()));
        DispatchQueue::main().exec_async(move || {
            if let Some(window) = toast.into_inner().load().as_deref().and_then(window_of) {
                route_toast_touches(window.class());
            }
        });
    }

    let pressable = app::pressable::pressable(&identifier);

    if matches!(pressable, Pressable::Slider) {
        DispatchQueue::main().exec_async(move || {
            if let Some(view) = still_identified(&weak.into_inner(), &identifier) {
                route_slider(&view, &identifier);
            }
        });
        return;
    }

    let expression = is_expression(&identifier);

    if matches!(pressable, Pressable::Ignored) && !expression {
        return;
    }

    DispatchQueue::main().exec_async(move || {
        let Some(view) = still_identified(&weak.into_inner(), &identifier) else {
            return;
        };

        if expression {
            route_expression_tap(&view);
        } else {
            route_view(&view);
        }
    });
}

fn attach_edge_swipe(host: &AnyObject) {
    if associated(host, &EDGE_SWIPE_KEY).is_some() {
        return;
    }

    let swipe: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(UIScreenEdgePanGestureRecognizer), alloc], initWithTarget: target(), action: sel!(edgeSwiped:)]
    };

    let _: () = unsafe { msg_send![&*swipe, setEdges: LEFT_EDGE] };
    let _: () = unsafe { msg_send![&*swipe, setDelegate: target()] };
    let _: () = unsafe { msg_send![host, addGestureRecognizer: &*swipe] };
    associate(host, &EDGE_SWIPE_KEY, &swipe, RETAIN_NONATOMIC);
    outrank_native_pops(host, &swipe);
}

/// A native pop leaves astral's page stack behind, so both wait for the edge swipe to fail.
fn outrank_native_pops(host: &AnyObject, swipe: &AnyObject) {
    let owner: Option<Retained<AnyObject>> = unsafe { msg_send![host, nextResponder] };
    let Some(navigation) =
        owner.filter(|owner| is_kind(owner, Some(class!(UINavigationController))))
    else {
        return;
    };

    for selector in [
        sel!(interactivePopGestureRecognizer),
        sel!(interactiveContentPopGestureRecognizer),
    ] {
        // The content pop only exists from iOS 26.
        let responds: Bool = unsafe { msg_send![&*navigation, respondsToSelector: selector] };

        if !responds.as_bool() {
            continue;
        }

        let pop: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*navigation, performSelector: selector] };

        if let Some(pop) = pop {
            let _: () = unsafe { msg_send![&*pop, requireGestureRecognizerToFail: swipe] };
        }
    }
}

unsafe extern "C-unwind" fn should_receive(
    navigator: *mut AnyObject,
    selector: Sel,
    recognizer: *mut AnyObject,
    touch: *mut AnyObject,
) -> Bool {
    if let Some(recognizer) = unsafe { recognizer.as_ref() } {
        if let Some(host) = view_of(recognizer) {
            attach_edge_swipe(&host);
        }

        if page_depth() > 0 && is_kind(recognizer, Some(class!(UIPanGestureRecognizer))) {
            return Bool::NO;
        }
    }

    match ORIGINAL_SHOULD_RECEIVE.get() {
        Some(original) => unsafe { original(navigator, selector, recognizer, touch) },
        None => Bool::YES,
    }
}

pub(super) fn hook_should_receive() {
    let Some(navigator) = AnyClass::get(c"LibdiscordHost.NavigatorBox") else {
        return;
    };

    let selector = sel!(gestureRecognizer:shouldReceiveTouch:);
    let method = unsafe { class_getInstanceMethod(navigator, selector) };

    if method.is_null() {
        return;
    }

    let encoding = unsafe { method_getTypeEncoding(method) };

    if encoding.is_null() || unsafe { CStr::from_ptr(encoding) } != SHOULD_RECEIVE_ENCODING {
        return;
    }

    let replacement = unsafe { core::mem::transmute::<ShouldReceive, Imp>(should_receive) };

    if let Some(original) =
        unsafe { swizzle::replace(navigator, &Kind::Instance, selector, replacement) }
    {
        let _ = ORIGINAL_SHOULD_RECEIVE
            .set(unsafe { core::mem::transmute::<Imp, ShouldReceive>(original) });
    }
}

pub(super) fn hook_view(selector: Sel, replacement: Imp) -> Option<Imp> {
    unsafe { swizzle::replace(class!(UIView), &Kind::Instance, selector, replacement) }
}

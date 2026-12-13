use core::ffi::CStr;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSString};

use super::{
    BUTTON_TRAIT, GESTURE_ENDED, GESTURE_POSSIBLE, TOUCH_UP_INSIDE, VISIBLE_ALPHA, application,
    class_getInstanceVariable, object_getIvar,
};

fn is_kind(object: &AnyObject, class: &AnyClass) -> bool {
    let kind: Bool = unsafe { msg_send![object, isKindOfClass: class] };

    kind.as_bool()
}

fn identifier_of(view: &AnyObject) -> Option<String> {
    let identifier: Option<Retained<NSString>> =
        unsafe { msg_send![view, accessibilityIdentifier] };

    identifier.map(|identifier| identifier.to_string())
}

fn subviews(view: &AnyObject) -> Vec<Retained<AnyObject>> {
    let children: Retained<NSArray<AnyObject>> = unsafe { msg_send![view, subviews] };

    children.to_vec()
}

fn recognizers(view: &AnyObject) -> Vec<Retained<AnyObject>> {
    let list: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![view, gestureRecognizers] };

    list.map(|list| list.to_vec()).unwrap_or_default()
}

fn is_visible(view: &AnyObject) -> bool {
    let hidden: bool = unsafe { msg_send![view, isHidden] };
    let alpha: CGFloat = unsafe { msg_send![view, alpha] };

    !hidden && alpha >= VISIBLE_ALPHA
}

fn identified_view(
    view: &AnyObject,
    identifier: &str,
    prefix: bool,
) -> Option<Retained<AnyObject>> {
    if !is_visible(view) {
        return None;
    }

    if let Some(own) = identifier_of(view)
        && (if prefix {
            own.starts_with(identifier)
        } else {
            own == identifier
        })
    {
        return Some(view.retain());
    }

    subviews(view)
        .iter()
        .rev()
        .find_map(|child| identified_view(child, identifier, prefix))
}

fn is_enabled_tap(recognizer: &AnyObject) -> bool {
    let enabled: bool = unsafe { msg_send![recognizer, isEnabled] };

    enabled && is_kind(recognizer, class!(UITapGestureRecognizer))
}

fn ivar(object: &AnyObject, name: &CStr) -> Option<*mut AnyObject> {
    let variable = unsafe { class_getInstanceVariable(object.class(), name.as_ptr()) };

    (!variable.is_null()).then(|| unsafe { object_getIvar(object, variable) })
}

fn target_and_action(entry: &AnyObject) -> Option<(Retained<AnyObject>, Sel)> {
    let target = unsafe { Retained::retain(ivar(entry, c"_target")?) }?;
    let action = ivar(entry, c"_action")?;
    let action = unsafe { core::mem::transmute::<*mut AnyObject, Option<Sel>>(action) }?;
    let responds: bool = unsafe { msg_send![&*target, respondsToSelector: action] };

    responds.then_some((target, action))
}

fn fire(recognizer: &AnyObject) -> bool {
    let Some(targets) =
        ivar(recognizer, c"_targets").and_then(|targets| unsafe { Retained::retain(targets) })
    else {
        return false;
    };

    let targets: Retained<NSArray<AnyObject>> = unsafe { Retained::cast_unchecked(targets) };
    let settable: bool = unsafe { msg_send![recognizer, respondsToSelector: sel!(setState:)] };
    let mut fired = false;

    for entry in targets.iter() {
        let Some((target, action)) = target_and_action(&entry) else {
            continue;
        };

        if settable {
            let _: () = unsafe { msg_send![recognizer, setState: GESTURE_ENDED] };
        }

        let _: *mut AnyObject =
            unsafe { msg_send![&*target, performSelector: action, withObject: recognizer] };
        fired = true;

        if settable {
            let _: () = unsafe { msg_send![recognizer, setState: GESTURE_POSSIBLE] };
        }
    }

    fired
}

fn fire_tap_recognizer(view: &AnyObject, ancestors: bool) -> bool {
    let mut current = Some(view.retain());

    while let Some(view) = current {
        if recognizers(&view)
            .iter()
            .filter(|recognizer| is_enabled_tap(recognizer))
            .any(|recognizer| fire(recognizer))
        {
            return true;
        }

        current = if ancestors {
            unsafe { msg_send![&*view, superview] }
        } else {
            None
        };
    }

    false
}

fn is_pressable(view: &AnyObject) -> bool {
    if is_kind(view, class!(UIControl)) {
        return true;
    }

    let element: bool = unsafe { msg_send![view, isAccessibilityElement] };
    let traits: u64 = unsafe { msg_send![view, accessibilityTraits] };

    (element && traits & BUTTON_TRAIT != 0)
        || recognizers(view)
            .iter()
            .any(|recognizer| is_enabled_tap(recognizer))
}

fn collect_pressable(view: &AnyObject, anchor: &AnyObject, found: &mut Vec<Retained<AnyObject>>) {
    if !is_visible(view) {
        return;
    }

    if core::ptr::eq(view, anchor) || is_pressable(view) {
        found.push(view.retain());
    }

    for child in subviews(view) {
        collect_pressable(&child, anchor, found);
    }
}

fn pressable_after(
    window: &AnyObject,
    anchor: &AnyObject,
    after: usize,
) -> Option<Retained<AnyObject>> {
    let mut pressable = Vec::new();
    collect_pressable(window, anchor, &mut pressable);
    let index = pressable
        .iter()
        .position(|view| core::ptr::eq(&**view, anchor))?;

    pressable.get(index + after).cloned()
}

pub(super) fn scene_windows() -> Vec<Retained<AnyObject>> {
    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application(), connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };

    scenes
        .iter()
        .filter(|scene| is_kind(scene, class!(UIWindowScene)))
        .flat_map(|scene| {
            let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scene, windows] };
            windows.to_vec()
        })
        .collect()
}

fn activate(view: &AnyObject) -> bool {
    if fire_tap_recognizer(view, false) {
        return true;
    }

    let activated: bool = unsafe { msg_send![view, accessibilityActivate] };

    if activated || fire_tap_recognizer(view, true) {
        return true;
    }

    if is_kind(view, class!(UIControl)) {
        let _: () = unsafe { msg_send![view, sendActionsForControlEvents: TOUCH_UP_INSIDE] };
        return true;
    }

    false
}

pub(super) fn press_identified_view(identifier: &str, prefix: bool, after: usize) -> bool {
    for window in scene_windows().iter().rev() {
        let Some(view) = identified_view(window, identifier, prefix) else {
            continue;
        };

        let target = if after > 0 {
            pressable_after(window, &view, after)
        } else {
            Some(view)
        };

        return target.is_some_and(|view| activate(&view));
    }

    false
}

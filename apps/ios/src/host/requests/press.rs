use core::ffi::CStr;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect};
use objc2_foundation::{NSArray, NSString};

use super::{
    BUTTON_TRAIT, GESTURE_BEGAN, GESTURE_ENDED, GESTURE_POSSIBLE, TOUCH_UP_INSIDE, VISIBLE_ALPHA,
    application, class_getInstanceVariable, object_getIvar,
};

const MESSAGE_ACTIONS: &str = "Message Actions";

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

fn is_enabled_hold(recognizer: &AnyObject) -> bool {
    let enabled: bool = unsafe { msg_send![recognizer, isEnabled] };

    enabled && is_kind(recognizer, class!(UILongPressGestureRecognizer))
}

fn hold_inserted(view: &AnyObject) -> bool {
    let mut current = Some(view.retain());

    while let Some(view) = current {
        if let Some(identifier) = identifier_of(&view)
            .filter(|identifier| astral_core::app::pressable::holds_long_action(identifier))
        {
            std::thread::spawn(move || astral_core::app::pressable::long_press(&identifier));
            return true;
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    false
}

fn custom_actions(view: &AnyObject) -> Vec<Retained<AnyObject>> {
    let actions: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![view, accessibilityCustomActions] };

    actions.map(|actions| actions.to_vec()).unwrap_or_default()
}

fn perform_custom_action(action: &AnyObject) -> bool {
    let handler: Option<Retained<AnyObject>> = unsafe { msg_send![action, actionHandler] };

    if let Some(handler) = handler {
        let handler: &block2::Block<dyn Fn(*const AnyObject) -> Bool> =
            unsafe { &*Retained::as_ptr(&handler).cast() };

        return handler.call((core::ptr::from_ref(action),)).as_bool();
    }

    let target: Option<Retained<AnyObject>> = unsafe { msg_send![action, target] };
    let selector: Option<Sel> = unsafe { msg_send![action, selector] };

    let (Some(target), Some(selector)) = (target, selector) else {
        return false;
    };

    let performed: Bool = unsafe {
        let method: unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> Bool =
            core::mem::transmute(objc2::ffi::objc_msgSend as *const ());
        method(&target, selector, action)
    };

    performed.as_bool()
}

fn descendants_with_actions(view: &AnyObject, found: &mut Vec<Retained<AnyObject>>) {
    found.extend(custom_actions(view));

    for child in subviews(view) {
        descendants_with_actions(&child, found);
    }
}

fn open_message_actions(view: &AnyObject) -> bool {
    let Some(cell) = ancestor(view, class!(UICollectionViewCell)) else {
        return false;
    };

    let mut actions = Vec::new();
    descendants_with_actions(&cell, &mut actions);

    actions
        .into_iter()
        .find(|action| {
            let name: Option<Retained<NSString>> = unsafe { msg_send![&**action, name] };
            name.is_some_and(|name| name.to_string() == MESSAGE_ACTIONS)
        })
        .is_some_and(|action| perform_custom_action(&action))
}

fn fire_hold_recognizer(view: &AnyObject) -> bool {
    let mut current = Some(view.retain());
    let mut fallback: Option<Retained<AnyObject>> = None;

    while let Some(view) = current {
        let held = recognizers(&view)
            .into_iter()
            .find(|recognizer| is_enabled_hold(recognizer));

        if let Some(recognizer) = held {
            if identifier_of(&view).is_some_and(|identifier| !identifier.is_empty()) {
                return fire_through(&recognizer, &[GESTURE_BEGAN, GESTURE_ENDED]);
            }

            fallback.get_or_insert(recognizer);
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    fallback.is_some_and(|recognizer| fire_through(&recognizer, &[GESTURE_BEGAN, GESTURE_ENDED]))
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

fn state_field(recognizer: &AnyObject) -> Option<*mut isize> {
    let variable = unsafe { class_getInstanceVariable(recognizer.class(), c"_state".as_ptr()) };

    if variable.is_null() {
        return None;
    }

    let offset = unsafe { objc2::ffi::ivar_getOffset(variable.cast()) };

    Some(unsafe {
        core::ptr::from_ref(recognizer)
            .cast::<u8>()
            .offset(offset)
            .cast_mut()
            .cast()
    })
}

fn perform(target: &AnyObject, action: Sel, recognizer: &AnyObject) {
    let _: *mut AnyObject =
        unsafe { msg_send![target, performSelector: action, withObject: recognizer] };
}

/// Moves the recognizer through the states, after which UIKit calls its targets itself.
fn let_uikit_fire(recognizer: &AnyObject, states: &[isize]) -> bool {
    let is_settable: bool = unsafe { msg_send![recognizer, respondsToSelector: sel!(setState:)] };

    if is_settable {
        for state in states.iter().chain(&[GESTURE_POSSIBLE]) {
            let _: () = unsafe { msg_send![recognizer, setState: *state] };
        }
    }

    is_settable
}

fn fire(recognizer: &AnyObject) -> bool {
    fire_through(recognizer, &[GESTURE_ENDED])
}

fn fire_through(recognizer: &AnyObject, states: &[isize]) -> bool {
    let Some(targets) =
        ivar(recognizer, c"_targets").and_then(|targets| unsafe { Retained::retain(targets) })
    else {
        return false;
    };

    let targets: Retained<NSArray<AnyObject>> = unsafe { Retained::cast_unchecked(targets) };
    let field = state_field(recognizer);
    let mut is_fired = false;
    let mut needs_uikit = false;

    for entry in targets.iter() {
        let Some((target, action)) = target_and_action(&entry) else {
            continue;
        };

        if !action.name().to_bytes().ends_with(b":") {
            perform(&target, action, recognizer);
        } else if let Some(field) = field {
            for state in states.iter().copied() {
                unsafe { field.write(state) };
                perform(&target, action, recognizer);
            }

            unsafe { field.write(GESTURE_POSSIBLE) };
        } else {
            needs_uikit = true;
            continue;
        }

        is_fired = true;
    }

    if needs_uikit && !is_fired {
        return let_uikit_fire(recognizer, states);
    }

    is_fired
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

fn ancestor(view: &AnyObject, class: &AnyClass) -> Option<Retained<AnyObject>> {
    let mut current = Some(view.retain());

    while let Some(view) = current {
        if is_kind(&view, class) {
            return Some(view);
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    None
}

fn select_row(view: &AnyObject) -> bool {
    let Some(cell) = ancestor(view, class!(UICollectionViewCell)) else {
        return false;
    };

    let Some(list) = ancestor(&cell, class!(UICollectionView)) else {
        return false;
    };

    let path: Option<Retained<AnyObject>> = unsafe { msg_send![&*list, indexPathForCell: &*cell] };
    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*list, delegate] };

    let (Some(path), Some(delegate)) = (path, delegate) else {
        return false;
    };

    let selects: bool = unsafe {
        msg_send![&*delegate, respondsToSelector: sel!(collectionView:didSelectItemAtIndexPath:)]
    };

    if selects {
        let _: () = unsafe {
            msg_send![&*delegate, collectionView: &*list, didSelectItemAtIndexPath: &*path]
        };
    }

    selects
}

fn activate(view: &AnyObject) -> bool {
    if fire_tap_recognizer(view, false) || select_row(view) {
        return true;
    }

    if is_kind(view, class!(UIButton)) {
        let _: () = unsafe { msg_send![view, sendActionsForControlEvents: TOUCH_UP_INSIDE] };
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

fn screen_point(window: &AnyObject, view: &AnyObject) -> Option<(f64, f64)> {
    let bounds: CGRect = unsafe { msg_send![view, bounds] };

    let frame: CGRect =
        unsafe { msg_send![view, convertRect: bounds, toView: core::ptr::null::<AnyObject>()] };

    let visible: CGRect = unsafe { msg_send![window, bounds] };
    let point = CGPoint::new(
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    );
    let nothing: *const AnyObject = core::ptr::null();

    let hit: Option<Retained<AnyObject>> =
        unsafe { msg_send![window, hitTest: point, withEvent: nothing] };

    let inside = point.x >= 0.0
        && point.y >= 0.0
        && point.x <= visible.size.width
        && point.y <= visible.size.height;
    let reached: bool = unsafe { msg_send![&*hit?, isDescendantOfView: view] };
    let row = ancestor(view, class!(UICollectionViewCell)).is_some();

    (inside && (reached || row)).then_some((point.x, point.y))
}

fn reads(view: &AnyObject, label: &str) -> bool {
    if label.is_empty() {
        return true;
    }

    let shown: Option<Retained<NSString>> = unsafe { msg_send![view, accessibilityLabel] };

    shown.is_some_and(|shown| shown.to_string().trim() == label)
}

pub(super) fn press_identified_view(
    identifier: &str,
    prefix: bool,
    after: usize,
    label: &str,
    locate: bool,
) -> (bool, Option<(f64, f64)>) {
    for window in scene_windows().iter().rev() {
        let Some(view) = identified_view(window, identifier, prefix) else {
            continue;
        };

        let target = if after > 0 {
            pressable_after(window, &view, after)
        } else {
            Some(view)
        };

        let Some(view) = target.filter(|view| reads(view, label)) else {
            return (false, None);
        };

        if locate {
            let point = screen_point(window, &view);
            return (point.is_some(), point);
        }

        return (activate(&view), None);
    }

    (false, None)
}

fn class_name(view: &AnyObject) -> String {
    view.class().name().to_string_lossy().into_owned()
}

fn label_of(view: &AnyObject) -> Option<String> {
    let label: Option<Retained<NSString>> = unsafe { msg_send![view, accessibilityLabel] };

    label
        .map(|label| label.to_string().trim().to_owned())
        .filter(|label| !label.is_empty())
}

fn identified_path(view: &AnyObject) -> Vec<String> {
    let mut path = Vec::new();
    let mut current = Some(view.retain());

    while let Some(view) = current {
        if let Some(identifier) = identifier_of(&view).filter(|identifier| !identifier.is_empty()) {
            path.push(identifier);
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    path
}

fn fraction_frame(window: &AnyObject, view: &AnyObject) -> [f64; 4] {
    let bounds: CGRect = unsafe { msg_send![view, bounds] };
    let frame: CGRect = unsafe { msg_send![view, convertRect: bounds, toView: window] };
    let screen: CGRect = unsafe { msg_send![window, bounds] };
    let width = screen.size.width.max(1.0);
    let height = screen.size.height.max(1.0);

    [
        frame.origin.x / width,
        frame.origin.y / height,
        frame.size.width / width,
        frame.size.height / height,
    ]
}

fn topmost_hit(x: f64, y: f64) -> Option<(Retained<AnyObject>, Retained<AnyObject>)> {
    scene_windows().into_iter().rev().find_map(|window| {
        let hidden: bool = unsafe { msg_send![&*window, isHidden] };

        if hidden {
            return None;
        }

        let bounds: CGRect = unsafe { msg_send![&*window, bounds] };
        let point = CGPoint::new(x * bounds.size.width, y * bounds.size.height);
        let nothing: *const AnyObject = core::ptr::null();

        let hit: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*window, hitTest: point, withEvent: nothing] };

        hit.filter(|hit| !core::ptr::eq(&**hit, &*window))
            .map(|hit| (window, hit))
    })
}

pub(super) fn identify_at(x: f64, y: f64) -> Option<serde_json::Value> {
    let (window, hit) = topmost_hit(x, y)?;
    let path = identified_path(&hit);
    let mut current = Some(hit.clone());
    let mut chosen = hit.clone();

    while let Some(view) = current {
        if identifier_of(&view).is_some_and(|identifier| !identifier.is_empty()) {
            chosen = view;
            break;
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    let identifier = identifier_of(&chosen).filter(|identifier| !identifier.is_empty());
    let label = label_of(&chosen).or_else(|| label_of(&hit));
    let mut found = astral_core::app::node_pick::described(
        identifier,
        label,
        path,
        fraction_frame(&window, &chosen),
    );
    found["kind"] = serde_json::json!(class_name(&hit));

    Some(found)
}

fn focus_text_input(view: &AnyObject) -> bool {
    if !is_kind(view, class!(UITextView)) && !is_kind(view, class!(UITextField)) {
        return false;
    }

    let focused: bool = unsafe { msg_send![view, becomeFirstResponder] };

    focused
}

pub(super) fn tap_at(x: f64, y: f64, hold: bool) -> Option<serde_json::Value> {
    let (window, hit) = topmost_hit(x, y)?;

    if hold {
        return (hold_inserted(&hit) || open_message_actions(&hit) || fire_hold_recognizer(&hit))
            .then(|| identify_at(x, y))
            .flatten();
    }

    let mut current = Some(hit.clone());

    while let Some(view) = current {
        if core::ptr::eq(&*view, &*window) {
            break;
        }

        if focus_text_input(&view) || activate(&view) {
            let mut found = astral_core::app::node_pick::described(
                identifier_of(&view).filter(|identifier| !identifier.is_empty()),
                label_of(&view),
                identified_path(&view),
                fraction_frame(&window, &view),
            );
            found["kind"] = serde_json::json!(class_name(&view));

            return Some(found);
        }

        current = unsafe { msg_send![&*view, superview] };
    }

    None
}

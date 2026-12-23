use astral_core::app;
use astral_core::app::pressable::Pressable;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSString;

use super::targets::{guest_tap, identifier_of, is_kind, slider_target, superview, target};

use super::{
    COPY_NONATOMIC, EXPRESSION_TAP_KEY, FALLBACK_TAP_KEY, HIERARCHY_DEPTH, LONG_PRESS_KEY,
    RETAIN_NONATOMIC, ROUTE_DEPTH, ROUTED_KEY, SLIDER_KEY, TOUCH_UP_INSIDE_OR_OUTSIDE, associate,
    associated, log,
};

fn subviews(view: &AnyObject) -> Vec<Retained<AnyObject>> {
    let children: Retained<objc2_foundation::NSArray<AnyObject>> =
        unsafe { msg_send![view, subviews] };

    children.to_vec()
}

fn find_slider(view: &AnyObject) -> Option<Retained<AnyObject>> {
    if is_kind(view, Some(class!(UISlider))) {
        return Some(view.retain());
    }

    subviews(view).iter().find_map(|child| find_slider(child))
}

fn class_name(object: &AnyObject) -> String {
    object.class().name().to_string_lossy().into_owned()
}

fn hierarchy(view: &AnyObject, depth: usize) -> String {
    let mut text = format!("{}{}", " ".repeat(depth * 2), class_name(view));

    if depth < HIERARCHY_DEPTH {
        for child in subviews(view) {
            text.push('\n');
            text.push_str(&hierarchy(&child, depth + 1));
        }
    }

    text
}

pub(super) fn route_slider(view: &AnyObject, identifier: &str) {
    let Some(slider) = find_slider(view) else {
        log(&format!(
            "phoenix: no UISlider under {identifier}:\n{}",
            hierarchy(view, 0)
        ));
        return;
    };

    if associated(&slider, &SLIDER_KEY).is_some() {
        return;
    }

    let minimum: f32 = unsafe { msg_send![&*slider, minimumValue] };
    let maximum: f32 = unsafe { msg_send![&*slider, maximumValue] };
    log(&format!(
        "phoenix: routed {identifier} ({} in {}, {minimum:.0} to {maximum:.0})",
        class_name(&slider),
        class_name(view)
    ));
    associate(
        &slider,
        &SLIDER_KEY,
        &NSString::from_str(identifier),
        COPY_NONATOMIC,
    );

    let _: () = unsafe {
        msg_send![&*slider, addTarget: slider_target(), action: sel!(changed:), forControlEvents: TOUCH_UP_INSIDE_OR_OUTSIDE]
    };
}

fn attach_long_press(view: &AnyObject, identifier: &str) {
    if !app::pressable::holds_long_action(identifier) || associated(view, &LONG_PRESS_KEY).is_some()
    {
        return;
    }

    let hold: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(UILongPressGestureRecognizer), alloc], initWithTarget: target(), action: sel!(longPressed:)]
    };
    let _: () = unsafe { msg_send![&*hold, setCancelsTouchesInView: true] };
    let _: () = unsafe { msg_send![view, addGestureRecognizer: &*hold] };
    associate(view, &LONG_PRESS_KEY, &hold, RETAIN_NONATOMIC);
}

fn tap_recognizer(action: Sel) -> Retained<AnyObject> {
    unsafe {
        msg_send![msg_send![class!(UITapGestureRecognizer), alloc], initWithTarget: target(), action: action]
    }
}

fn recognizers(view: &AnyObject) -> Vec<Retained<AnyObject>> {
    let list: Option<Retained<objc2_foundation::NSArray<AnyObject>>> =
        unsafe { msg_send![view, gestureRecognizers] };

    list.map(|list| list.to_vec()).unwrap_or_default()
}

pub(super) fn route_expression_tap(view: &AnyObject) {
    if associated(view, &EXPRESSION_TAP_KEY).is_some() {
        return;
    }

    let tap = tap_recognizer(sel!(tapped:));
    let _: () = unsafe { msg_send![&*tap, setDelegate: target()] };
    let _: () = unsafe { msg_send![view, addGestureRecognizer: &*tap] };

    for stock in recognizers(view) {
        if is_kind(&stock, guest_tap()) {
            let _: () = unsafe { msg_send![&*stock, requireGestureRecognizerToFail: &*tap] };
        }
    }

    associate(view, &EXPRESSION_TAP_KEY, &tap, RETAIN_NONATOMIC);
}

pub(super) fn route_view(view: &AnyObject) {
    crate::phoenix::message_menu::astral_track_overflow_action(view);
    let identifier = identifier_of(view);
    let overview_row = astral_core::settings::navigator::is_overview_row(&identifier);
    let mut routed_guest_tap = false;
    let mut candidate = Some(view.retain());
    let mut depth = 0;

    while let (Some(current), true) = (candidate, depth < ROUTE_DEPTH) {
        for recognizer in recognizers(&current) {
            if !is_kind(&recognizer, guest_tap()) {
                continue;
            }

            routed_guest_tap = true;

            if associated(&recognizer, &ROUTED_KEY).is_some() {
                continue;
            }

            if !overview_row {
                let nothing: *const AnyObject = core::ptr::null();
                let no_action: Option<Sel> = None;

                let _: () =
                    unsafe { msg_send![&*recognizer, removeTarget: nothing, action: no_action] };
            }

            let _: () =
                unsafe { msg_send![&*recognizer, addTarget: target(), action: sel!(tapped:)] };

            associate(
                &recognizer,
                &ROUTED_KEY,
                &objc2_foundation::NSNumber::new_bool(true),
                RETAIN_NONATOMIC,
            );
        }

        candidate = superview(&current);
        depth += 1;
    }

    attach_long_press(view, &identifier);
    let pressable = !matches!(app::pressable::pressable(&identifier), Pressable::Ignored);

    if routed_guest_tap || !pressable || associated(view, &FALLBACK_TAP_KEY).is_some() {
        return;
    }

    let tap = tap_recognizer(sel!(tapped:));
    let _: () = unsafe { msg_send![&*tap, setCancelsTouchesInView: false] };
    let _: () = unsafe { msg_send![view, addGestureRecognizer: &*tap] };
    associate(view, &FALLBACK_TAP_KEY, &tap, RETAIN_NONATOMIC);
}

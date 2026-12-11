use core::ffi::c_void;
use core::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::UIView;
use serde_json::Value;

use crate::runtime::ui::{
    UIFontWeightRegular, activate, anchor, discord_font, equal, fixed, without_autoresizing,
};

use super::palette::{muted_text, primary_text};
use super::spec::text_value;

use super::{
    BASE_FONT_KEY, RETAIN_NONATOMIC, UITextViewTextDidChangeNotification, VERTICAL, ns,
    objc_getAssociatedObject, objc_setAssociatedObject,
};

pub(super) fn mono_font(size: CGFloat) -> Retained<AnyObject> {
    let named: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(UIFont), fontWithName: &*ns("ggmono-Normal"), size: size] };

    named.unwrap_or_else(|| unsafe {
        msg_send![class!(UIFont), monospacedSystemFontOfSize: size, weight: UIFontWeightRegular]
    })
}

fn base_font_key() -> *const c_void {
    core::ptr::from_ref(&BASE_FONT_KEY).cast()
}

pub(super) fn base_font(label: &AnyObject) -> Retained<AnyObject> {
    let stored = unsafe { Retained::retain(objc_getAssociatedObject(label, base_font_key())) };

    stored.unwrap_or_else(|| unsafe { msg_send![label, font] })
}

pub(super) fn remember_base_font(label: &AnyObject, font: &AnyObject) {
    unsafe {
        objc_setAssociatedObject(
            core::ptr::from_ref(label).cast_mut(),
            base_font_key(),
            core::ptr::from_ref(font).cast_mut(),
            RETAIN_NONATOMIC,
        );
    };
}

pub(super) fn new_view(name: &AnyClass) -> Retained<AnyObject> {
    let view: Retained<AnyObject> = unsafe { msg_send![name, new] };

    view
}

pub(super) fn vertical_stack(spacing: CGFloat) -> Retained<AnyObject> {
    let stack = new_view(class!(UIStackView));
    let _: () = unsafe { msg_send![&*stack, setAxis: VERTICAL] };
    let _: () = unsafe { msg_send![&*stack, setSpacing: spacing] };
    without_autoresizing(&stack);

    stack
}

pub(super) fn set_hugging(view: &AnyObject, priority: f32, axis: isize) {
    let _: () = unsafe { msg_send![view, setContentHuggingPriority: priority, forAxis: axis] };
}

pub(super) fn set_resistance(view: &AnyObject, priority: f32, axis: isize) {
    let _: () = unsafe {
        msg_send![view, setContentCompressionResistancePriority: priority, forAxis: axis]
    };
}

pub(super) fn at_least(dimension: &AnyObject, constant: CGFloat) -> Retained<AnyObject> {
    unsafe { msg_send![dimension, constraintGreaterThanOrEqualToConstant: constant] }
}

pub(super) fn set_active(constraint: &AnyObject, active: bool) {
    let _: () = unsafe { msg_send![constraint, setActive: active] };
}

pub(super) fn set_constant(constraint: &AnyObject, constant: CGFloat) {
    let _: () = unsafe { msg_send![constraint, setConstant: constant] };
}

pub(super) fn set_text(object: &AnyObject, text: &str) {
    let _: () = unsafe { msg_send![object, setText: &*ns(text)] };
}

pub(super) fn text_of(object: &AnyObject) -> String {
    let text: Option<Retained<NSString>> = unsafe { msg_send![object, text] };

    text.map(|text| text.to_string()).unwrap_or_default()
}

pub(super) fn layer_of(view: &AnyObject) -> Retained<AnyObject> {
    unsafe { msg_send![view, layer] }
}

pub(super) fn set_corner_radius(view: &AnyObject, radius: CGFloat) {
    let _: () = unsafe { msg_send![&*layer_of(view), setCornerRadius: radius] };
}

pub(super) fn clip(view: &AnyObject) {
    let _: () = unsafe { msg_send![view, setClipsToBounds: true] };
}

pub(super) fn size_constraints(view: &AnyObject, width: CGFloat, height: CGFloat) {
    activate(&[
        fixed(&anchor(view, sel!(widthAnchor)), width),
        fixed(&anchor(view, sel!(heightAnchor)), height),
    ]);
}

pub(super) fn add_arranged(stack: &AnyObject, view: &AnyObject) {
    let _: () = unsafe { msg_send![stack, addArrangedSubview: view] };
}

pub(super) fn clear_arranged(stack: &AnyObject) {
    let views: Retained<NSArray<UIView>> = unsafe { msg_send![stack, arrangedSubviews] };

    for view in &views {
        let _: () = unsafe { msg_send![&*view, removeFromSuperview] };
    }
}

pub(super) fn arranged_count(stack: &AnyObject) -> usize {
    let views: Retained<NSArray<UIView>> = unsafe { msg_send![stack, arrangedSubviews] };

    views.count()
}

pub(super) fn pin_edges(content: &AnyObject, container: &AnyObject, padding: CGFloat) {
    activate(&[
        equal(
            &anchor(content, sel!(topAnchor)),
            &anchor(container, sel!(topAnchor)),
            padding,
        ),
        equal(
            &anchor(content, sel!(bottomAnchor)),
            &anchor(container, sel!(bottomAnchor)),
            -padding,
        ),
        equal(
            &anchor(content, sel!(leadingAnchor)),
            &anchor(container, sel!(leadingAnchor)),
            padding,
        ),
        equal(
            &anchor(content, sel!(trailingAnchor)),
            &anchor(container, sel!(trailingAnchor)),
            -padding,
        ),
    ]);
}

pub(super) fn observe_text(
    text: &AnyObject,
    change: impl Fn(&AnyObject) + 'static,
) -> Retained<AnyObject> {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
    let weak_text = Weak::from_retained(&text.retain());
    let block = RcBlock::new(move |_: NonNull<AnyObject>| {
        if let Some(text) = weak_text.load() {
            change(&text);
        }
    });

    unsafe {
        msg_send![&*center, addObserverForName: UITextViewTextDidChangeNotification, object: text, queue: &*main, usingBlock: &*block]
    }
}

pub(super) fn placeholder_for(text: &AnyObject, item: &Value) -> Retained<AnyObject> {
    let placeholder = new_view(class!(UILabel));
    set_text(&placeholder, &text_value(item, "placeholder"));
    let font: Retained<AnyObject> = unsafe { msg_send![text, font] };
    let _: () = unsafe { msg_send![&*placeholder, setFont: &*font] };
    let _: () = unsafe { msg_send![&*placeholder, setTextColor: &*muted_text()] };
    without_autoresizing(&placeholder);
    let _: () = unsafe { msg_send![&*placeholder, setHidden: !text_of(text).is_empty()] };

    placeholder
}

pub(super) fn input_text_view(initial: &str) -> Retained<AnyObject> {
    let text = new_view(class!(UITextView));
    let _: () = unsafe { msg_send![&*text, setFont: &*discord_font(16.0, UIFontWeightRegular)] };
    let _: () = unsafe { msg_send![&*text, setTextColor: &*primary_text()] };
    let _: () = unsafe { msg_send![&*text, setScrollEnabled: false] };
    set_text(&text, initial);

    text
}

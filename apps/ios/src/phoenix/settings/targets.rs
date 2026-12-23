use astral_core::app;
use astral_core::app::pressable::Pressable;
use astral_core::wire::pages;
use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{ClassType, class, define_class, msg_send};
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSString;

use crate::runtime::shared::Shared;

use super::rewrite::schedule_tween;

use super::{
    EDGE_SWIPE_DISTANCE, EXPRESSION_TAP_KEY, GESTURE_BEGAN, GESTURE_ENDED, GUEST_TAP,
    NAVIGATOR_QUEUE, SLIDER_KEY, SLIDER_TARGET, TARGET, associated,
};

fn navigate(work: impl FnOnce() + Send + 'static) {
    if let Some(queue) = NAVIGATOR_QUEUE.get() {
        queue.exec_async(work);
    }
}

pub(super) fn page_depth() -> i32 {
    pages::astral_page_depth()
}

pub(super) fn identifier_of(view: &AnyObject) -> String {
    let identifier: Option<Retained<NSString>> =
        unsafe { msg_send![view, accessibilityIdentifier] };

    identifier
        .map(|identifier| identifier.to_string())
        .unwrap_or_default()
}

pub(super) fn view_of(recognizer: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![recognizer, view] }
}

pub(super) fn superview(view: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![view, superview] }
}

pub(super) fn is_kind(object: &AnyObject, class: Option<&AnyClass>) -> bool {
    let Some(class) = class else {
        return false;
    };

    let kind: Bool = unsafe { msg_send![object, isKindOfClass: class] };

    kind.as_bool()
}

pub(super) fn guest_tap() -> Option<&'static AnyClass> {
    GUEST_TAP.get().copied().flatten()
}

fn location(recognizer: &AnyObject) -> CGPoint {
    let view = view_of(recognizer);

    unsafe { msg_send![recognizer, locationInView: view.as_deref()] }
}

fn translation(recognizer: &AnyObject) -> CGPoint {
    let view = view_of(recognizer);

    unsafe { msg_send![recognizer, translationInView: view.as_deref()] }
}

fn press_later(identifier: String) {
    DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
        DispatchQoS::UserInitiated,
    ))
    .exec_async(move || {
        app::pressable::press(&identifier);
    });
}

fn pressed_identifier(recognizer: &AnyObject) -> Option<String> {
    let boundary = view_of(recognizer)?;
    let point = location(recognizer);
    let nothing: *const AnyObject = core::ptr::null();

    let hit: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*boundary, hitTest: point, withEvent: nothing] };

    let mut candidate = Some(hit.unwrap_or_else(|| boundary.clone()));

    while let Some(view) = candidate {
        let identifier = identifier_of(&view);

        if !identifier.is_empty()
            && !matches!(app::pressable::pressable(&identifier), Pressable::Ignored)
        {
            return Some(identifier);
        }

        if core::ptr::eq(&*view, &*boundary) {
            return None;
        }

        candidate = superview(&view);
    }

    None
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralSettingsTarget"]
    pub(super) struct SettingsTarget;

    impl SettingsTarget {
        #[unsafe(method(edgeSwiped:))]
        fn edge_swiped(&self, recognizer: &AnyObject) {
            let state: isize = unsafe { msg_send![recognizer, state] };
            if state != GESTURE_ENDED || page_depth() == 0 || translation(recognizer).x < EDGE_SWIPE_DISTANCE {
                return;
            }
            navigate(|| {
                astral_core::settings::navigator::back();
            });
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn should_begin(&self, recognizer: &AnyObject) -> bool {
            should_begin(recognizer)
        }

        #[unsafe(method(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:))]
        fn simultaneous(&self, _recognizer: &AnyObject, _other: &AnyObject) -> bool {
            true
        }

        #[unsafe(method(gestureRecognizer:shouldBeRequiredToFailByGestureRecognizer:))]
        fn required_to_fail(&self, recognizer: &AnyObject, other: &AnyObject) -> bool {
            required_to_fail(recognizer, other)
        }

        #[unsafe(method(longPressed:))]
        fn long_pressed(&self, recognizer: &AnyObject) {
            let state: isize = unsafe { msg_send![recognizer, state] };
            if state != GESTURE_BEGAN {
                return;
            }
            let Some(identifier) = view_of(recognizer).map(|view| identifier_of(&view)) else {
                return;
            };
            DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
                DispatchQoS::UserInitiated,
            ))
            .exec_async(move || {
                app::pressable::long_press(&identifier);
            });
        }

        #[unsafe(method(tapped:))]
        fn tapped(&self, recognizer: &AnyObject) {
            let state: isize = unsafe { msg_send![recognizer, state] };
            if state != GESTURE_ENDED {
                return;
            }
            let Some(identifier) = pressed_identifier(recognizer) else {
                return;
            };
            match app::pressable::pressable(&identifier) {
                Pressable::Navigator => navigate(move || {
                    app::pressable::press(&identifier);
                    schedule_tween();
                }),
                Pressable::MessageAction => {
                    let pending = RcBlock::new(move || press_later(identifier.clone()));
                    crate::phoenix::message_menu::astral_dismiss_message_menu(&pending);
                }
                Pressable::Inserted => press_later(identifier),
                _ => {}
            }
        }
    }
);

fn should_begin(recognizer: &AnyObject) -> bool {
    if is_kind(recognizer, Some(class!(UITapGestureRecognizer))) {
        let identifier = view_of(recognizer)
            .map(|view| identifier_of(&view))
            .unwrap_or_default();
        return astral_core::lua::host::events::pick_expression(&identifier);
    }

    page_depth() > 0 && is_kind(recognizer, Some(class!(UIScreenEdgePanGestureRecognizer)))
}

fn is_expression_tap(view: &AnyObject, recognizer: &AnyObject) -> bool {
    associated(view, &EXPRESSION_TAP_KEY).is_some_and(|tap| core::ptr::eq(&*tap, recognizer))
}

fn is_descendant(view: &AnyObject, ancestor: &AnyObject) -> bool {
    let descendant: Bool = unsafe { msg_send![view, isDescendantOfView: ancestor] };

    descendant.as_bool()
}

fn required_to_fail(recognizer: &AnyObject, other: &AnyObject) -> bool {
    let Some(view) = view_of(recognizer) else {
        return false;
    };

    if !is_expression_tap(&view, recognizer) {
        return false;
    }

    let Some(other_view) = view_of(other) else {
        return false;
    };

    if is_expression_tap(&other_view, other) {
        return false;
    }

    let tap = is_kind(other, guest_tap()) || is_kind(other, Some(class!(UITapGestureRecognizer)));

    tap && (is_descendant(&view, &other_view) || is_descendant(&other_view, &view))
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralSliderTarget"]
    pub(super) struct SliderTarget;

    impl SliderTarget {
        #[unsafe(method(changed:))]
        fn changed(&self, slider: &AnyObject) {
            let Some(identifier) = associated(slider, &SLIDER_KEY) else {
                return;
            };
            let identifier: Retained<NSString> = unsafe { msg_send![&*identifier, description] };
            let identifier = identifier.to_string();
            let minimum: f32 = unsafe { msg_send![slider, minimumValue] };
            let maximum: f32 = unsafe { msg_send![slider, maximumValue] };
            let value: f32 = unsafe { msg_send![slider, value] };
            let span = maximum - minimum;
            let fraction = if span > 0.0 { f64::from((value - minimum) / span) } else { 0.0 };
            navigate(move || {
                astral_core::settings::navigator::slide(&identifier, fraction);
            });
        }
    }
);

pub(super) fn target() -> &'static SettingsTarget {
    TARGET
        .get_or_init(|| Shared(unsafe { msg_send![SettingsTarget::class(), new] }))
        .get()
}

pub(super) fn slider_target() -> &'static SliderTarget {
    SLIDER_TARGET
        .get_or_init(|| Shared(unsafe { msg_send![SliderTarget::class(), new] }))
        .get()
}

use core::cell::Cell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSArray;
use serde_json::{Value, json};

use astral_core::lua::enums::Event;

const DARK_STYLE: isize = 2;
const BODY_POINTS: f64 = 17.0;

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

fn appearance_of(traits: &AnyObject) -> &'static str {
    let style: isize = unsafe { msg_send![traits, userInterfaceStyle] };

    if style == DARK_STYLE { "dark" } else { "light" }
}

fn font_scale_of(traits: &AnyObject) -> f64 {
    let metrics: Retained<AnyObject> = unsafe { msg_send![class!(UIFontMetrics), defaultMetrics] };

    let scaled: f64 = unsafe {
        msg_send![&*metrics, scaledValueForValue: BODY_POINTS, compatibleWithTraitCollection: traits]
    };

    (scaled / BODY_POINTS * 100.0).round() / 100.0
}

fn scene_of(window: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![window, windowScene] }
}

pub fn traits_json(window: &AnyObject) -> Value {
    let source = scene_of(window).unwrap_or_else(|| window.retain());
    let traits: Retained<AnyObject> = unsafe { msg_send![&*source, traitCollection] };

    json!({ "appearance": appearance_of(&traits), "font_scale": font_scale_of(&traits) })
}

fn trait_classes() -> Option<Retained<NSArray<AnyObject>>> {
    let style = AnyClass::get(c"UITraitUserInterfaceStyle")?;
    let size = AnyClass::get(c"UITraitPreferredContentSizeCategory")?;

    let classes: [&AnyObject; 2] = unsafe {
        [
            &*core::ptr::from_ref(style).cast(),
            &*core::ptr::from_ref(size).cast(),
        ]
    };

    Some(NSArray::from_slice(&classes))
}

fn traits_changed(environment: *mut AnyObject, previous: *mut AnyObject) {
    let (Some(environment), Some(previous)) = (unsafe { environment.as_ref() }, unsafe {
        previous.as_ref()
    }) else {
        return;
    };

    let current: Retained<AnyObject> = unsafe { msg_send![environment, traitCollection] };

    astral_core::app::theme_schedule::system_appearance_changed(appearance_of(&current) == "dark");

    if appearance_of(&current) != appearance_of(previous) {
        crate::launch::bootstrap::emit_host_event(Event::AppearanceChange);
    }

    if font_scale_of(&current).to_bits() != font_scale_of(previous).to_bits() {
        crate::launch::bootstrap::emit_host_event(Event::FontScaleChange);
    }
}

pub fn watch() {
    if WATCHING.get() {
        return;
    }

    let Some(scene) = crate::phoenix::image::window().and_then(|window| scene_of(&window)) else {
        return;
    };

    let responds: Bool = unsafe {
        msg_send![&*scene, respondsToSelector: sel!(registerForTraitChanges:withHandler:)]
    };

    let Some(classes) = trait_classes().filter(|_| responds.as_bool()) else {
        return;
    };

    WATCHING.set(true);
    let traits: Retained<AnyObject> = unsafe { msg_send![&*scene, traitCollection] };
    astral_core::app::theme_schedule::system_appearance_changed(appearance_of(&traits) == "dark");
    let handler = RcBlock::new(traits_changed);

    let _: Retained<AnyObject> =
        unsafe { msg_send![&*scene, registerForTraitChanges: &*classes, withHandler: &*handler] };
}

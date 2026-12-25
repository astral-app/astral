use core::ffi::{CStr, c_void};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;

use astral_core::app::glass::{Area, Glass, Style, is_bar};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGRect};
use objc2_foundation::NSArray;

use crate::runtime::{core_graphics, swizzle};

const REGULAR_GLASS: isize = 0;
const CLEAR_GLASS: isize = 1;
const RETAIN_NONATOMIC: usize = 1;
const CORNER_DEPTH: usize = 3;
const SURFACE_DEPTH: usize = 2;
const SHEET_TINT: CGFloat = 0.6;
const OPAQUE: CGFloat = 1.0;
const DISCORD_CLASSES: &str = "LibdiscordHost";
const PHOENIX_BLUR: &str = "BlurView";
const REACT_BLUR: &str = "CustomIntensityVisualEffectView";

const SHEET_CONTROLLER: &CStr =
    c"_TtC14LibdiscordHostP33_B70D7B7ADF6E880B18398AFC16AF0A7B15SheetController";

type SetEffect = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
type Layout = unsafe extern "C-unwind" fn(*mut AnyObject, Sel);

static ORIGINAL_SET_EFFECT: OnceLock<SetEffect> = OnceLock::new();
static ORIGINAL_LAYOUT: OnceLock<Layout> = OnceLock::new();
static ORIGINAL_SHEET_LOOK: OnceLock<Layout> = OnceLock::new();
static BLUR_KEY: u8 = 0;

unsafe extern "C" {
    fn UIAccessibilityIsReduceTransparencyEnabled() -> Bool;
    fn CGColorGetAlpha(color: *const core_graphics::CGColor) -> CGFloat;
    fn objc_setAssociatedObject(
        object: *mut AnyObject,
        key: *const c_void,
        value: *mut AnyObject,
        policy: usize,
    );
    fn objc_getAssociatedObject(object: *const AnyObject, key: *const c_void) -> *mut AnyObject;
}

thread_local! {
    static GLASS: Cell<Glass> = const {
        Cell::new(Glass {
            style: Style::Off,
            tint: 0,
        })
    };
    static OURS: RefCell<HashMap<usize, bool>> = RefCell::new(HashMap::new());
}

fn glass_class() -> Option<&'static AnyClass> {
    AnyClass::get(c"UIGlassEffect")
}

pub fn follow(glass: Glass) -> bool {
    if glass_class().is_none() {
        return false;
    }

    DispatchQueue::main().exec_async(move || {
        if GLASS.replace(glass) == glass {
            return;
        }

        if glass.style != Style::Off {
            install();
        }

        refresh_windows();
    });

    true
}

fn is_drawn() -> bool {
    GLASS.get().style != Style::Off
        && !unsafe { UIAccessibilityIsReduceTransparencyEnabled() }.as_bool()
}

fn is_discords_blur(view: &AnyObject) -> bool {
    let class = view.class();
    let key = core::ptr::from_ref(class) as usize;

    OURS.with_borrow_mut(|known| {
        *known.entry(key).or_insert_with(|| {
            let name = class.name().to_string_lossy();
            name.contains(REACT_BLUR)
                || name.contains(DISCORD_CLASSES) && name.ends_with(PHOENIX_BLUR)
        })
    })
}

fn tint_color(tint: u32) -> Option<Retained<AnyObject>> {
    let [alpha, red, green, blue] = tint.to_be_bytes();
    let color = (alpha != 0).then(|| core_graphics::rgb(red, green, blue))?;

    Some(faded(&color, CGFloat::from(alpha) / 255.0))
}

fn faded(color: &AnyObject, alpha: CGFloat) -> Retained<AnyObject> {
    unsafe { msg_send![color, colorWithAlphaComponent: alpha] }
}

fn new_glass(tint: Option<Retained<AnyObject>>) -> Option<Retained<AnyObject>> {
    let glass = GLASS.get();

    let style = if glass.style == Style::Clear {
        CLEAR_GLASS
    } else {
        REGULAR_GLASS
    };

    let effect: Retained<AnyObject> = unsafe { msg_send![glass_class()?, effectWithStyle: style] };

    if let Some(color) = tint_color(glass.tint).or(tint) {
        let _: () = unsafe { msg_send![&*effect, setTintColor: &*color] };
    }

    Some(effect)
}

fn effect_of(view: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![view, effect] }
}

fn is_glass(effect: &AnyObject) -> bool {
    glass_class().is_some_and(|class| unsafe { msg_send![effect, isKindOfClass: class] })
}

fn blur_key() -> *const c_void {
    core::ptr::from_ref(&BLUR_KEY).cast()
}

fn kept_blur(view: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { Retained::retain(objc_getAssociatedObject(view, blur_key())) }
}

fn keep_blur(view: &AnyObject, blur: Option<&AnyObject>) {
    let blur = blur.map_or(core::ptr::null_mut(), |blur| {
        core::ptr::from_ref(blur).cast_mut()
    });

    unsafe {
        objc_setAssociatedObject(
            core::ptr::from_ref(view).cast_mut(),
            blur_key(),
            blur,
            RETAIN_NONATOMIC,
        );
    }
}

fn put_effect(view: &AnyObject, effect: Option<&AnyObject>) {
    let Some(original) = ORIGINAL_SET_EFFECT.get() else {
        return;
    };

    let effect = effect.map_or(core::ptr::null_mut(), |effect| {
        core::ptr::from_ref(effect).cast_mut()
    });

    let view = core::ptr::from_ref(view).cast_mut();
    let change = RcBlock::new(move || unsafe { original(view, sel!(setEffect:), effect) });
    let _: () = unsafe { msg_send![class!(UIView), performWithoutAnimation: &*change] };
}

fn superview(view: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![view, superview] }
}

fn is_in_a_list(view: &AnyObject) -> bool {
    core::iter::successors(superview(view), |parent| superview(parent)).any(|parent| {
        let is_scroll: bool = unsafe { msg_send![&*parent, isKindOfClass: class!(UIScrollView)] };
        is_scroll
    })
}

fn has_mask(view: &AnyObject) -> bool {
    let mask: Option<Retained<AnyObject>> = unsafe { msg_send![view, maskView] };
    let layer: Retained<AnyObject> = unsafe { msg_send![view, layer] };
    let layer_mask: Option<Retained<AnyObject>> = unsafe { msg_send![&*layer, mask] };

    mask.is_some() || layer_mask.is_some()
}

fn area(rect: CGRect) -> Area {
    Area {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}

fn suits(view: &AnyObject) -> bool {
    let window: Option<Retained<AnyObject>> = unsafe { msg_send![view, window] };

    let Some(window) = window else {
        return false;
    };

    let bounds: CGRect = unsafe { msg_send![view, bounds] };
    let screen: CGRect = unsafe { msg_send![&*window, bounds] };
    let nowhere: *const AnyObject = core::ptr::null();
    let placed: CGRect = unsafe { msg_send![view, convertRect: bounds, toView: nowhere] };

    is_bar(area(placed), area(screen)) && !has_mask(view) && !is_in_a_list(view)
}

fn corner_radius(view: &AnyObject) -> CGFloat {
    let radius = |view: &AnyObject| -> CGFloat {
        let layer: Retained<AnyObject> = unsafe { msg_send![view, layer] };
        unsafe { msg_send![&*layer, cornerRadius] }
    };

    let own = radius(view);

    if own > 0.0 {
        return own;
    }

    core::iter::successors(superview(view), |parent| superview(parent))
        .take(CORNER_DEPTH)
        .map(|parent| radius(&parent))
        .find(|radius| *radius > 0.0)
        .unwrap_or_default()
}

fn round_like_its_surroundings(view: &AnyObject) {
    let (Some(radii), Some(corners)) = (
        AnyClass::get(c"UICornerRadius"),
        AnyClass::get(c"UICornerConfiguration"),
    ) else {
        return;
    };

    let radius: Retained<AnyObject> = unsafe { msg_send![radii, fixedRadius: corner_radius(view)] };

    let shape: Retained<AnyObject> =
        unsafe { msg_send![corners, configurationWithUniformRadius: &*radius] };

    let _: () = unsafe { msg_send![view, setCornerConfiguration: &*shape] };
}

fn settle(view: &AnyObject) {
    let Some(effect) = effect_of(view) else {
        return;
    };

    let is_wanted = is_drawn() && suits(view);

    match (is_wanted, is_glass(&effect)) {
        (true, false) => {
            keep_blur(view, Some(&effect));
            put_effect(view, new_glass(None).as_deref());
            round_like_its_surroundings(view);
        }
        (false, true) => {
            if let Some(blur) = kept_blur(view) {
                put_effect(view, Some(&blur));
                keep_blur(view, None);
            }
        }
        _ => {}
    }
}

unsafe extern "C-unwind" fn set_effect(
    view: *mut AnyObject,
    selector: Sel,
    effect: *mut AnyObject,
) {
    let (Some(original), Some(target)) = (ORIGINAL_SET_EFFECT.get(), unsafe { view.as_ref() })
    else {
        return;
    };

    if !is_discords_blur(target) {
        return unsafe { original(view, selector, effect) };
    }

    let shows_glass = effect_of(target).is_some_and(|shown| is_glass(&shown));

    match unsafe { effect.as_ref() } {
        Some(blur) if shows_glass && is_drawn() => keep_blur(target, Some(blur)),
        _ => {
            unsafe { original(view, selector, effect) };
            settle(target);
        }
    }
}

unsafe extern "C-unwind" fn layout(view: *mut AnyObject, selector: Sel) {
    if let Some(original) = ORIGINAL_LAYOUT.get() {
        unsafe { original(view, selector) };
    }

    if let Some(view) = unsafe { view.as_ref() }
        && is_discords_blur(view)
    {
        settle(view);
    }
}

fn is_opaque(color: &AnyObject) -> bool {
    unsafe { CGColorGetAlpha(core_graphics::color_of(color)) >= OPAQUE }
}

fn subviews(view: &AnyObject) -> Retained<NSArray<AnyObject>> {
    unsafe { msg_send![view, subviews] }
}

fn clear_surface(view: &AnyObject, depth: usize) -> Option<Retained<AnyObject>> {
    let color: Option<Retained<AnyObject>> = unsafe { msg_send![view, backgroundColor] };

    if let Some(color) = color.filter(|color| is_opaque(color)) {
        let clear: Retained<AnyObject> = unsafe { msg_send![class!(UIColor), clearColor] };
        let _: () = unsafe { msg_send![view, setBackgroundColor: &*clear] };
        return Some(color);
    }

    let deeper = depth.checked_sub(1)?;
    let children = subviews(view);

    if children.count() != 1 {
        return None;
    }

    clear_surface(&children.objectAtIndex(0), deeper)
}

fn sheet_detents(controller: &AnyObject) -> Option<Retained<NSArray<AnyObject>>> {
    let sheet: Option<Retained<AnyObject>> =
        unsafe { msg_send![controller, sheetPresentationController] };

    let detents: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*sheet?, detents] };
    let first = detents.firstObject()?;

    let takes_glass: bool =
        unsafe { msg_send![&*first, respondsToSelector: sel!(setBackgroundEffect:)] };

    takes_glass.then_some(detents)
}

fn frost_sheet(controller: &AnyObject) -> Option<()> {
    let detents = is_drawn().then(|| sheet_detents(controller)).flatten()?;
    let view: Option<Retained<AnyObject>> = unsafe { msg_send![controller, viewIfLoaded] };
    let color = clear_surface(&*view?, SURFACE_DEPTH)?;
    let effect = new_glass(Some(faded(&color, SHEET_TINT)))?;

    for detent in detents.iter() {
        let _: () = unsafe { msg_send![&*detent, setBackgroundEffect: &*effect] };
    }

    Some(())
}

unsafe extern "C-unwind" fn sheet_look(controller: *mut AnyObject, selector: Sel) {
    if let Some(original) = ORIGINAL_SHEET_LOOK.get() {
        unsafe { original(controller, selector) };
    }

    if let Some(controller) = unsafe { controller.as_ref() } {
        frost_sheet(controller);
    }
}

fn replace<F: Copy>(class: &AnyClass, selector: Sel, replacement: Imp, original: &OnceLock<F>) {
    if original.get().is_some() {
        return;
    }

    if let Some(previous) = unsafe { swizzle::install(class, selector, replacement) } {
        let _ = original.set(unsafe { core::mem::transmute_copy::<Imp, F>(&previous) });
    }
}

fn install() {
    let effect: SetEffect = set_effect;
    let views: Layout = layout;
    let sheets: Layout = sheet_look;

    replace(
        class!(UIVisualEffectView),
        sel!(setEffect:),
        unsafe { core::mem::transmute::<SetEffect, Imp>(effect) },
        &ORIGINAL_SET_EFFECT,
    );
    replace(
        class!(UIVisualEffectView),
        sel!(layoutSubviews),
        unsafe { core::mem::transmute::<Layout, Imp>(views) },
        &ORIGINAL_LAYOUT,
    );

    if let Some(controller) = AnyClass::get(SHEET_CONTROLLER) {
        replace(
            controller,
            sel!(applyAppearance),
            unsafe { core::mem::transmute::<Layout, Imp>(sheets) },
            &ORIGINAL_SHEET_LOOK,
        );
    }
}

fn redraw(view: &AnyObject) {
    let is_effect_view: bool =
        unsafe { msg_send![view, isKindOfClass: class!(UIVisualEffectView)] };

    if is_effect_view && is_discords_blur(view) {
        if let Some(blur) = kept_blur(view) {
            put_effect(view, Some(&blur));
        }

        settle(view);
        return;
    }

    for child in subviews(view).iter() {
        redraw(&child);
    }
}

fn refresh_windows() {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application, connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };

    for scene in scenes.iter() {
        let has_windows: bool = unsafe { msg_send![&*scene, respondsToSelector: sel!(windows)] };

        if !has_windows {
            continue;
        }

        let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scene, windows] };

        for window in windows.iter() {
            redraw(&window);
        }
    }
}

use std::sync::{Once, OnceLock};

use astral_core::lua::enums::Event;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_core_foundation::CGPoint;

use crate::runtime::swizzle::{Kind, replace};

const RECOGNIZED: isize = 3;

type Selected = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject);
type DoubleTapped = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

static ORIGINAL_SELECTED: OnceLock<Selected> = OnceLock::new();
static ORIGINAL_DOUBLE_TAPPED: OnceLock<DoubleTapped> = OnceLock::new();

fn message_in_row(list: &AnyObject, path: &AnyObject) -> u64 {
    let cell: Option<Retained<AnyObject>> =
        unsafe { msg_send![list, cellForItemAtIndexPath: path] };

    cell.map_or(0, |cell| super::message_menu::message_in(&cell, 0))
}

fn double_tapped_message(recognizer: &AnyObject) -> Option<u64> {
    let state: isize = unsafe { msg_send![recognizer, state] };

    if state != RECOGNIZED {
        return None;
    }

    let list: Option<Retained<AnyObject>> = unsafe { msg_send![recognizer, view] };
    let list = list?;
    let point: CGPoint = unsafe { msg_send![recognizer, locationInView: &*list] };
    let path: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*list, indexPathForItemAtPoint: point] };

    Some(message_in_row(&list, &*path?))
}

unsafe extern "C-unwind" fn selected(
    delegate: *mut AnyObject,
    selector: Sel,
    list: *mut AnyObject,
    path: *mut AnyObject,
) {
    let handled = match unsafe { (list.as_ref(), path.as_ref()) } {
        (Some(list), Some(path)) => {
            let message = message_in_row(list, path);
            astral_core::app::press_message(Event::MessagePress, message)
        }
        _ => false,
    };

    if !handled && let Some(original) = ORIGINAL_SELECTED.get() {
        unsafe { original(delegate, selector, list, path) };
    }
}

unsafe extern "C-unwind" fn double_tapped(
    gestures: *mut AnyObject,
    selector: Sel,
    recognizer: *mut AnyObject,
) {
    let message = unsafe { recognizer.as_ref() }.and_then(double_tapped_message);
    let handled = message
        .is_some_and(|message| astral_core::app::press_message(Event::MessageDoublePress, message));

    if !handled && let Some(original) = ORIGINAL_DOUBLE_TAPPED.get() {
        unsafe { original(gestures, selector, recognizer) };
    }
}

pub fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        if let Some(list) = AnyClass::get(c"LibdiscordHost.ListBox") {
            let replacement = unsafe { core::mem::transmute::<Selected, Imp>(selected) };
            let selector = sel!(collectionView:didSelectItemAtIndexPath:);

            if let Some(original) = unsafe { replace(list, &Kind::Instance, selector, replacement) }
            {
                let _ = ORIGINAL_SELECTED
                    .set(unsafe { core::mem::transmute::<Imp, Selected>(original) });
            }
        }

        if let Some(gestures) = AnyClass::get(c"LibdiscordHost.RowGestures") {
            let replacement = unsafe { core::mem::transmute::<DoubleTapped, Imp>(double_tapped) };

            if let Some(original) =
                unsafe { replace(gestures, &Kind::Instance, sel!(doubleTapped:), replacement) }
            {
                let _ = ORIGINAL_DOUBLE_TAPPED
                    .set(unsafe { core::mem::transmute::<Imp, DoubleTapped>(original) });
            }
        }
    });
}

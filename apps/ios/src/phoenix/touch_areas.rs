use astral_core::app::touch_area::{self, Area, Finger, PREFIX, Phase};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::NSArray;

use crate::phoenix::message_menu::{ancestors, identifier_of};

const BEGAN: isize = 0;
const MOVED: isize = 1;
const STATIONARY: isize = 2;

fn address(object: &AnyObject) -> u64 {
    core::ptr::from_ref(object).addr() as u64
}

fn finger(touch: &AnyObject) -> Finger {
    let phase: isize = unsafe { msg_send![touch, phase] };
    let window: *const AnyObject = core::ptr::null();
    let point: CGPoint = unsafe { msg_send![touch, locationInView: window] };

    Finger {
        id: address(touch),
        phase: match phase {
            BEGAN => Phase::Down,
            MOVED | STATIONARY => Phase::Move,
            _ => Phase::Up,
        },
        x: point.x,
        y: point.y,
    }
}

fn area_at(touch: &AnyObject) -> Option<Area> {
    let view: Option<Retained<AnyObject>> = unsafe { msg_send![touch, view] };

    ancestors(&*view?).find_map(|view| {
        let identifier = identifier_of(&view).filter(|name| name.starts_with(PREFIX))?;
        let bounds: CGRect = unsafe { msg_send![&*view, bounds] };
        let window: *const AnyObject = core::ptr::null();
        let frame: CGRect = unsafe { msg_send![&*view, convertRect: bounds, toView: window] };

        Some(Area {
            identifier,
            x: frame.origin.x,
            y: frame.origin.y,
            width: frame.size.width,
            height: frame.size.height,
        })
    })
}

fn is_in(touch: &AnyObject, window: &AnyObject) -> bool {
    let shown: Option<Retained<AnyObject>> = unsafe { msg_send![touch, window] };

    shown.is_some_and(|shown| core::ptr::eq(&raw const *shown, window))
}

/// Whether the event belongs to an addon's touch area, which keeps it from Discord.
pub fn takes(window: &AnyObject, event: &AnyObject) -> bool {
    if !touch_area::wanted() {
        return false;
    }

    let touches: Retained<AnyObject> = unsafe { msg_send![event, allTouches] };
    let touches: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*touches, allObjects] };
    let touches: Vec<Retained<AnyObject>> = touches
        .iter()
        .filter(|touch| is_in(touch, window))
        .collect();

    if touches.is_empty() {
        return false;
    }

    let fingers: Vec<Finger> = touches.iter().map(|touch| finger(touch)).collect();

    touch_area::touched(address(window), &fingers, |_| {
        touches.first().and_then(|touch| area_at(touch))
    })
}

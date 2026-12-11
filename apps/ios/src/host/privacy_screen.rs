use core::cell::{Cell, RefCell};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSString};

const REGULAR_BLUR: isize = 4;
const FLEXIBLE_SIZE: usize = 2 | 16;

unsafe extern "C" {
    static UIApplicationDidBecomeActiveNotification: &'static NSString;
    static UIApplicationWillResignActiveNotification: &'static NSString;
}

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static OBSERVING: Cell<bool> = const { Cell::new(false) };
    static COVER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

fn key_window() -> Option<Retained<AnyObject>> {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application, connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };

    scenes
        .iter()
        .filter(|scene| unsafe { msg_send![&**scene, isKindOfClass: class!(UIWindowScene)] })
        .find_map(|scene| {
            let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scene, windows] };
            windows
                .iter()
                .find(|window| unsafe { msg_send![&**window, isKeyWindow] })
        })
}

fn cover() {
    if !ENABLED.get() || COVER.with_borrow(Option::is_some) {
        return;
    }

    let Some(window) = key_window() else {
        return;
    };

    let bounds: CGRect = unsafe { msg_send![&*window, bounds] };

    let effect: Retained<AnyObject> =
        unsafe { msg_send![class!(UIBlurEffect), effectWithStyle: REGULAR_BLUR] };

    let view: Allocated<AnyObject> = unsafe { msg_send![class!(UIVisualEffectView), alloc] };
    let view: Retained<AnyObject> = unsafe { msg_send![view, initWithEffect: &*effect] };
    let _: () = unsafe { msg_send![&*view, setFrame: bounds] };
    let _: () = unsafe { msg_send![&*view, setAutoresizingMask: FLEXIBLE_SIZE] };
    let _: () = unsafe { msg_send![&*window, addSubview: &*view] };
    COVER.set(Some(view));
}

fn uncover() {
    if let Some(view) = COVER.take() {
        let _: () = unsafe { msg_send![&*view, removeFromSuperview] };
    }
}

fn observe(center: &AnyObject, name: &NSString, action: fn()) {
    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
    let handler = RcBlock::new(move |_: *mut AnyObject| action());
    let nothing: *const AnyObject = core::ptr::null();

    let _: Retained<AnyObject> = unsafe {
        msg_send![center, addObserverForName: name, object: nothing, queue: &*main, usingBlock: &*handler]
    };
}

fn start_observing() {
    if OBSERVING.replace(true) {
        return;
    }

    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    observe(
        &center,
        unsafe { UIApplicationWillResignActiveNotification },
        cover,
    );
    observe(
        &center,
        unsafe { UIApplicationDidBecomeActiveNotification },
        uncover,
    );
}

pub fn set(on: bool) {
    DispatchQueue::main().exec_async(move || {
        ENABLED.set(on);

        if on {
            start_observing();
        } else {
            uncover();
        }
    });
}

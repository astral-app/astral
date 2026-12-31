use core::cell::{Cell, RefCell};
use core::time::Duration;

use astral_core::app::stand_aside::{question, try_again};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSString};

use crate::launch::bootstrap::{after, preferred_languages, state_directory, when_active};

const ASK_AFTER: Duration = Duration::from_secs(2);
const FOREGROUND_ACTIVE: isize = 0;
const ALERT_STYLE: isize = 1;
const DEFAULT_ACTION: isize = 0;
const CANCEL_ACTION: isize = 1;
const ABOVE_ALERTS: CGFloat = 1.0;

unsafe extern "C" {
    static UIWindowLevelAlert: CGFloat;
}

thread_local! {
    static ASKED: Cell<bool> = const { Cell::new(false) };
    static WINDOW: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

fn active_scene() -> Option<Retained<AnyObject>> {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application, connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };

    scenes
        .iter()
        .filter(|scene| unsafe { msg_send![&**scene, isKindOfClass: class!(UIWindowScene)] })
        .find(|scene| {
            let state: isize = unsafe { msg_send![&**scene, activationState] };
            state == FOREGROUND_ACTIVE
        })
}

fn own_window(scene: &AnyObject) -> (Retained<AnyObject>, Retained<AnyObject>) {
    let window: Retained<AnyObject> =
        unsafe { msg_send![msg_send![class!(UIWindow), alloc], initWithWindowScene: scene] };

    let controller: Retained<AnyObject> = unsafe { msg_send![class!(UIViewController), new] };

    unsafe {
        let _: () = msg_send![&*window, setRootViewController: &*controller];
        let _: () = msg_send![&*window, setWindowLevel: UIWindowLevelAlert + ABOVE_ALERTS];
        let _: () = msg_send![&*window, setHidden: false];
    }

    (window, controller)
}

fn add_action(alert: &AnyObject, title: &str, style: isize, chosen: fn()) {
    let handler = RcBlock::new(move |_: *mut AnyObject| chosen());

    let action: Retained<AnyObject> = unsafe {
        msg_send![class!(UIAlertAction), actionWithTitle: &*NSString::from_str(title), style: style, handler: &*handler]
    };

    let _: () = unsafe { msg_send![alert, addAction: &*action] };
}

fn close() {
    if let Some(window) = WINDOW.take() {
        let _: () = unsafe { msg_send![&*window, setHidden: true] };
    }
}

fn start_over() {
    if try_again(state_directory()) {
        unsafe { libc::_exit(0) };
    }

    close();
}

fn ask() {
    let Some(scene) = active_scene().filter(|_| !ASKED.get()) else {
        return;
    };

    ASKED.set(true);
    let question = question(&preferred_languages());

    let alert: Retained<AnyObject> = unsafe {
        msg_send![class!(UIAlertController), alertControllerWithTitle: &*NSString::from_str(&question.title), message: &*NSString::from_str(&question.message), preferredStyle: ALERT_STYLE]
    };

    add_action(&alert, &question.cancel, CANCEL_ACTION, close);
    add_action(&alert, &question.confirm, DEFAULT_ACTION, start_over);
    let (window, controller) = own_window(&scene);
    WINDOW.set(Some(window));
    let nothing: *const AnyObject = core::ptr::null();

    let _: () = unsafe {
        msg_send![&*controller, presentViewController: &*alert, animated: true, completion: nothing]
    };
}

pub fn offer_astral() {
    when_active(|| after(ASK_AFTER, ask));
}

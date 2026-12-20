use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};

use super::{application, class_getInstanceVariable};

const DISCORD_SCHEME: &str = "discord";
const FOREGROUND_ACTIVE: isize = 0;

pub(super) fn opened_in_app(link: &NSURL) -> bool {
    own_link(link) && (opened_by_scene(link) || opened_by_app_delegate(link))
}

fn own_link(link: &NSURL) -> bool {
    let scheme: Option<Retained<NSString>> = unsafe { msg_send![link, scheme] };

    scheme.is_some_and(|scheme| scheme.to_string().eq_ignore_ascii_case(DISCORD_SCHEME))
}

fn answers(object: &AnyObject, selector: Sel) -> bool {
    let answers: Bool = unsafe { msg_send![object, respondsToSelector: selector] };

    answers.as_bool()
}

fn opened_by_app_delegate(link: &NSURL) -> bool {
    let application = application();
    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*application, delegate] };

    let Some(delegate) =
        delegate.filter(|delegate| answers(delegate, sel!(application:openURL:options:)))
    else {
        return false;
    };

    let options = NSDictionary::<NSString, AnyObject>::new();
    let opened: Bool = unsafe {
        msg_send![&*delegate, application: &*application, openURL: link, options: &*options]
    };

    opened.as_bool()
}

fn opened_by_scene(link: &NSURL) -> bool {
    let Some(scene) = active_scene() else {
        return false;
    };

    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*scene, delegate] };

    let Some(delegate) =
        delegate.filter(|delegate| answers(delegate, sel!(scene:openURLContexts:)))
    else {
        return false;
    };

    let Some(context) = url_context(link) else {
        return false;
    };

    let contexts: Retained<AnyObject> =
        unsafe { msg_send![class!(NSSet), setWithObject: &*context] };
    let _: () = unsafe { msg_send![&*delegate, scene: &*scene, openURLContexts: &*contexts] };

    true
}

fn active_scene() -> Option<Retained<AnyObject>> {
    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application(), connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };
    let window_scene = class!(UIWindowScene);

    scenes
        .iter()
        .filter(|scene| {
            let kind: Bool = unsafe { msg_send![&**scene, isKindOfClass: window_scene] };
            kind.as_bool()
        })
        .find(|scene| {
            let state: isize = unsafe { msg_send![&**scene, activationState] };
            state == FOREGROUND_ACTIVE
        })
}

fn url_context(link: &NSURL) -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"UIOpenURLContext")?;
    let settable = !unsafe { class_getInstanceVariable(class, c"_URL".as_ptr()) }.is_null();

    if !settable {
        return None;
    }

    let context: Retained<AnyObject> = unsafe { msg_send![class, new] };
    let _: () =
        unsafe { msg_send![&*context, setValue: link, forKey: &*NSString::from_str("URL")] };

    Some(context)
}

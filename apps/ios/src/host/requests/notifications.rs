use core::ptr::NonNull;
use std::sync::atomic::Ordering;

use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSDictionary, NSString};
use serde_json::{Map, Value};

use crate::runtime::shared::Shared;

use super::main_thread::{is_main_thread, main_async};

use super::{
    ALERT_SOUND_BADGE, LINK_KEY, NOT_DETERMINED, PERMILLE, PUSH_REGISTERED, REPLY_KEY, app_link,
    application, dictionary_of, field, log_line, ns, spec_of,
};

fn notification_center() -> Retained<AnyObject> {
    unsafe { msg_send![class!(UNUserNotificationCenter), currentNotificationCenter] }
}

fn post_notification(request: &AnyObject) {
    let identifier: Retained<NSString> = unsafe { msg_send![request, identifier] };
    let identifier = identifier.to_string();
    let handler = RcBlock::new(move |error: *mut AnyObject| {
        if let Some(error) = unsafe { error.as_ref() } {
            let reason: Retained<NSString> = unsafe { msg_send![error, localizedDescription] };
            log_line(&format!(
                "Failed to post notification {identifier}: {reason}"
            ));
        }
    });

    let _: () = unsafe {
        msg_send![&*notification_center(), addNotificationRequest: request, withCompletionHandler: &*handler]
    };
}

fn post_when_authorized(request: Retained<AnyObject>) {
    let request = Shared(request);
    let handler = RcBlock::new(move |settings: NonNull<AnyObject>| {
        let status: isize = unsafe { msg_send![settings.as_ref(), authorizationStatus] };

        if status != NOT_DETERMINED {
            post_notification(request.get());
            return;
        }

        let pending = request.0.clone();
        let authorized = RcBlock::new(move |granted: Bool, error: *mut AnyObject| {
            if granted.as_bool() {
                post_notification(&pending);
                return;
            }

            let identifier: Retained<NSString> = unsafe { msg_send![&*pending, identifier] };
            let reason = unsafe { error.as_ref() }
                .map(|error| {
                    let reason: Retained<NSString> =
                        unsafe { msg_send![error, localizedDescription] };

                    reason.to_string()
                })
                .unwrap_or_else(|| "denied".into());
            log_line(&format!(
                "Failed to get notification permission for {identifier}: {reason}"
            ));
        });

        let _: () = unsafe {
            msg_send![&*notification_center(), requestAuthorizationWithOptions: ALERT_SOUND_BADGE, completionHandler: &*authorized]
        };
    });

    let _: () = unsafe {
        msg_send![&*notification_center(), getNotificationSettingsWithCompletionHandler: &*handler]
    };
}

fn notification_request(content: &AnyObject, trigger: Option<&AnyObject>) -> Retained<AnyObject> {
    let uuid: Retained<AnyObject> = unsafe { msg_send![class!(NSUUID), UUID] };
    let identifier: Retained<NSString> = unsafe { msg_send![&*uuid, UUIDString] };

    unsafe {
        msg_send![class!(UNNotificationRequest), requestWithIdentifier: &*identifier, content: content, trigger: trigger]
    }
}

pub(super) fn notify(delay_ms: i64, title: &str, payload: &str) -> Reply {
    let payload = spec_of(payload);

    let content: Retained<AnyObject> =
        unsafe { msg_send![class!(UNMutableNotificationContent), new] };

    let sound: Retained<AnyObject> =
        unsafe { msg_send![class!(UNNotificationSound), defaultSound] };

    let _: () = unsafe { msg_send![&*content, setTitle: &*ns(title)] };
    let _: () = unsafe { msg_send![&*content, setBody: &*ns(field(&payload, "body", ""))] };
    let _: () = unsafe { msg_send![&*content, setSound: &*sound] };
    let link = field(&payload, "link", "");
    let reply = payload
        .get("reply")
        .filter(|reply| reply.is_object())
        .cloned();
    let mut info = Map::new();

    if !link.is_empty() {
        info.insert(LINK_KEY.into(), Value::String(app_link(link)));
    }

    if let Some(reply) = &reply {
        info.insert(REPLY_KEY.into(), reply.clone());
    }

    if !info.is_empty() {
        if let Some(info) = dictionary_of(&Value::Object(info)) {
            let _: () = unsafe { msg_send![&*content, setUserInfo: &*info] };
        }

        crate::host::notification_taps::astral_route_notification_taps();
    }

    let delay = delay_ms as f64 / PERMILLE;
    let trigger: Option<Retained<AnyObject>> = (delay >= 1.0).then(|| unsafe {
        msg_send![class!(UNTimeIntervalNotificationTrigger), triggerWithTimeInterval: delay, repeats: false]
    });

    let Some(reply) = reply.as_ref().and_then(dictionary_of) else {
        post_when_authorized(notification_request(&content, trigger.as_deref()));
        return Reply::Flag(true);
    };

    let reply: Retained<NSDictionary<NSString, AnyObject>> =
        unsafe { Retained::cast_unchecked(reply) };

    let ready = RcBlock::new(move |category: NonNull<NSString>| {
        let _: () = unsafe { msg_send![&*content, setCategoryIdentifier: category.as_ref()] };
        post_when_authorized(notification_request(&content, trigger.as_deref()));
    });
    crate::host::notification_taps::astral_with_reply_category(&reply, &ready);

    Reply::Flag(true)
}

pub(super) fn read_push_registered() -> bool {
    let registered: bool =
        unsafe { msg_send![&*application(), isRegisteredForRemoteNotifications] };

    PUSH_REGISTERED.store(registered, Ordering::Relaxed);

    registered
}

pub(super) fn push_registered() -> bool {
    if is_main_thread() {
        return read_push_registered();
    }

    main_async(|| {
        read_push_registered();
    });

    PUSH_REGISTERED.load(Ordering::Relaxed)
}

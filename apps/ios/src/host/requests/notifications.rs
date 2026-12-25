use core::ptr::NonNull;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use astral_core::app::host::Reply;
use astral_core::app::notices::{Dismissal, REPEATED, Shown};
use astral_core::app::scheduled_notifications::{Schedule, Scheduled, named_id};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use serde_json::{Map, Value};

use crate::host::notification_center::notification_center;
use crate::runtime::shared::Shared;

use super::main_thread::{is_main_thread, main_async};

use super::{
    ALERT_SOUND_BADGE, LINK_KEY, NOT_DETERMINED, PERMILLE, PUSH_REGISTERED, REPLY_KEY, app_link,
    application, dictionary_of, field, log_line, ns, spec_of,
};

const PASSIVE: usize = 0;

/// iOS holds 64 waiting notifications for an app, Discord's own among them.
const HELD_BY_SYSTEM: usize = 56;
const MILLISECONDS: f64 = 1000.0;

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

fn unique_name() -> Retained<NSString> {
    let uuid: Retained<AnyObject> = unsafe { msg_send![class!(NSUUID), UUID] };

    unsafe { msg_send![&*uuid, UUIDString] }
}

fn notification_request(
    identifier: &NSString,
    content: &AnyObject,
    trigger: Option<&AnyObject>,
) -> Retained<AnyObject> {
    unsafe {
        msg_send![class!(UNNotificationRequest), requestWithIdentifier: identifier, content: content, trigger: trigger]
    }
}

fn picture_copy(payload: &Map<String, Value>) -> Option<PathBuf> {
    let path = field(payload, "image_path", "");
    let kind = field(payload, "image_type", "");

    if path.is_empty() || kind.is_empty() {
        return None;
    }

    let copy = std::env::temp_dir().join(format!("astral-{}.{kind}", unique_name()));

    match std::fs::copy(path, &copy) {
        Ok(_) => Some(copy),
        Err(error) => {
            log_line(&format!(
                "Failed to copy notification picture {path}: {error}"
            ));
            None
        }
    }
}

fn attach_picture(content: &AnyObject, payload: &Map<String, Value>) {
    let Some(copy) = picture_copy(payload) else {
        return;
    };

    let url = NSURL::fileURLWithPath(&ns(&copy.to_string_lossy()));
    let nothing: *const AnyObject = core::ptr::null();
    let error: *mut *mut AnyObject = core::ptr::null_mut();

    let attachment: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(UNNotificationAttachment), attachmentWithIdentifier: &*ns("picture"), URL: &*url, options: nothing, error: error]
    };

    let Some(attachment) = attachment else {
        log_line(&format!("Failed to attach picture {}", copy.display()));
        let _ = std::fs::remove_file(&copy);
        return;
    };

    let attachments = NSArray::from_retained_slice(&[attachment]);
    let _: () = unsafe { msg_send![content, setAttachments: &*attachments] };
}

fn alert(content: &AnyObject) {
    let sound: Retained<AnyObject> =
        unsafe { msg_send![class!(UNNotificationSound), defaultSound] };

    let _: () = unsafe { msg_send![content, setSound: &*sound] };
}

fn notification_content(title: &str, payload: &Map<String, Value>) -> Retained<AnyObject> {
    let content: Retained<AnyObject> =
        unsafe { msg_send![class!(UNMutableNotificationContent), new] };

    let _: () = unsafe { msg_send![&*content, setTitle: &*ns(title)] };
    let _: () = unsafe { msg_send![&*content, setBody: &*ns(field(payload, "body", ""))] };

    let _: () =
        unsafe { msg_send![&*content, setThreadIdentifier: &*ns(field(payload, "group", ""))] };

    attach_picture(&content, payload);

    content
}

fn user_info(payload: &Map<String, Value>) -> Map<String, Value> {
    let link = field(payload, "link", "");
    let mut info = Map::new();

    if !link.is_empty() {
        info.insert(LINK_KEY.into(), Value::String(app_link(link)));
    }

    if let Some(reply) = payload.get("reply").filter(|reply| reply.is_object()) {
        info.insert(REPLY_KEY.into(), reply.clone());
    }

    info
}

fn identifiers_of(requests: &NSArray<AnyObject>) -> Vec<Shown> {
    requests.iter().map(|request| shown(&request)).collect()
}

fn shown(request: &AnyObject) -> Shown {
    let identifier: Retained<NSString> = unsafe { msg_send![request, identifier] };
    let content: Retained<AnyObject> = unsafe { msg_send![request, content] };
    let thread: Retained<NSString> = unsafe { msg_send![&*content, threadIdentifier] };

    Shown {
        id: identifier.to_string(),
        group: thread.to_string(),
        summary: false,
    }
}

fn with_delivered(work: impl Fn(Vec<Shown>) + 'static) {
    let handler = RcBlock::new(move |notifications: NonNull<NSArray<AnyObject>>| {
        let delivered = unsafe { notifications.as_ref() }
            .iter()
            .map(|notification| {
                let request: Retained<AnyObject> = unsafe { msg_send![&*notification, request] };
                shown(&request)
            })
            .collect();
        work(delivered);
    });

    let _: () = unsafe {
        msg_send![&*notification_center(), getDeliveredNotificationsWithCompletionHandler: &*handler]
    };
}

fn with_pending(work: impl Fn(Vec<Shown>) + 'static) {
    let handler = RcBlock::new(move |requests: NonNull<NSArray<AnyObject>>| {
        work(identifiers_of(unsafe { requests.as_ref() }));
    });

    let _: () = unsafe {
        msg_send![&*notification_center(), getPendingNotificationRequestsWithCompletionHandler: &*handler]
    };
}

fn withdrawn(dismissal: &Dismissal, shown: &[Shown]) -> Retained<NSArray<NSString>> {
    let identifiers: Vec<Retained<NSString>> = dismissal
        .withdrawn(shown)
        .into_iter()
        .map(|index| ns(&shown[index].id))
        .collect();

    NSArray::from_retained_slice(&identifiers)
}

fn schedule() -> Option<Schedule> {
    astral_core::app::state::app()
        .map(|current| Schedule::in_directory(std::path::Path::new(&current.state)))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

fn forget_scheduled(dismissal: &Dismissal) {
    let Some(schedule) = schedule() else {
        return;
    };

    for notification in schedule.all() {
        if notification.taken_by(dismissal) {
            schedule.take(notification.id);
        }
    }
}

/// Gives iOS the next notifications that wait, as many as it holds, and takes back those further away.
pub(crate) fn hold_next() {
    let Some(schedule) = schedule().filter(|schedule| !schedule.all().is_empty()) else {
        return;
    };

    with_pending(move |pending| {
        let now = now_ms();
        let turn = schedule.turn(now, HELD_BY_SYSTEM);
        let is_pending =
            |notification: &Scheduled| pending.iter().any(|one| one.id == notification.name());

        let early: Vec<Retained<NSString>> = turn
            .later
            .iter()
            .filter(|notification| is_pending(notification))
            .map(|notification| ns(&notification.name()))
            .collect();
        let early = NSArray::from_retained_slice(&early);

        let _: () = unsafe {
            msg_send![&*notification_center(), removePendingNotificationRequestsWithIdentifiers: &*early]
        };

        for notification in &turn.overdue {
            post(0, &notification.title, &notification.payload);
        }

        for notification in turn.next.iter().filter(|one| !is_pending(one)) {
            post(
                notification.delay_ms(now),
                &notification.title,
                &notification.payload,
            );
        }
    });
}

/// Keeps a notification for later, or says that it could not be kept.
fn wait(delay_ms: i64, title: &str, payload: &str) -> bool {
    let mut payload = spec_of(payload);

    if field(&payload, "id", "").is_empty() {
        payload.insert("id".into(), Value::String(unique_name().to_string()));
    }

    let name = field(&payload, "id", "").to_owned();

    let kept = schedule().is_some_and(|schedule| {
        schedule.add(Scheduled {
            id: named_id(&name),
            at_ms: now_ms() + delay_ms,
            title: title.to_owned(),
            payload: Value::Object(payload).to_string(),
            armed: false,
        })
    });

    if kept {
        let name = ns(&name);
        let replaced = NSArray::from_retained_slice(&[name]);
        let _: () = unsafe {
            msg_send![&*notification_center(), removePendingNotificationRequestsWithIdentifiers: &*replaced]
        };
        hold_next();
    }

    kept
}

pub(super) fn dismiss_notifications(spec: &str) -> Reply {
    forget_scheduled(&Dismissal::parse(spec));
    let delivered = Dismissal::parse(spec);
    let pending = Dismissal::parse(spec);

    with_delivered(move |shown| {
        let identifiers = withdrawn(&delivered, &shown);

        let _: () = unsafe {
            msg_send![&*notification_center(), removeDeliveredNotificationsWithIdentifiers: &*identifiers]
        };
    });
    with_pending(move |shown| {
        let identifiers = withdrawn(&pending, &shown);

        let _: () = unsafe {
            msg_send![&*notification_center(), removePendingNotificationRequestsWithIdentifiers: &*identifiers]
        };
    });

    Reply::Flag(true)
}

fn post_quietly(request: Retained<AnyObject>) {
    let request = Shared(request);
    let identifier: Retained<NSString> = unsafe { msg_send![request.get(), identifier] };
    let identifier = identifier.to_string();

    with_delivered(move |delivered| {
        if delivered.iter().any(|shown| shown.id == identifier) {
            post_notification(request.get());
        }
    });
}

pub(super) fn notify(delay_ms: i64, title: &str, payload: &str) -> Reply {
    if delay_ms as f64 >= MILLISECONDS && wait(delay_ms, title, payload) {
        return Reply::Flag(true);
    }

    post(delay_ms, title, payload)
}

fn post(delay_ms: i64, title: &str, payload: &str) -> Reply {
    let payload = spec_of(payload);
    let delay = delay_ms as f64 / PERMILLE;
    let quiet = delay < 1.0 && payload.get(REPEATED) == Some(&Value::Bool(true));
    let content = notification_content(title, &payload);

    if quiet {
        let _: () = unsafe { msg_send![&*content, setInterruptionLevel: PASSIVE] };
    } else {
        alert(&content);
    }

    let info = user_info(&payload);

    if !info.is_empty()
        && let Some(info) = dictionary_of(&Value::Object(info))
    {
        let _: () = unsafe { msg_send![&*content, setUserInfo: &*info] };
    }

    let trigger: Option<Retained<AnyObject>> = (delay >= 1.0).then(|| unsafe {
        msg_send![class!(UNTimeIntervalNotificationTrigger), triggerWithTimeInterval: delay, repeats: false]
    });

    let identifier = match field(&payload, "id", "") {
        "" => unique_name(),
        identifier => ns(identifier),
    };

    let send = move |content: &AnyObject| {
        let request = notification_request(&identifier, content, trigger.as_deref());

        if quiet {
            post_quietly(request);
        } else {
            post_when_authorized(request);
        }
    };

    let Some(reply) = payload
        .get("reply")
        .filter(|reply| reply.is_object())
        .and_then(dictionary_of)
    else {
        send(&content);
        return Reply::Flag(true);
    };

    let reply: Retained<NSDictionary<NSString, AnyObject>> =
        unsafe { Retained::cast_unchecked(reply) };

    let ready = RcBlock::new(move |category: NonNull<NSString>| {
        let _: () = unsafe { msg_send![&*content, setCategoryIdentifier: category.as_ref()] };
        send(&content);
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

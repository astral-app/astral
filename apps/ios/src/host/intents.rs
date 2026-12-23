use std::sync::Mutex;

use astral_core::app::host::Reply;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSDictionary, NSString};
use serde_json::Value;

use crate::runtime::shared::Sendable;

pub const SHORTCUT_TYPE: &str = "app.astral.intent";
pub const ACTIVITY_TYPE: &str = "com.discord.view-channel";
pub const URL_KEY: &str = "astral_intent_url";

struct Intent {
    key: String,
    title: String,
    subtitle: String,
    icon: String,
    url: String,
    suggested: bool,
}

static DONATED: Mutex<Vec<(String, Sendable<Retained<AnyObject>>)>> = Mutex::new(Vec::new());

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

fn user_info(url: &str) -> Retained<NSDictionary<NSString, AnyObject>> {
    let value: Retained<AnyObject> = ns(url).into_super().into_super();
    NSDictionary::from_retained_objects(&[&*ns(URL_KEY)], &[value])
}

fn shortcut_item(intent: &Intent) -> Retained<AnyObject> {
    let nothing: *mut AnyObject = core::ptr::null_mut();
    let icon: Option<Retained<AnyObject>> = (!intent.icon.is_empty()).then(|| unsafe {
        msg_send![class!(UIApplicationShortcutIcon), iconWithSystemImageName: &*ns(&intent.icon)]
    });
    let subtitle = (!intent.subtitle.is_empty()).then(|| ns(&intent.subtitle));
    let info = user_info(&intent.url);

    unsafe {
        msg_send![
            msg_send![class!(UIApplicationShortcutItem), alloc],
            initWithType: &*ns(SHORTCUT_TYPE),
            localizedTitle: &*ns(&intent.title),
            localizedSubtitle: subtitle.as_deref().map_or(nothing, |text| core::ptr::from_ref(text).cast::<AnyObject>().cast_mut()),
            icon: icon.as_deref().map_or(nothing, |icon| core::ptr::from_ref(icon).cast_mut()),
            userInfo: &*info
        ]
    }
}

fn is_ours(item: &AnyObject) -> bool {
    let kind: Retained<NSString> = unsafe { msg_send![item, type] };

    kind.to_string() == SHORTCUT_TYPE
}

fn set_shortcut_items(intents: &[Intent]) {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let existing: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![&application, shortcutItems] };

    let mut items: Vec<Retained<AnyObject>> = existing
        .map(|items| items.iter().filter(|item| !is_ours(item)).collect())
        .unwrap_or_default();
    items.extend(intents.iter().map(shortcut_item));
    let items = NSArray::from_retained_slice(&items);
    let _: () = unsafe { msg_send![&application, setShortcutItems: &*items] };
}

fn donation(intent: &Intent) -> Retained<AnyObject> {
    let activity: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(NSUserActivity), alloc], initWithActivityType: &*ns(ACTIVITY_TYPE)]
    };

    let info = user_info(&intent.url);

    unsafe {
        let _: () = msg_send![&activity, setTitle: &*ns(&intent.title)];
        let _: () = msg_send![&activity, setUserInfo: &*info];
        let _: () = msg_send![&activity, setEligibleForSearch: Bool::YES];
        let _: () = msg_send![&activity, setEligibleForPrediction: Bool::YES];
        let _: () = msg_send![&activity, setPersistentIdentifier: &*ns(&intent.key)];
        let _: () = msg_send![&activity, becomeCurrent];
    }

    activity
}

fn suggested(intents: &[Intent]) -> impl Iterator<Item = &Intent> {
    intents.iter().filter(|intent| intent.suggested)
}

fn donate(intents: &[Intent]) {
    let Ok(mut donated) = DONATED.lock() else {
        return;
    };

    let removed: Vec<Retained<NSString>> = donated
        .iter()
        .filter(|(key, _)| !suggested(intents).any(|intent| &intent.key == key))
        .map(|(key, _)| ns(key))
        .collect();

    for (_, activity) in donated.drain(..) {
        let _: () = unsafe { msg_send![&*activity.0, invalidate] };
    }

    if !removed.is_empty() {
        let removed = NSArray::from_retained_slice(&removed);
        let done = block2::RcBlock::new(|| {});

        let _: () = unsafe {
            msg_send![class!(NSUserActivity), deleteSavedUserActivitiesWithPersistentIdentifiers: &*removed, completionHandler: &*done]
        };
    }

    donated
        .extend(suggested(intents).map(|intent| (intent.key.clone(), Sendable(donation(intent)))));
}

fn intent_of(value: &Value) -> Intent {
    let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();

    Intent {
        key: text("key"),
        title: text("title"),
        subtitle: text("subtitle"),
        icon: text("icon"),
        url: text("url"),
        suggested: value["suggested"].as_bool().unwrap_or(false),
    }
}

pub fn publish(intents: &str) -> Reply {
    let Ok(Value::Array(listed)) = serde_json::from_str::<Value>(intents) else {
        return Reply::Flag(false);
    };

    let intents: Vec<Intent> = listed.iter().map(intent_of).collect();
    let work = Sendable(move || {
        set_shortcut_items(&intents);
        donate(&intents);
    });
    dispatch2::DispatchQueue::main().exec_async(move || (work.into_inner())());

    Reply::Flag(true)
}

pub fn shortcut_url(item: &AnyObject) -> Option<String> {
    if !is_ours(item) {
        return None;
    }

    let info: Option<Retained<NSDictionary<NSString, AnyObject>>> =
        unsafe { msg_send![item, userInfo] };

    info_url(info.as_deref())
}

pub fn activity_url(activity: &AnyObject) -> Option<String> {
    let info: Option<Retained<NSDictionary<NSString, AnyObject>>> =
        unsafe { msg_send![activity, userInfo] };

    info_url(info.as_deref())
}

fn info_url(info: Option<&NSDictionary<NSString, AnyObject>>) -> Option<String> {
    let value = info?.objectForKey(&ns(URL_KEY))?;
    let text = value.downcast_ref::<NSString>()?;

    Some(text.to_string())
}

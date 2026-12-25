use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use block2::{DynBlock, RcBlock};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};

use astral_core::app::held_replies;

use super::notification_center::notification_center;
use crate::runtime::shared::{Sendable, Shared};
use crate::runtime::swizzle;

const LINK_KEY: &str = "astral_link";
const REPLY_KEY: &str = "astral_reply";
const REPLY_ACTION: &str = "astral.reply";
const NO_OPTIONS: usize = 0;
const BACKGROUND_STATE: isize = 2;
const LINK_RETRY: Duration = Duration::from_millis(200);
const LONGEST_LINK_WAIT: Duration = Duration::from_secs(10);

type ResponseHandler = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut DynBlock<dyn Fn()>,
);

type DelegateSetter = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

type Completion = Sendable<RcBlock<dyn Fn()>>;

static ORIGINALS: Mutex<Option<HashMap<usize, Option<ResponseHandler>>>> = Mutex::new(None);
static SET_DELEGATE: OnceLock<DelegateSetter> = OnceLock::new();

unsafe extern "C" {
    static UIApplicationDidFinishLaunchingNotification: &'static NSString;
}

fn originals() -> MutexGuard<'static, Option<HashMap<usize, Option<ResponseHandler>>>> {
    ORIGINALS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn identity(class: &AnyClass) -> usize {
    core::ptr::from_ref(class) as usize
}

fn original_for(object: &AnyObject) -> Option<ResponseHandler> {
    let originals = originals();
    let originals = originals.as_ref()?;
    let mut class = Some(object.class());

    while let Some(current) = class {
        if let Some(original) = originals.get(&identity(current)) {
            return *original;
        }

        class = current.superclass();
    }

    None
}

fn user_info(response: &AnyObject) -> Option<Retained<NSDictionary<NSString, AnyObject>>> {
    let notification: Retained<AnyObject> = unsafe { msg_send![response, notification] };
    let request: Retained<AnyObject> = unsafe { msg_send![&*notification, request] };
    let content: Retained<AnyObject> = unsafe { msg_send![&*request, content] };

    unsafe { msg_send![&*content, userInfo] }
}

fn string_of(value: &AnyObject) -> Option<String> {
    value.downcast_ref::<NSString>().map(ToString::to_string)
}

fn field(reply: &NSDictionary<NSString, AnyObject>, key: &str) -> String {
    reply
        .objectForKey(&NSString::from_str(key))
        .and_then(|value| string_of(&value))
        .unwrap_or_default()
}

fn open_astral_link(response: &AnyObject) -> bool {
    let Some(link) = user_info(response)
        .and_then(|info| info.objectForKey(&NSString::from_str(LINK_KEY)))
        .and_then(|value| string_of(&value))
    else {
        return false;
    };

    let Some(url) = NSURL::URLWithString(&NSString::from_str(&link)) else {
        return false;
    };

    if astral_core::app::links::open(
        &url.absoluteString()
            .map(|text| text.to_string())
            .unwrap_or(link),
    ) {
        return true;
    }

    open_when_shown(Shared(url), Instant::now() + LONGEST_LINK_WAIT);

    true
}

fn application() -> Retained<AnyObject> {
    unsafe { msg_send![class!(UIApplication), sharedApplication] }
}

fn shows_discord() -> bool {
    let state: isize = unsafe { msg_send![&*application(), applicationState] };

    state != BACKGROUND_STATE && astral_core::app::signed_in()
}

fn open_now(url: &NSURL) {
    let options = NSDictionary::<NSString, AnyObject>::new();
    let nothing: *mut AnyObject = core::ptr::null_mut();

    let _: () = unsafe {
        msg_send![&*application(), openURL: url, options: &*options, completionHandler: nothing]
    };
}

fn open_when_shown(url: Shared<NSURL>, deadline: Instant) {
    let work = move || {
        if shows_discord() || Instant::now() >= deadline {
            open_now(url.get());
            return;
        }

        let later = DispatchTime::try_from(LINK_RETRY).unwrap_or(DispatchTime::NOW);
        let _ = DispatchQueue::main().after(later, move || open_when_shown(url, deadline));
    };

    DispatchQueue::main().exec_async(work);
}

fn is_reply(response: &AnyObject) -> bool {
    let action: Retained<NSString> = unsafe { msg_send![response, actionIdentifier] };

    action.to_string() == REPLY_ACTION
        && AnyClass::get(c"UNTextInputNotificationResponse").is_some_and(|text_input| {
            let matches: bool = unsafe { msg_send![response, isKindOfClass: text_input] };
            matches
        })
}

fn finish(completion: Option<Completion>) {
    DispatchQueue::main().exec_async(move || {
        if let Some(completion) = completion {
            completion.into_inner().call(());
        }
    });
}

fn send_reply(response: &AnyObject, completion: Option<&DynBlock<dyn Fn()>>) -> bool {
    if !is_reply(response) {
        return false;
    }

    let Some(reply) = user_info(response)
        .and_then(|info| info.objectForKey(&NSString::from_str(REPLY_KEY)))
        .and_then(|value| value.downcast::<NSDictionary>().ok())
    else {
        return false;
    };

    let reply: Retained<NSDictionary<NSString, AnyObject>> =
        unsafe { Retained::cast_unchecked(reply) };

    let text: Option<Retained<NSString>> = unsafe { msg_send![response, userText] };
    let completion = completion.map(|completion| Sendable(completion.copy()));
    held_replies::receive(
        field(&reply, "plugin"),
        field(&reply, "channel_id"),
        field(&reply, "message_id"),
        text.map(|text| text.to_string()).unwrap_or_default(),
        held_replies::LONGEST_WAIT,
        move || finish(completion),
    );

    true
}

unsafe extern "C-unwind" fn did_receive_response(
    this: *mut AnyObject,
    selector: Sel,
    center: *mut AnyObject,
    response: *mut AnyObject,
    completion: *mut DynBlock<dyn Fn()>,
) {
    let answered = unsafe { completion.as_ref() };

    if let Some(response) = unsafe { response.as_ref() } {
        if send_reply(response, answered) {
            return;
        }

        if open_astral_link(response) {
            finish(answered.map(|completion| Sendable(completion.copy())));
            return;
        }
    }

    if let Some(original) = unsafe { this.as_ref() }.and_then(original_for) {
        unsafe { original(this, selector, center, response, completion) };
        return;
    }

    if let Some(completion) = answered {
        completion.call(());
    }
}

fn route(delegate: &AnyObject) {
    let class = delegate.class();
    let mut originals = originals();
    let originals = originals.get_or_insert_default();

    if originals.contains_key(&identity(class)) {
        return;
    }

    let selector =
        sel!(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:);
    let replacement: ResponseHandler = did_receive_response;
    let replacement: Imp = unsafe { core::mem::transmute::<ResponseHandler, Imp>(replacement) };
    let original = unsafe { swizzle::install(class, selector, replacement) };

    if original.is_none() {
        unsafe {
            class_addMethod(
                core::ptr::from_ref(class).cast_mut(),
                selector,
                replacement,
                c"v@:@@@?".as_ptr(),
            )
        };
    }

    let inherited = original.filter(|original| *original as usize != replacement as usize);

    let original = match inherited {
        Some(original) => Some(unsafe { core::mem::transmute::<Imp, ResponseHandler>(original) }),
        None => superclass_original(originals, class),
    };

    originals.insert(identity(class), original);
}

fn superclass_original(
    originals: &HashMap<usize, Option<ResponseHandler>>,
    class: &AnyClass,
) -> Option<ResponseHandler> {
    let mut class = class.superclass();

    while let Some(current) = class {
        if let Some(original) = originals.get(&identity(current)) {
            return *original;
        }

        class = current.superclass();
    }

    None
}

fn route_current_delegate() {
    let delegate: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*notification_center(), delegate] };

    if let Some(delegate) = delegate {
        route(&delegate);
    }
}

unsafe extern "C-unwind" fn set_delegate(
    this: *mut AnyObject,
    selector: Sel,
    delegate: *mut AnyObject,
) {
    if let Some(delegate) = unsafe { delegate.as_ref() } {
        route(delegate);
    }

    if let Some(original) = SET_DELEGATE.get() {
        unsafe { original(this, selector, delegate) };
    }
}

fn follow_delegate() {
    let Some(class) = AnyClass::get(c"UNUserNotificationCenter") else {
        return;
    };

    let setter: DelegateSetter = set_delegate;
    let replacement = unsafe { core::mem::transmute::<DelegateSetter, Imp>(setter) };

    if let Some(original) = unsafe { swizzle::install(class, sel!(setDelegate:), replacement) } {
        let _ = SET_DELEGATE.set(unsafe { core::mem::transmute::<Imp, DelegateSetter>(original) });
    }
}

pub fn install() {
    follow_delegate();

    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let nothing: *mut AnyObject = core::ptr::null_mut();
    let handler = RcBlock::new(|_: NonNull<AnyObject>| route_current_delegate());

    let _: Option<Retained<AnyObject>> = unsafe {
        msg_send![&*center, addObserverForName: UIApplicationDidFinishLaunchingNotification, object: nothing, queue: nothing, usingBlock: &*handler]
    };
}

fn category_name(title: &str, send: &str, placeholder: &str) -> String {
    let mut hasher = DefaultHasher::new();
    (title, send, placeholder).hash(&mut hasher);

    format!("astral.reply.{}", hasher.finish())
}

fn reply_category(
    category: &NSString,
    title: &str,
    send: &str,
    placeholder: &str,
) -> Retained<AnyObject> {
    let button = if send.is_empty() { title } else { send };

    let action: Retained<AnyObject> = unsafe {
        msg_send![class!(UNTextInputNotificationAction),
            actionWithIdentifier: &*NSString::from_str(REPLY_ACTION),
            title: &*NSString::from_str(title),
            options: NO_OPTIONS,
            textInputButtonTitle: &*NSString::from_str(button),
            textInputPlaceholder: &*NSString::from_str(placeholder)]
    };

    let actions = NSArray::from_retained_slice(&[action]);
    let intents = NSArray::<NSString>::new();

    unsafe {
        msg_send![class!(UNNotificationCategory),
            categoryWithIdentifier: category,
            actions: &*actions,
            intentIdentifiers: &*intents,
            options: NO_OPTIONS]
    }
}

fn knows(existing: &AnyObject, category: &NSString) -> bool {
    let known: Retained<NSArray<AnyObject>> = unsafe { msg_send![existing, allObjects] };

    known.iter().any(|entry| {
        let identifier: Retained<NSString> = unsafe { msg_send![&*entry, identifier] };
        identifier.isEqualToString(category)
    })
}

pub fn astral_with_reply_category(
    reply: &NSDictionary<NSString, AnyObject>,
    ready: &DynBlock<dyn Fn(NonNull<NSString>)>,
) {
    let title = field(reply, "title");
    let send = field(reply, "send");
    let placeholder = field(reply, "placeholder");
    let category = NSString::from_str(&category_name(&title, &send, &placeholder));
    let ready = ready.copy();
    let center = notification_center();
    let registrar = center.clone();
    let handler = RcBlock::new(move |existing: NonNull<AnyObject>| {
        let existing = unsafe { existing.as_ref() };

        if !knows(existing, &category) {
            let added = reply_category(&category, &title, &send, &placeholder);

            let categories: Retained<AnyObject> =
                unsafe { msg_send![existing, setByAddingObject: &*added] };

            let _: () = unsafe { msg_send![&*registrar, setNotificationCategories: &*categories] };
        }

        ready.call((NonNull::from(&*category),));
    });

    let _: () =
        unsafe { msg_send![&*center, getNotificationCategoriesWithCompletionHandler: &*handler] };
}

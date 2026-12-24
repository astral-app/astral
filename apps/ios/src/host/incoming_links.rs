use std::collections::HashMap;
use std::ffi::CStr;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};

use block2::RcBlock;
use objc2::ffi::{class_addMethod, class_getInstanceMethod, method_setImplementation};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSString, NSURL};

type OpenUrlHandler = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut NSURL,
    *mut AnyObject,
) -> Bool;

type OpenContextsHandler =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject);

type ContextsGetter = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject;

type ShortcutHandler = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
);

type ConnectHandler = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
);

unsafe extern "C" {
    static UISceneWillConnectNotification: &'static NSString;
    static UIApplicationDidFinishLaunchingNotification: &'static NSString;
}

static ORIGINALS: OnceLock<Mutex<HashMap<String, Option<Imp>>>> = OnceLock::new();
static OPENED_AT_LAUNCH: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn originals() -> &'static Mutex<HashMap<String, Option<Imp>>> {
    ORIGINALS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(class: &AnyClass, selector: Sel) -> String {
    format!(
        "{} {}",
        class.name().to_string_lossy(),
        selector.name().to_string_lossy()
    )
}

fn opened_by_astral(url: Option<&NSURL>) -> bool {
    if url.is_some_and(shared_file) {
        return true;
    }

    url.and_then(NSURL::absoluteString)
        .is_some_and(|link| astral_core::app::links::open(&link.to_string()))
}

fn mime_type(extension: &str) -> String {
    let kind: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(UTType), typeWithFilenameExtension: &*NSString::from_str(extension)]
    };

    let mime: Option<Retained<NSString>> =
        kind.and_then(|kind| unsafe { msg_send![&*kind, preferredMIMEType] });

    mime.map_or_else(
        || "application/octet-stream".to_owned(),
        |mime| mime.to_string(),
    )
}

fn shared_file(url: &NSURL) -> bool {
    if !url.isFileURL() {
        return false;
    }

    let Some(path) = url
        .path()
        .map(|path| std::path::PathBuf::from(path.to_string()))
    else {
        return false;
    };

    let scoped: Bool = unsafe { msg_send![url, startAccessingSecurityScopedResource] };
    let size = std::fs::metadata(&path).map_or(0, |metadata| metadata.len());
    let bytes = (size <= astral_core::app::shares::MAX_FILE_BYTES as u64)
        .then(|| std::fs::read(&path).ok())
        .flatten();

    if scoped.as_bool() {
        let _: () = unsafe { msg_send![url, stopAccessingSecurityScopedResource] };
    }

    let name = path.file_name().map_or_else(
        || "file".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default();

    let share = astral_core::app::shares::Share {
        text: None,
        subject: None,
        files: vec![astral_core::app::shares::SharedFile {
            name,
            kind: mime_type(&extension),
            bytes,
            size,
        }],
    };

    astral_core::app::shares::receive_or_hold(share)
}

fn original_for(object: &AnyObject, selector: Sel) -> Option<Imp> {
    let originals = originals().lock().ok()?;
    let mut class = Some(object.class());

    while let Some(current) = class {
        if let Some(original) = originals.get(&key(current, selector)) {
            return *original;
        }

        class = current.superclass();
    }

    None
}

unsafe extern "C-unwind" fn open_url(
    this: *mut AnyObject,
    selector: Sel,
    application: *mut AnyObject,
    url: *mut NSURL,
    options: *mut AnyObject,
) -> Bool {
    if opened_by_astral(unsafe { url.as_ref() }) {
        return Bool::YES;
    }

    let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    else {
        return Bool::NO;
    };

    let original: OpenUrlHandler = unsafe { core::mem::transmute(original) };

    unsafe { original(this, selector, application, url, options) }
}

fn context_url(context: &AnyObject) -> Option<Retained<NSURL>> {
    unsafe { msg_send![context, URL] }
}

fn contexts_where(
    contexts: &AnyObject,
    wanted: impl Fn(Option<&NSURL>) -> bool,
) -> Vec<Retained<AnyObject>> {
    let all: Retained<NSArray<AnyObject>> = unsafe { msg_send![contexts, allObjects] };

    all.iter()
        .filter(|context| wanted(context_url(context).as_deref()))
        .collect()
}

fn set_of(contexts: &[Retained<AnyObject>]) -> Retained<AnyObject> {
    let list = NSArray::from_retained_slice(contexts);

    unsafe { msg_send![class!(NSSet), setWithArray: &*list] }
}

unsafe extern "C-unwind" fn open_contexts(
    this: *mut AnyObject,
    selector: Sel,
    scene: *mut AnyObject,
    contexts: *mut AnyObject,
) {
    let Some(contexts) = (unsafe { contexts.as_ref() }) else {
        return;
    };

    let remaining = contexts_where(contexts, |url| !opened_by_astral(url));

    let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    else {
        return;
    };

    if remaining.is_empty() {
        return;
    }

    let set = set_of(&remaining);
    let original: OpenContextsHandler = unsafe { core::mem::transmute(original) };
    unsafe { original(this, selector, scene, Retained::as_ptr(&set).cast_mut()) };
}

fn opened_intent(url: Option<String>) -> bool {
    url.is_some_and(|url| astral_core::app::links::open(&url))
}

unsafe extern "C-unwind" fn perform_shortcut(
    this: *mut AnyObject,
    selector: Sel,
    scene: *mut AnyObject,
    item: *mut AnyObject,
    completion: *mut AnyObject,
) {
    let url = unsafe { item.as_ref() }.and_then(crate::host::intents::shortcut_url);

    if opened_intent(url) {
        if let Some(completion) =
            unsafe { completion.cast::<block2::Block<dyn Fn(Bool)>>().as_ref() }
        {
            completion.call((Bool::YES,));
        }

        return;
    }

    let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    else {
        return;
    };

    let original: ShortcutHandler = unsafe { core::mem::transmute(original) };
    unsafe { original(this, selector, scene, item, completion) };
}

unsafe extern "C-unwind" fn continue_activity(
    this: *mut AnyObject,
    selector: Sel,
    scene: *mut AnyObject,
    activity: *mut AnyObject,
) {
    let url = unsafe { activity.as_ref() }.and_then(crate::host::intents::activity_url);

    if opened_intent(url) {
        return;
    }

    let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    else {
        return;
    };

    let original: OpenContextsHandler = unsafe { core::mem::transmute(original) };
    unsafe { original(this, selector, scene, activity) };
}

fn link_text(url: Option<&NSURL>) -> Option<String> {
    url.and_then(NSURL::absoluteString)
        .map(|link| link.to_string())
}

unsafe extern "C-unwind" fn contexts_left_for_discord(
    this: *mut AnyObject,
    selector: Sel,
) -> *mut AnyObject {
    let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    else {
        return Retained::autorelease_return(set_of(&[]));
    };

    let original: ContextsGetter = unsafe { core::mem::transmute(original) };
    let contexts = unsafe { original(this, selector) };

    let opened = OPENED_AT_LAUNCH
        .lock()
        .map(|opened| opened.clone())
        .unwrap_or_default();

    let Some(all) = (unsafe { contexts.as_ref() }).filter(|_| !opened.is_empty()) else {
        return contexts;
    };

    let remaining = contexts_where(all, |url| {
        link_text(url).is_none_or(|link| !opened.contains(&link))
    });

    Retained::autorelease_return(set_of(&remaining))
}

fn open_launch_links(options: &AnyObject) {
    let contexts: Option<Retained<AnyObject>> = unsafe { msg_send![options, URLContexts] };

    let Some(contexts) = contexts else {
        return;
    };

    let opened: Vec<String> = contexts_where(&contexts, opened_by_astral)
        .iter()
        .filter_map(|context| link_text(context_url(context).as_deref()))
        .collect();

    if opened.is_empty() {
        return;
    }

    if let Ok(mut links) = OPENED_AT_LAUNCH.lock() {
        *links = opened;
    }

    let getter: ContextsGetter = contexts_left_for_discord;
    route(
        options.class(),
        sel!(URLContexts),
        unsafe { core::mem::transmute::<ContextsGetter, Imp>(getter) },
        c"@@:",
    );
}

fn open_launch_intents(options: &AnyObject) {
    let item: Option<Retained<AnyObject>> = unsafe { msg_send![options, shortcutItem] };

    if let Some(item) = item {
        opened_intent(crate::host::intents::shortcut_url(&item));
    }

    let activities: Option<Retained<AnyObject>> = unsafe { msg_send![options, userActivities] };
    let activities: Option<Retained<NSArray<AnyObject>>> =
        activities.map(|set| unsafe { msg_send![&*set, allObjects] });

    for activity in activities.iter().flat_map(|list| list.iter()) {
        opened_intent(crate::host::intents::activity_url(&activity));
    }
}

unsafe extern "C-unwind" fn will_connect(
    this: *mut AnyObject,
    selector: Sel,
    scene: *mut AnyObject,
    session: *mut AnyObject,
    options: *mut AnyObject,
) {
    if let Some(options) = unsafe { options.as_ref() } {
        open_launch_links(options);
        open_launch_intents(options);
    }

    if let Some(original) =
        (unsafe { this.as_ref() }).and_then(|object| original_for(object, selector))
    {
        let original: ConnectHandler = unsafe { core::mem::transmute(original) };
        unsafe { original(this, selector, scene, session, options) };
    }

    if let Ok(mut links) = OPENED_AT_LAUNCH.lock() {
        links.clear();
    }
}

fn route_scene_class(class: &'static AnyClass) {
    let open: OpenContextsHandler = open_contexts;
    route(
        class,
        sel!(scene:openURLContexts:),
        unsafe { core::mem::transmute::<OpenContextsHandler, Imp>(open) },
        c"v@:@@",
    );
    let shortcut: ShortcutHandler = perform_shortcut;
    route(
        class,
        sel!(windowScene:performActionForShortcutItem:completionHandler:),
        unsafe { core::mem::transmute::<ShortcutHandler, Imp>(shortcut) },
        c"v@:@@@?",
    );
    let activity: OpenContextsHandler = continue_activity;
    route(
        class,
        sel!(scene:continueUserActivity:),
        unsafe { core::mem::transmute::<OpenContextsHandler, Imp>(activity) },
        c"v@:@@",
    );
    let connect: ConnectHandler = will_connect;
    route(
        class,
        sel!(scene:willConnectToSession:options:),
        unsafe { core::mem::transmute::<ConnectHandler, Imp>(connect) },
        c"v@:@@@",
    );
}

fn entry(dictionary: &AnyObject, key: &str) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![dictionary, objectForKey: &*NSString::from_str(key)] }
}

fn declared_scene_delegate() -> Option<&'static AnyClass> {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };

    let manifest: Option<Retained<AnyObject>> = unsafe {
        msg_send![&*bundle, objectForInfoDictionaryKey: &*NSString::from_str("UIApplicationSceneManifest")]
    };

    let configurations = entry(&*manifest?, "UISceneConfigurations")?;
    let roles = entry(&configurations, "UIWindowSceneSessionRoleApplication")?;
    let first: Option<Retained<AnyObject>> = unsafe { msg_send![&*roles, firstObject] };
    let name = entry(&*first?, "UISceneDelegateClassName")?;
    let name = std::ffi::CString::new(name.downcast_ref::<NSString>()?.to_string()).ok()?;

    AnyClass::get(&name)
}

fn defines(class: &AnyClass, selector: Sel) -> bool {
    class
        .instance_methods()
        .iter()
        .any(|method| method.name() == selector)
}

fn definer(class: &'static AnyClass, selector: Sel) -> Option<&'static AnyClass> {
    let mut current = Some(class);

    while let Some(candidate) = current {
        if defines(candidate, selector) {
            return Some(candidate);
        }

        current = candidate.superclass();
    }

    None
}

fn route(class: &'static AnyClass, selector: Sel, replacement: Imp, types: &CStr) {
    let owner = definer(class, selector);

    let Ok(mut originals) = originals().lock() else {
        return;
    };

    let entry = key(owner.unwrap_or(class), selector);

    if originals.contains_key(&entry) {
        return;
    }

    let original = match owner {
        Some(owner) => unsafe {
            method_setImplementation(
                class_getInstanceMethod(owner, selector).cast_mut(),
                replacement,
            )
        },
        None => {
            unsafe {
                class_addMethod(
                    core::ptr::from_ref(class).cast_mut(),
                    selector,
                    replacement,
                    types.as_ptr(),
                )
            };

            None
        }
    };

    originals.insert(entry, original);
}

fn conforms(object: &AnyObject, protocol: &CStr) -> bool {
    AnyProtocol::get(protocol).is_some_and(|protocol| {
        let conforms: bool = unsafe { msg_send![object, conformsToProtocol: protocol] };
        conforms
    })
}

fn route_delegate(delegate: Option<Retained<AnyObject>>) {
    let Some(delegate) = delegate else {
        return;
    };

    let class = delegate.class();

    if conforms(&delegate, c"UISceneDelegate") {
        route_scene_class(class);
    }

    if conforms(&delegate, c"UIApplicationDelegate") {
        let replacement: OpenUrlHandler = open_url;
        route(
            class,
            sel!(application:openURL:options:),
            unsafe { core::mem::transmute::<OpenUrlHandler, Imp>(replacement) },
            c"B@:@@@",
        );
    }
}

fn route_scene(scene: &AnyObject) {
    route_delegate(unsafe { msg_send![scene, delegate] });
}

fn route_launched() {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    route_delegate(unsafe { msg_send![&*application, delegate] });
    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application, connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };
    scenes.iter().for_each(|scene| route_scene(&scene));
}

fn observe(name: &NSString, handler: &RcBlock<dyn Fn(NonNull<AnyObject>)>) {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let nothing: *mut AnyObject = core::ptr::null_mut();

    let _: Option<Retained<AnyObject>> = unsafe {
        msg_send![&*center, addObserverForName: name, object: nothing, queue: nothing, usingBlock: &**handler]
    };
}

pub fn astral_route_incoming_links() {
    originals();

    if let Some(class) = declared_scene_delegate() {
        route_scene_class(class);
    }

    observe(
        unsafe { UISceneWillConnectNotification },
        &RcBlock::new(|notification: NonNull<AnyObject>| {
            let scene: Option<Retained<AnyObject>> =
                unsafe { msg_send![notification.as_ref(), object] };

            if let Some(scene) = scene {
                route_scene(&scene);
            }
        }),
    );
    observe(
        unsafe { UIApplicationDidFinishLaunchingNotification },
        &RcBlock::new(|_: NonNull<AnyObject>| route_launched()),
    );
}

use core::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;

use objc2::ffi::{class_getInstanceMethod, method_getImplementation, method_setImplementation};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

use crate::{DISCORD_APP_GROUP, choose, private_folder};

const APPLICATION_GROUPS: &str = "com.apple.security.application-groups";
const MARK: &str = ".astral-shared";
const EXTENSION: &str = "appex";
const CARRIED_KEY: &str = "astral.carried-app-group";
const DOCUMENT_DIRECTORY: usize = 9;
const APPLICATION_SUPPORT_DIRECTORY: usize = 14;
const PRIVATE_FOLDER: &str = "astral-shared";
const OWN_FOLDERS: [&str; 2] = ["astral", "Inbox"];
const USER_DOMAIN: usize = 1;

type CreateFromSelf = unsafe extern "C" fn(*const c_void) -> *mut c_void;

type CopyEntitlement =
    unsafe extern "C" fn(*mut c_void, *const NSString, *mut *mut c_void) -> *mut AnyObject;

type GroupMethod =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSString) -> *mut AnyObject;

unsafe extern "C" {
    fn CFRelease(object: *mut c_void);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    Nothing,
    PrivateFolder,
}

static SIGNED_GROUP: OnceLock<usize> = OnceLock::new();
static FALLBACK: OnceLock<Fallback> = OnceLock::new();
static STAND_IN: OnceLock<Option<PathBuf>> = OnceLock::new();
static ORIGINAL_SUITE: OnceLock<GroupMethod> = OnceLock::new();
static ORIGINAL_CONTAINER: OnceLock<GroupMethod> = OnceLock::new();

fn symbol<T>(name: &CStr) -> Option<T> {
    let address = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };

    (!address.is_null()).then(|| unsafe { core::mem::transmute_copy::<*mut c_void, T>(&address) })
}

fn texts(groups: &AnyObject) -> Vec<String> {
    let is_array: bool = unsafe { msg_send![groups, isKindOfClass: class!(NSArray)] };

    if !is_array {
        return Vec::new();
    }

    let count: usize = unsafe { msg_send![groups, count] };

    (0..count)
        .filter_map(|index| {
            let group: Retained<AnyObject> = unsafe { msg_send![groups, objectAtIndex: index] };
            let is_string: bool = unsafe { msg_send![&*group, isKindOfClass: class!(NSString)] };
            is_string.then(|| unsafe { Retained::cast_unchecked::<NSString>(group) }.to_string())
        })
        .collect()
}

fn signed_app_groups() -> Option<Vec<String>> {
    let create = symbol::<CreateFromSelf>(c"SecTaskCreateFromSelf")?;
    let copy = symbol::<CopyEntitlement>(c"SecTaskCopyValueForEntitlement")?;
    let task = unsafe { create(core::ptr::null()) };

    if task.is_null() {
        return None;
    }

    let key = NSString::from_str(APPLICATION_GROUPS);
    let value = unsafe { copy(task, &*key, core::ptr::null_mut()) };
    unsafe { CFRelease(task) };

    Some(unsafe { Retained::from_raw(value) }.map_or_else(Vec::new, |groups| texts(&groups)))
}

fn app_bundle_id() -> String {
    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };
    let path: Retained<NSString> = unsafe { msg_send![&*main, bundlePath] };
    let extension: Retained<NSString> = unsafe { msg_send![&*path, pathExtension] };

    let app = if extension.to_string() == EXTENSION {
        let plugins: Retained<NSString> =
            unsafe { msg_send![&*path, stringByDeletingLastPathComponent] };
        let app: Retained<NSString> =
            unsafe { msg_send![&*plugins, stringByDeletingLastPathComponent] };
        let bundle: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(NSBundle), bundleWithPath: &*app] };

        bundle.unwrap_or(main)
    } else {
        main
    };

    let identifier: Option<Retained<NSString>> = unsafe { msg_send![&*app, bundleIdentifier] };

    identifier.map_or_else(String::new, |identifier| identifier.to_string())
}

fn is_discord_group(identifier: *mut NSString) -> bool {
    unsafe { identifier.as_ref() }
        .is_some_and(|identifier| identifier.to_string() == DISCORD_APP_GROUP)
}

fn remapped(identifier: *mut NSString) -> *mut NSString {
    match SIGNED_GROUP.get() {
        Some(signed) if is_discord_group(identifier) => *signed as *mut NSString,
        _ => identifier,
    }
}

unsafe extern "C-unwind" fn remapped_suite(
    this: *mut AnyObject,
    selector: Sel,
    suite: *mut NSString,
) -> *mut AnyObject {
    let original = ORIGINAL_SUITE
        .get()
        .expect("initWithSuiteName: was swizzled");

    unsafe { original(this, selector, remapped(suite)) }
}

fn user_folder(directory: usize) -> Option<PathBuf> {
    let manager: Retained<AnyObject> = unsafe { msg_send![class!(NSFileManager), defaultManager] };
    let urls: Retained<AnyObject> =
        unsafe { msg_send![&*manager, URLsForDirectory: directory, inDomains: USER_DOMAIN] };
    let first: Option<Retained<AnyObject>> = unsafe { msg_send![&*urls, firstObject] };
    let path: Option<Retained<NSString>> = unsafe { msg_send![&*first?, path] };

    path.map(|path| PathBuf::from(path.to_string()))
}

/// Stands in for the container of a group the app isn't signed for. People can see and back up the Documents
/// folder, so that only remains for when the private one can't be made.
fn stand_in() -> Option<PathBuf> {
    let visible = user_folder(DOCUMENT_DIRECTORY)?;
    let private = user_folder(APPLICATION_SUPPORT_DIRECTORY)?.join(PRIVATE_FOLDER);

    match private_folder::prepare(&visible, &private, &OWN_FOLDERS) {
        Ok(()) => Some(private),
        Err(_) => Some(visible),
    }
}

fn stand_in_url() -> *mut AnyObject {
    let Some(folder) = STAND_IN.get_or_init(stand_in) else {
        return core::ptr::null_mut();
    };
    let path = NSString::from_str(&folder.to_string_lossy());
    let url: Retained<AnyObject> =
        unsafe { msg_send![class!(NSURL), fileURLWithPath: &*path, isDirectory: true] };

    Retained::autorelease_ptr(url)
}

unsafe extern "C-unwind" fn remapped_container(
    this: *mut AnyObject,
    selector: Sel,
    group: *mut NSString,
) -> *mut AnyObject {
    let original = ORIGINAL_CONTAINER
        .get()
        .expect("containerURLForSecurityApplicationGroupIdentifier: was swizzled");
    let container = unsafe { original(this, selector, remapped(group)) };
    let falls_back = FALLBACK.get() == Some(&Fallback::PrivateFolder);

    if container.is_null() && falls_back && is_discord_group(group) {
        stand_in_url()
    } else {
        container
    }
}

fn swizzle(
    class: &AnyClass,
    selector: Sel,
    replacement: GroupMethod,
    original: &OnceLock<GroupMethod>,
) {
    let method = unsafe { class_getInstanceMethod(class, selector) };

    if method.is_null() {
        return;
    }

    let Some(previous) = (unsafe { method_getImplementation(method) }) else {
        return;
    };

    let _ = original.set(unsafe { core::mem::transmute::<Imp, GroupMethod>(previous) });
    let replacement = unsafe { core::mem::transmute::<GroupMethod, Imp>(replacement) };
    unsafe { method_setImplementation(method.cast_mut(), replacement) };
}

fn suite(name: &NSString, open: GroupMethod) -> Option<Retained<AnyObject>> {
    let allocated: *mut AnyObject = unsafe { msg_send![class!(NSUserDefaults), alloc] };
    let name = core::ptr::from_ref(name).cast_mut();

    unsafe { Retained::from_raw(open(allocated, sel!(initWithSuiteName:), name)) }
}

fn carry_defaults(signed: &NSString) {
    let Some(open) = ORIGINAL_SUITE.get() else {
        return;
    };

    let discord = NSString::from_str(DISCORD_APP_GROUP);
    let carried = NSString::from_str(CARRIED_KEY);

    let Some(target) = suite(signed, *open) else {
        return;
    };

    let done: bool = unsafe { msg_send![&*target, boolForKey: &*carried] };

    if done {
        return;
    }

    let source = suite(&discord, *open);
    let values: Option<Retained<AnyObject>> = source
        .and_then(|source| unsafe { msg_send![&*source, persistentDomainForName: &*discord] });

    if let Some(values) = values {
        let keys: Retained<AnyObject> = unsafe { msg_send![&*values, allKeys] };

        for key in texts(&keys) {
            let key = NSString::from_str(&key);
            let existing: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*target, objectForKey: &*key] };

            if existing.is_none() {
                let value: Option<Retained<AnyObject>> =
                    unsafe { msg_send![&*values, objectForKey: &*key] };
                let _: () =
                    unsafe { msg_send![&*target, setObject: value.as_deref(), forKey: &*key] };
            }
        }
    }

    let _: () = unsafe { msg_send![&*target, setBool: true, forKey: &*carried] };
}

fn remap(signed: Option<&str>, fallback: Fallback) {
    let _ = FALLBACK.set(fallback);
    let signed = signed.map(NSString::from_str);

    if let Some(signed) = &signed {
        let _ = SIGNED_GROUP.set(Retained::into_raw(signed.clone()) as usize);
        swizzle(
            class!(NSUserDefaults),
            sel!(initWithSuiteName:),
            remapped_suite,
            &ORIGINAL_SUITE,
        );
    }

    swizzle(
        class!(NSFileManager),
        sel!(containerURLForSecurityApplicationGroupIdentifier:),
        remapped_container,
        &ORIGINAL_CONTAINER,
    );

    if fallback == Fallback::PrivateFolder
        && let Some(signed) = &signed
    {
        carry_defaults(signed);
    }
}

fn mark_path(group: &str) -> Option<String> {
    let manager: Retained<AnyObject> = unsafe { msg_send![class!(NSFileManager), defaultManager] };
    let group = NSString::from_str(group);
    let url: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*manager, containerURLForSecurityApplicationGroupIdentifier: &*group] };
    let path: Option<Retained<NSString>> = unsafe { msg_send![&*url?, path] };

    Some(format!("{}/{MARK}", path?))
}

fn is_marked(group: &str) -> bool {
    mark_path(group).is_some_and(|path| std::path::Path::new(&path).exists())
}

pub fn install(fallback: Fallback) {
    let Some(groups) = signed_app_groups() else {
        return;
    };

    let chosen = choose(&groups, &app_bundle_id(), is_marked);

    if groups.len() > 1
        && fallback != Fallback::Nothing
        && let Some(path) = chosen.and_then(mark_path)
    {
        let _ = std::fs::write(path, []);
    }

    match chosen {
        Some(DISCORD_APP_GROUP) => {}
        None if fallback == Fallback::Nothing => {}
        chosen => remap(chosen, fallback),
    }
}

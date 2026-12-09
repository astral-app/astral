use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSBundle, NSCopying, NSString, ns_string};

use crate::runtime::shared::Shared;
use crate::runtime::swizzle::{Kind, replace};

type InfoGetter = unsafe extern "C-unwind" fn(*mut NSBundle, Sel) -> *mut AnyObject;

type InfoValueGetter =
    unsafe extern "C-unwind" fn(*mut NSBundle, Sel, *mut NSString) -> *mut AnyObject;

struct Restored {
    key: Shared<NSString>,
    value: Shared<NSString>,
}

static RESTORED_VALUES: OnceLock<Vec<Restored>> = OnceLock::new();
static ORIGINAL_INFO: OnceLock<InfoGetter> = OnceLock::new();
static ORIGINAL_VALUE: OnceLock<InfoValueGetter> = OnceLock::new();
static RESTORED_INFO: OnceLock<Shared<AnyObject>> = OnceLock::new();

fn is_main(bundle: *mut NSBundle) -> bool {
    core::ptr::eq(bundle, Retained::as_ptr(&NSBundle::mainBundle()))
}

fn restored_values() -> &'static [Restored] {
    RESTORED_VALUES.get().map_or(&[], Vec::as_slice)
}

fn restored(info: &AnyObject) -> Retained<AnyObject> {
    let mutable: Retained<AnyObject> = unsafe { msg_send![info, mutableCopy] };

    for restored in restored_values() {
        let _: () = unsafe {
            msg_send![&*mutable, setObject: &*restored.value.0, forKey: &*restored.key.0]
        };
    }

    unsafe { msg_send![&*mutable, copy] }
}

unsafe extern "C-unwind" fn restored_info(bundle: *mut NSBundle, selector: Sel) -> *mut AnyObject {
    let Some(original) = ORIGINAL_INFO.get() else {
        return core::ptr::null_mut();
    };

    let info = unsafe { original(bundle, selector) };

    let Some(current) = (unsafe { info.as_ref() }) else {
        return info;
    };

    if !is_main(bundle) {
        return info;
    }

    Retained::as_ptr(&RESTORED_INFO.get_or_init(|| Shared(restored(current))).0).cast_mut()
}

unsafe extern "C-unwind" fn restored_value(
    bundle: *mut NSBundle,
    selector: Sel,
    key: *mut NSString,
) -> *mut AnyObject {
    let asked = unsafe { key.as_ref() };
    let restored = asked.filter(|_| is_main(bundle)).and_then(|asked| {
        restored_values()
            .iter()
            .find(|restored| asked.isEqualToString(restored.key.get()))
    });

    if let Some(restored) = restored {
        return Retained::as_ptr(&restored.value.0).cast_mut().cast();
    }

    match ORIGINAL_VALUE.get() {
        Some(original) => unsafe { original(bundle, selector, key) },
        None => core::ptr::null_mut(),
    }
}

fn original_value(original_key: &NSString) -> Option<Retained<NSString>> {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(original_key)?
        .downcast::<NSString>()
        .ok()
        .filter(|value| value.length() > 0)
}

fn stamped_values() -> Vec<Restored> {
    [
        (
            ns_string!("CFBundleVersion"),
            ns_string!("AstralDiscordBuild"),
        ),
        (
            ns_string!("CFBundleShortVersionString"),
            ns_string!("AstralDiscordVersion"),
        ),
    ]
    .into_iter()
    .filter_map(|(key, original_key)| {
        original_value(original_key).map(|value| Restored {
            key: Shared(key.copy()),
            value: Shared(value),
        })
    })
    .collect()
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralRestoreDiscordBuild() {
    let values = stamped_values();

    let Some(bundle) = AnyClass::get(c"NSBundle").filter(|_| !values.is_empty()) else {
        return;
    };

    if RESTORED_VALUES.set(values).is_err() {
        return;
    }

    let info = unsafe {
        replace(
            bundle,
            &Kind::Instance,
            sel!(infoDictionary),
            core::mem::transmute::<InfoGetter, Imp>(restored_info),
        )
    };

    if let Some(info) = info {
        let _ = ORIGINAL_INFO.set(unsafe { core::mem::transmute::<Imp, InfoGetter>(info) });
    }

    let value = unsafe {
        replace(
            bundle,
            &Kind::Instance,
            sel!(objectForInfoDictionaryKey:),
            core::mem::transmute::<InfoValueGetter, Imp>(restored_value),
        )
    };

    if let Some(value) = value {
        let _ = ORIGINAL_VALUE.set(unsafe { core::mem::transmute::<Imp, InfoValueGetter>(value) });
    }
}

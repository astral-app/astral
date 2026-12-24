use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use astral_core::support::log::{WARNING, log};
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSString, NSURL};

use crate::runtime::bridging::text;
use crate::runtime::swizzle::{Kind, replace};

const PROCESS_SCOPE: u32 = 1;
const DISCORD_FONT_PREFIX: &str = "ggsans-";

type FontWithNameSize =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSString, CGFloat) -> *mut AnyObject;

static ORIGINAL: OnceLock<FontWithNameSize> = OnceLock::new();
static REGISTERED: Mutex<Option<HashMap<String, FontFile>>> = Mutex::new(None);

#[derive(Clone, PartialEq)]
struct FontFile {
    path: String,
    modified: Option<SystemTime>,
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontManagerRegisterFontsForURL(
        url: *const NSURL,
        scope: u32,
        error: *mut *mut AnyObject,
    ) -> bool;
    fn CTFontManagerUnregisterFontsForURL(
        url: *const NSURL,
        scope: u32,
        error: *mut *mut AnyObject,
    ) -> bool;
}

type ChangeFont = unsafe extern "C" fn(*const NSURL, u32, *mut *mut AnyObject) -> bool;

fn change_font(change: ChangeFont, file: &FontFile) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.path));

    unsafe { change(&raw const *url, PROCESS_SCOPE, core::ptr::null_mut()) }
}

fn register_once(name: &str, path: &str) {
    let file = FontFile {
        path: path.to_owned(),
        modified: std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok(),
    };

    let Ok(mut registered) = REGISTERED.lock() else {
        return;
    };

    let registered = registered.get_or_insert_with(HashMap::new);

    if registered.get(name) == Some(&file) {
        return;
    }

    if let Some(previous) = registered.insert(name.to_owned(), file.clone())
        && !change_font(CTFontManagerUnregisterFontsForURL, &previous)
    {
        log(
            WARNING,
            "fonts",
            &format!(
                "Failed to unload the previous {name} from {}",
                previous.path
            ),
        );
    }

    change_font(CTFontManagerRegisterFontsForURL, &file);
}

fn replacement_name(name: &str) -> Option<String> {
    if !name.starts_with(DISCORD_FONT_PREFIX) {
        return None;
    }

    let found = astral_core::app::fonts::replacement(name)?;

    if found.face.name.is_empty() {
        return None;
    }

    if !found.face.file.is_empty() {
        register_once(&found.face.name, &found.face.file);
    }

    Some(found.face.name)
}

unsafe extern "C-unwind" fn font_with_name_size(
    font_class: *mut AnyObject,
    selector: Sel,
    name: *mut NSString,
    size: CGFloat,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL.get() else {
        return core::ptr::null_mut();
    };

    let replacement = unsafe { name.as_ref() }.and_then(|name| replacement_name(&text(name)));

    if let Some(replacement) = replacement {
        let replaced = NSString::from_str(&replacement);

        let font = unsafe {
            original(
                font_class,
                selector,
                objc2::rc::Retained::as_ptr(&replaced).cast_mut(),
                size,
            )
        };

        if !font.is_null() {
            return font;
        }
    }

    unsafe { original(font_class, selector, name, size) }
}

pub fn astral_install_font_packs() {
    let Some(font) = AnyClass::get(c"UIFont") else {
        return;
    };

    if ORIGINAL.get().is_some() {
        return;
    }

    let replacement = unsafe { core::mem::transmute::<FontWithNameSize, Imp>(font_with_name_size) };

    if let Some(original) =
        unsafe { replace(font, &Kind::Class, sel!(fontWithName:size:), replacement) }
    {
        let _ = ORIGINAL.set(unsafe { core::mem::transmute::<Imp, FontWithNameSize>(original) });
    }
}

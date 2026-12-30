use std::path::Path;
use std::sync::OnceLock;

use astral_core::app::name_fonts;
use block2::{Block, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSError, NSString, NSURL};

use crate::launch::bootstrap::state_directory;
use crate::runtime::bridging::text;
use crate::runtime::shared::Sendable;
use crate::runtime::swizzle::{Kind, replace};

const FONTS_TAG: &str = "fonts";

type Answer = Block<dyn Fn(*mut NSError)>;
type AskForResources = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut Answer);
type FindResource =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSString, *mut NSString) -> *mut NSURL;

static ORIGINAL_ASK: OnceLock<AskForResources> = OnceLock::new();
static ORIGINAL_FIND: OnceLock<FindResource> = OnceLock::new();

fn wants_fonts(request: *mut AnyObject) -> bool {
    let Some(request) = (unsafe { request.as_ref() }) else {
        return false;
    };

    let tags: Retained<AnyObject> = unsafe { msg_send![request, tags] };

    unsafe { msg_send![&*tags, containsObject: &*NSString::from_str(FONTS_TAG)] }
}

/// Discord asks the App Store for its font pack when it is not on the phone yet. That fails on
/// installs from elsewhere, so those get the fonts from astral.
unsafe extern "C-unwind" fn ask_for_resources(
    request: *mut AnyObject,
    selector: Sel,
    answer: *mut Answer,
) {
    let Some(original) = ORIGINAL_ASK.get() else {
        return;
    };

    let discord = wants_fonts(request)
        .then(|| unsafe { RcBlock::copy(answer) })
        .flatten();

    let Some(discord) = discord else {
        unsafe { original(request, selector, answer) };
        return;
    };

    let discord = Sendable(discord);
    let answer = RcBlock::new(move |error: *mut NSError| {
        let Some(error) = (unsafe { Retained::retain(error) }) else {
            discord.0.call((core::ptr::null_mut(),));
            return;
        };

        let waiting = Sendable((discord.0.clone(), error));
        astral_core::support::executor::spawn(move || {
            let ready = name_fonts::download(Path::new(state_directory()));
            let (discord, error) = waiting.into_inner();

            discord.call((if ready {
                core::ptr::null_mut()
            } else {
                Retained::as_ptr(&error).cast_mut()
            },));
        });
    });

    unsafe { original(request, selector, RcBlock::as_ptr(&answer)) };
}

unsafe extern "C-unwind" fn find_resource(
    bundle: *mut AnyObject,
    selector: Sel,
    name: *mut NSString,
    extension: *mut NSString,
) -> *mut NSURL {
    let Some(original) = ORIGINAL_FIND.get() else {
        return core::ptr::null_mut();
    };

    let found = unsafe { original(bundle, selector, name, extension) };

    if !found.is_null() || !extension.is_null() {
        return found;
    }

    let font = unsafe { name.as_ref() }
        .and_then(|name| name_fonts::downloaded(Path::new(state_directory()), &text(name)));

    font.map_or(found, |font| {
        Retained::autorelease_return(NSURL::fileURLWithPath(&NSString::from_str(
            &font.to_string_lossy(),
        )))
    })
}

pub fn install() {
    let (Some(request), Some(bundle)) = (
        AnyClass::get(c"NSBundleResourceRequest"),
        AnyClass::get(c"NSBundle"),
    ) else {
        return;
    };

    if ORIGINAL_ASK.get().is_some() {
        return;
    }

    let ask = unsafe { core::mem::transmute::<AskForResources, Imp>(ask_for_resources) };
    let find = unsafe { core::mem::transmute::<FindResource, Imp>(find_resource) };

    if let Some(original) = unsafe {
        replace(
            bundle,
            &Kind::Instance,
            sel!(URLForResource:withExtension:),
            find,
        )
    } {
        let _ = ORIGINAL_FIND.set(unsafe { core::mem::transmute::<Imp, FindResource>(original) });
    }

    if let Some(original) = unsafe {
        replace(
            request,
            &Kind::Instance,
            sel!(beginAccessingResourcesWithCompletionHandler:),
            ask,
        )
    } {
        let _ = ORIGINAL_ASK.set(unsafe { core::mem::transmute::<Imp, AskForResources>(original) });
    }
}

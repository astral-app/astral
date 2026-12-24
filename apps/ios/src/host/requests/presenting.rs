use astral_core::app;
use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSString, NSURL};
use serde_json::{Value, json};

use super::main_thread::{background, main_async};
use super::press::scene_windows;
use super::{FILE_SCHEME, dictionary, dictionary_of, field, ns, optional_text, spec_of, url};

pub(super) fn top_controller() -> Option<Retained<AnyObject>> {
    crate::phoenix::image::top_controller()
}

pub(super) fn present_from_top(controller: &AnyObject) {
    let Some(top) = top_controller() else {
        return;
    };

    let view: Retained<AnyObject> = unsafe { msg_send![&*top, view] };

    let popover: Option<Retained<AnyObject>> =
        unsafe { msg_send![controller, popoverPresentationController] };

    if let Some(popover) = popover {
        let _: () = unsafe { msg_send![&*popover, setSourceView: &*view] };
    }

    let nothing: *const AnyObject = core::ptr::null();

    let _: () = unsafe {
        msg_send![&*top, presentViewController: controller, animated: true, completion: nothing]
    };
}

pub(super) fn share(item: Retained<AnyObject>) {
    main_async(move || {
        let items = NSArray::from_retained_slice(&[item]);
        let nothing: *const AnyObject = core::ptr::null();

        let sheet: Retained<AnyObject> = unsafe {
            msg_send![msg_send![class!(UIActivityViewController), alloc], initWithActivityItems: &*items, applicationActivities: nothing]
        };

        present_from_top(&sheet);
    });
}

pub(super) fn web_auth(request: u64, address: &str, callback: &str) -> Reply {
    let completion = RcBlock::new(
        |completed: u64, url: *mut NSString, cookies: *mut NSString, error: *mut NSString| {
            app::complete_web_auth(
                completed,
                optional_text(url),
                optional_text(cookies),
                optional_text(error),
            );
        },
    );

    Reply::Flag(crate::host::browser_auth::astral_open_plugin_web_auth(
        request,
        &ns(address),
        &ns(callback),
        &completion,
    ))
}

pub(super) fn confirm(request: u64, spec: &str) -> Reply {
    let spec = spec_of(spec);
    let options = json!({
        "title": field(&spec, "title", ""),
        "message": field(&spec, "message", ""),
        "image": field(&spec, "image", ""),
        "icon": field(&spec, "icon", ""),
        "subtitle": field(&spec, "subtitle", ""),
        "details": spec.get("details").filter(|details| details.is_array()).cloned().unwrap_or_else(|| json!([])),
        "confirm": field(&spec, "confirm", "OK"),
        "cancel": field(&spec, "cancel", "Cancel"),
        "destructive": spec.get("destructive").and_then(Value::as_bool).unwrap_or(false),
    });

    let Some(options) = dictionary_of(&options) else {
        return Reply::Flag(false);
    };

    let completion = RcBlock::new(move |accepted: Bool| {
        let accepted = accepted.as_bool();
        background(move || app::complete_confirm(request, accepted));
    });

    Reply::Flag(
        crate::interface::confirm_sheet::astral_show_confirm(&options, &completion).as_bool(),
    )
}

pub(super) fn open_sheet(sheet: u64, spec: &str) -> Reply {
    let Some(spec) = dictionary(spec) else {
        return Reply::Flag(false);
    };

    Reply::Flag(crate::interface::plugin_sheet::astral_open_sheet(sheet, &spec).as_bool())
}

pub(super) fn update_sheet(sheet: u64, spec: &str) -> Reply {
    if let Some(spec) = dictionary(spec) {
        crate::interface::plugin_sheet::astral_update_sheet(sheet, &spec);
    }

    Reply::Done
}

pub(super) fn strings(values: &[&str]) -> Retained<NSArray<NSString>> {
    let values: Vec<Retained<NSString>> = values.iter().map(|value| ns(value)).collect();

    NSArray::from_retained_slice(&values)
}

pub(super) fn pick_file(request: u64, extensions: &str) -> Reply {
    let extensions: Vec<&str> = extensions
        .split('\n')
        .filter(|extension| !extension.is_empty())
        .collect();
    let completion = RcBlock::new(
        |completed: u64, path: *mut NSString, name: *mut NSString, error: *mut NSString| {
            match optional_text(path) {
                Some(path) => app::complete_file_pick_at(
                    completed,
                    &optional_text(name).unwrap_or_default(),
                    &path,
                ),
                None => {
                    app::complete_file_pick(completed, None, None, optional_text(error).as_deref())
                }
            }
        },
    );

    Reply::Flag(
        crate::interface::file_picker::astral_pick_plugin_file(
            request,
            &strings(&extensions),
            &completion,
        )
        .as_bool(),
    )
}

pub(super) fn edit_text(
    request: u64,
    title: &str,
    value: &str,
    maximum: i32,
    verbatim: bool,
) -> Reply {
    let completion = RcBlock::new(move |edited: *mut NSString| {
        app::complete_text_edit(request, optional_text(edited));
    });
    let maximum = usize::try_from(maximum).unwrap_or(0);
    crate::interface::file_picker::astral_edit_text(
        &ns(title),
        &ns(value),
        maximum,
        verbatim,
        &completion,
    );

    Reply::Flag(true)
}

type Presentation = (Retained<AnyObject>, Retained<AnyObject>);

fn shown_over(root: &AnyObject) -> Vec<Retained<AnyObject>> {
    let presented = |controller: &AnyObject| -> Option<Retained<AnyObject>> {
        unsafe { msg_send![controller, presentedViewController] }
    };

    core::iter::successors(presented(root), |controller| presented(controller)).collect()
}

fn presentation_of(controller: &AnyObject) -> Option<Presentation> {
    let presentation: Option<Retained<AnyObject>> =
        unsafe { msg_send![controller, presentationController] };

    let presentation = presentation?;
    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*presentation, delegate] };

    Some((presentation, delegate?))
}

/// UIKit tells the delegate only about a sheet the user swiped away.
fn tell_dismissed(presentations: &[Presentation]) {
    let dismissed = sel!(presentationControllerDidDismiss:);

    for (presentation, delegate) in presentations {
        let listens: bool = unsafe { msg_send![&**delegate, respondsToSelector: dismissed] };

        if listens {
            let _: () = unsafe {
                msg_send![&**delegate, presentationControllerDidDismiss: &**presentation]
            };
        }
    }
}

/// Discord closes its own sheets the way VoiceOver's escape gesture does. A sheet that is taken
/// away without it stays marked as open, and Discord never opens it again.
fn close_over(root: &AnyObject) {
    let mut shown = shown_over(root);
    shown.reverse();

    let escaped = shown
        .iter()
        .take_while(|controller| unsafe { msg_send![&***controller, accessibilityPerformEscape] })
        .count();
    let left = shown.split_off(escaped);

    if left.is_empty() {
        return;
    }

    let presentations: Vec<Presentation> = left
        .iter()
        .filter_map(|controller| presentation_of(controller))
        .collect();
    let completion = RcBlock::new(move || tell_dismissed(&presentations));

    let _: () =
        unsafe { msg_send![root, dismissViewControllerAnimated: true, completion: &*completion] };
}

pub(super) fn dismiss_sheets() -> Reply {
    main_async(|| {
        for window in scene_windows() {
            let key: bool = unsafe { msg_send![&*window, isKeyWindow] };

            let root: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*window, rootViewController] };

            if let Some(root) = root.filter(|_| key) {
                close_over(&root);
            }
        }
    });

    Reply::Flag(true)
}

pub(super) fn edit_media(request: u64, address: &str) -> Reply {
    let Some(link) = url(address).filter(|link| {
        link.scheme()
            .is_some_and(|scheme| scheme.to_string() == "https")
    }) else {
        return Reply::Flag(false);
    };

    let completion = RcBlock::new(move |saved: Bool| {
        let saved = saved.as_bool();
        background(move || app::complete_media_edit(request, saved));
    });
    crate::interface::media_editor::astral_edit_media(&link, &completion);

    Reply::Flag(true)
}

pub(super) fn share_text(text: &str) -> Reply {
    if text.is_empty() {
        return Reply::Flag(false);
    }

    let item: Retained<AnyObject> = match text.strip_prefix(FILE_SCHEME) {
        Some(path) if !std::path::Path::new(path).exists() => return Reply::Flag(false),
        Some(path) => NSURL::fileURLWithPath(&ns(path)).into_super().into(),
        None => ns(text).into_super().into(),
    };

    share(item);

    Reply::Flag(true)
}

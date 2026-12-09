use astral_core::app;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSString;

use super::targets::{identifier_of, is_kind, superview};

use super::{
    SEARCH_INPUT_PREFIX, SHEET_INPUT_DEPTH, SHEET_INPUT_PREFIX,
    UITextFieldTextDidChangeNotification, UITextViewTextDidChangeNotification,
};

fn sheet_input_identifier(view: &AnyObject) -> Option<String> {
    let mut candidate = Some(view.retain());

    for _ in 0..SHEET_INPUT_DEPTH {
        let current = candidate?;
        let identifier = identifier_of(&current);

        if identifier.starts_with(SHEET_INPUT_PREFIX) || identifier.starts_with(SEARCH_INPUT_PREFIX)
        {
            return Some(identifier);
        }

        candidate = superview(&current);
    }

    None
}

fn report_sheet_input(notification: &AnyObject) {
    let object: Option<Retained<AnyObject>> = unsafe { msg_send![notification, object] };

    let Some(view) = object.filter(|object| is_kind(object, Some(class!(UIView)))) else {
        return;
    };

    let Some(identifier) = sheet_input_identifier(&view) else {
        return;
    };

    let responds: Bool = unsafe { msg_send![&*view, respondsToSelector: sel!(text)] };

    let text: Option<Retained<NSString>> = if responds.as_bool() {
        unsafe { msg_send![&*view, text] }
    } else {
        None
    };

    app::sheet_input_changed(
        &identifier,
        &text.map(|text| text.to_string()).unwrap_or_default(),
    );
}

pub(super) fn observe_sheet_inputs() {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };

    for name in [unsafe { UITextFieldTextDidChangeNotification }, unsafe {
        UITextViewTextDidChangeNotification
    }] {
        let handler = RcBlock::new(|notification: core::ptr::NonNull<AnyObject>| {
            report_sheet_input(unsafe { notification.as_ref() })
        });
        let nothing: *const AnyObject = core::ptr::null();

        let _: Retained<AnyObject> = unsafe {
            msg_send![&*center, addObserverForName: name, object: nothing, queue: &*main, usingBlock: &*handler]
        };
    }
}

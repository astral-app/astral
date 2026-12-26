use core::ptr::NonNull;

use astral_core::app;
use astral_core::app::host::Reply;
use astral_core::support::question::{DateMode, DateQuestion};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;

use super::main_thread::{background, main_async};
use super::presenting::{present_from_top, top_controller};

use super::{
    ACTION_CANCEL, ACTION_DEFAULT, ACTION_SHEET, DATE_PICKER_HEIGHT, MODE_DATE, MODE_DATE_AND_TIME,
    MODE_TIME, PERMILLE, WHEELS, ns,
};

fn date_of(moment: Option<i64>) -> Option<Retained<AnyObject>> {
    let milliseconds = moment? as f64;

    Some(unsafe {
        msg_send![class!(NSDate), dateWithTimeIntervalSince1970: milliseconds / PERMILLE]
    })
}

fn alert_action(title: &str, style: isize, handler: impl Fn() + 'static) -> Retained<AnyObject> {
    let handler = RcBlock::new(move |_action: NonNull<AnyObject>| handler());

    unsafe {
        msg_send![class!(UIAlertAction), actionWithTitle: &*ns(title), style: style, handler: &*handler]
    }
}

fn date_picker(question: &DateQuestion) -> Retained<AnyObject> {
    let picker: Retained<AnyObject> = unsafe { msg_send![class!(UIDatePicker), new] };

    let mode = match question.mode {
        DateMode::Time => MODE_TIME,
        DateMode::DateTime => MODE_DATE_AND_TIME,
        DateMode::Date => MODE_DATE,
    };

    let initial =
        date_of(question.initial).unwrap_or_else(|| unsafe { msg_send![class!(NSDate), date] });
    let _: () = unsafe { msg_send![&*picker, setPreferredDatePickerStyle: WHEELS] };
    let _: () = unsafe { msg_send![&*picker, setDatePickerMode: mode] };
    let _: () = unsafe { msg_send![&*picker, setDate: &*initial] };

    let _: () =
        unsafe { msg_send![&*picker, setMinimumDate: date_of(question.minimum).as_deref()] };

    let _: () =
        unsafe { msg_send![&*picker, setMaximumDate: date_of(question.maximum).as_deref()] };

    picker
}

fn finish_date(request: u64, date: Option<&AnyObject>) {
    let picked = date.map(|date| {
        let seconds: f64 = unsafe { msg_send![date, timeIntervalSince1970] };
        (seconds * PERMILLE).round() as i64
    });
    background(move || app::complete_date(request, picked));
}

fn present_date_picker(request: u64, question: &DateQuestion) {
    if top_controller().is_none() {
        finish_date(request, None);
        return;
    }

    let picker = date_picker(question);
    let content: Retained<AnyObject> = unsafe { msg_send![class!(UIViewController), new] };
    let _: () = unsafe { msg_send![&*content, setView: &*picker] };

    let _: () = unsafe {
        msg_send![&*content, setPreferredContentSize: CGSize::new(0.0, DATE_PICKER_HEIGHT)]
    };

    let title = (!question.title.is_empty()).then(|| ns(&question.title));
    let nothing: *const NSString = core::ptr::null();

    let alert: Retained<AnyObject> = unsafe {
        msg_send![class!(UIAlertController), alertControllerWithTitle: title.as_deref(), message: nothing, preferredStyle: ACTION_SHEET]
    };

    let _: () =
        unsafe { msg_send![&*alert, setValue: &*content, forKey: &*ns("contentViewController")] };

    let chosen = picker.clone();
    let done = alert_action("Done", ACTION_DEFAULT, move || {
        let date: Retained<AnyObject> = unsafe { msg_send![&*chosen, date] };
        finish_date(request, Some(&date));
    });
    let cancel = alert_action("Cancel", ACTION_CANCEL, move || finish_date(request, None));
    let _: () = unsafe { msg_send![&*alert, addAction: &*done] };
    let _: () = unsafe { msg_send![&*alert, addAction: &*cancel] };
    present_from_top(&alert);
}

pub(super) fn pick_date(request: u64, question: &DateQuestion) -> Reply {
    let question = question.clone();
    main_async(move || present_date_picker(request, &question));

    Reply::Flag(true)
}

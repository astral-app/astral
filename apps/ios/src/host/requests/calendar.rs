use core::cell::RefCell;

use astral_core::app::host::{CalendarEntry, Reply};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, class, define_class, msg_send};

use super::main_thread::main_async;
use super::ns;
use super::presenting::present_from_top;

const MILLISECONDS: f64 = 1000.0;

thread_local! {
    static CLOSER: RefCell<Option<Retained<EditorCloser>>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralCalendarEditorCloser"]
    #[thread_kind = MainThreadOnly]
    struct EditorCloser;

    impl EditorCloser {
        #[unsafe(method(eventEditViewController:didCompleteWithAction:))]
        fn finished(&self, controller: &AnyObject, _action: isize) {
            let nothing: *const AnyObject = core::ptr::null();
            let _: () = unsafe { msg_send![controller, dismissViewControllerAnimated: true, completion: nothing] };
        }
    }
);

struct Entry {
    title: String,
    starts_ms: i64,
    ends_ms: i64,
    location: String,
    notes: String,
}

fn editor_class() -> Option<&'static AnyClass> {
    if let Some(class) = AnyClass::get(c"EKEventEditViewController") {
        return Some(class);
    }

    unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/EventKitUI.framework/EventKitUI".as_ptr(),
            libc::RTLD_LAZY,
        )
    };

    AnyClass::get(c"EKEventEditViewController")
}

fn date(milliseconds: i64) -> Retained<AnyObject> {
    let seconds = milliseconds as f64 / MILLISECONDS;

    unsafe { msg_send![class!(NSDate), dateWithTimeIntervalSince1970: seconds] }
}

fn closer(marker: MainThreadMarker) -> Retained<EditorCloser> {
    CLOSER.with_borrow_mut(|closer| {
        closer
            .get_or_insert_with(|| unsafe { msg_send![EditorCloser::alloc(marker), init] })
            .clone()
    })
}

fn present(editor: &AnyClass, entry: &Entry) -> Option<()> {
    let marker = MainThreadMarker::new()?;
    let store: Retained<AnyObject> = unsafe { msg_send![AnyClass::get(c"EKEventStore")?, new] };

    let event: Retained<AnyObject> =
        unsafe { msg_send![AnyClass::get(c"EKEvent")?, eventWithEventStore: &*store] };

    let controller: Retained<AnyObject> = unsafe { msg_send![editor, new] };

    unsafe {
        let _: () = msg_send![&*event, setTitle: &*ns(&entry.title)];
        let _: () = msg_send![&*event, setStartDate: &*date(entry.starts_ms)];
        let _: () = msg_send![&*event, setEndDate: &*date(entry.ends_ms)];

        if !entry.location.is_empty() {
            let _: () = msg_send![&*event, setLocation: &*ns(&entry.location)];
        }

        if !entry.notes.is_empty() {
            let _: () = msg_send![&*event, setNotes: &*ns(&entry.notes)];
        }

        let _: () = msg_send![&*controller, setEventStore: &*store];
        let _: () = msg_send![&*controller, setEvent: &*event];
        let _: () = msg_send![&*controller, setEditViewDelegate: &*closer(marker)];
    }

    present_from_top(&controller);

    Some(())
}

pub(super) fn add(entry: &CalendarEntry) -> Reply {
    let Some(editor) = editor_class() else {
        return Reply::Flag(false);
    };

    let entry = Entry {
        title: entry.title.to_owned(),
        starts_ms: entry.starts_ms,
        ends_ms: entry.ends_ms,
        location: entry.location.to_owned(),
        notes: entry.notes.to_owned(),
    };

    main_async(move || {
        present(editor, &entry);
    });

    Reply::Flag(true)
}

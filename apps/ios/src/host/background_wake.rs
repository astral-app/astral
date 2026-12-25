use core::ffi::c_char;
use core::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, NSObject, Sel};
use objc2::{AnyThread, class, define_class, msg_send, sel};
use objc2_foundation::{NSArray, NSString, NSURL};

use astral_core::support::refresh_task::WAKE_URL;

use super::background_refresh::EARLIEST_BEGIN_SECONDS;
use crate::runtime::shared::{Sendable, Shared};
use crate::runtime::swizzle;

const BACKGROUND_STATE: isize = 2;
const RUNNING: isize = 0;
const CANCELLED: isize = -999;
const EXPECTED_BYTES: i64 = 4096;
const HANDLE_EVENTS_TYPES: &core::ffi::CStr = c"v@:@@@?";

type Completion = DynBlock<dyn Fn()>;

type HandleEvents = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut NSString,
    *mut Completion,
);

static SESSION: OnceLock<(String, Shared<AnyObject>)> = OnceLock::new();
static COMPLETION: Mutex<Option<Sendable<RcBlock<dyn Fn()>>>> = Mutex::new(None);
static REFRESHING: AtomicBool = AtomicBool::new(false);
static ORIGINAL_HANDLE_EVENTS: OnceLock<HandleEvents> = OnceLock::new();

unsafe extern "C" {
    static UIApplicationDidEnterBackgroundNotification: &'static NSString;
    static UIApplicationDidFinishLaunchingNotification: &'static NSString;
}

fn in_background() -> bool {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let state: isize = unsafe { msg_send![&*application, applicationState] };

    state == BACKGROUND_STATE
}

fn tell_system_it_is_done() {
    DispatchQueue::main().exec_async(|| {
        let completion = COMPLETION
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();

        if let Some(completion) = completion {
            completion.into_inner().call(());
        }
    });
}

fn refresh() {
    DispatchQueue::main().exec_async(|| {
        if !in_background() {
            tell_system_it_is_done();
            return;
        }

        schedule();

        if REFRESHING.swap(true, Ordering::AcqRel) {
            return;
        }

        astral_core::app::background::refresh(|| {
            REFRESHING.store(false, Ordering::Release);
            tell_system_it_is_done();
        });
    });
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralBackgroundWake"]
    struct BackgroundWake;

    impl BackgroundWake {
        #[unsafe(method(URLSession:downloadTask:didFinishDownloadingToURL:))]
        fn did_finish_downloading(&self, _session: &AnyObject, _task: &AnyObject, _file: &AnyObject) {}

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn did_complete(&self, _session: &AnyObject, _task: &AnyObject, error: *mut AnyObject) {
            let cancelled = unsafe { error.as_ref() }.is_some_and(|error| {
                let code: isize = unsafe { msg_send![error, code] };
                code == CANCELLED
            });

            if !cancelled {
                refresh();
            }
        }

        #[unsafe(method(URLSessionDidFinishEventsForBackgroundURLSession:))]
        fn did_finish_events(&self, _session: &AnyObject) {
            DispatchQueue::main().exec_async(|| {
                if !REFRESHING.load(Ordering::Acquire) {
                    tell_system_it_is_done();
                }
            });
        }
    }
);

fn wake_task(session: &AnyObject) -> Option<Retained<AnyObject>> {
    let url = NSURL::URLWithString(&NSString::from_str(WAKE_URL))?;
    let task: Retained<AnyObject> = unsafe { msg_send![session, downloadTaskWithURL: &*url] };

    let begin: Retained<AnyObject> =
        unsafe { msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: EARLIEST_BEGIN_SECONDS] };

    unsafe {
        let _: () = msg_send![&*task, setEarliestBeginDate: &*begin];
        let _: () = msg_send![&*task, setCountOfBytesClientExpectsToReceive: EXPECTED_BYTES];
    }

    Some(task)
}

fn schedule() {
    let Some((_, session)) = SESSION.get() else {
        return;
    };

    let handler = RcBlock::new(move |tasks: NonNull<NSArray<AnyObject>>| {
        let waiting = unsafe { tasks.as_ref() }.iter().any(|task| {
            let state: isize = unsafe { msg_send![&*task, state] };
            state == RUNNING
        });

        if waiting {
            return;
        }

        if let Some(task) = wake_task(session.get()) {
            let _: () = unsafe { msg_send![&*task, resume] };
        }
    });

    let _: () = unsafe { msg_send![session.get(), getAllTasksWithCompletionHandler: &*handler] };
}

unsafe extern "C-unwind" fn handle_events(
    delegate: *mut AnyObject,
    selector: Sel,
    application: *mut AnyObject,
    identifier: *mut NSString,
    completion: *mut Completion,
) {
    let ours = unsafe { identifier.as_ref() }.is_some_and(|identifier| {
        SESSION
            .get()
            .is_some_and(|(session, _)| *session == identifier.to_string())
    });

    if ours {
        let completion = unsafe { completion.as_ref() }.map(|block| Sendable(block.copy()));
        *COMPLETION.lock().unwrap_or_else(PoisonError::into_inner) = completion;
        return;
    }

    if let Some(original) = ORIGINAL_HANDLE_EVENTS.get() {
        unsafe { original(delegate, selector, application, identifier, completion) };
    } else if let Some(completion) = unsafe { completion.as_ref() } {
        completion.call(());
    }
}

fn answer_for_the_delegate() {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*application, delegate] };

    let Some(delegate) = delegate else {
        return;
    };

    let class = delegate.class();
    let selector = sel!(application:handleEventsForBackgroundURLSession:completionHandler:);
    let handler: HandleEvents = handle_events;
    let replacement = unsafe { core::mem::transmute::<HandleEvents, Imp>(handler) };

    if let Some(original) = unsafe { swizzle::install(class, selector, replacement) } {
        let _ = ORIGINAL_HANDLE_EVENTS
            .set(unsafe { core::mem::transmute::<Imp, HandleEvents>(original) });
        return;
    }

    let types: *const c_char = HANDLE_EVENTS_TYPES.as_ptr();

    unsafe {
        class_addMethod(
            core::ptr::from_ref::<AnyClass>(class).cast_mut(),
            selector,
            replacement,
            types,
        )
    };
}

pub(super) fn observe(name: &NSString, action: impl Fn() + 'static) {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let nothing: *mut AnyObject = core::ptr::null_mut();
    let handler = RcBlock::new(move |_: NonNull<AnyObject>| action());

    let _: Option<Retained<AnyObject>> = unsafe {
        msg_send![&*center, addObserverForName: name, object: nothing, queue: nothing, usingBlock: &*handler]
    };
}

fn open_session(identifier: &str) -> Retained<AnyObject> {
    let configuration: Retained<AnyObject> = unsafe {
        msg_send![class!(NSURLSessionConfiguration), backgroundSessionConfigurationWithIdentifier: &*NSString::from_str(identifier)]
    };

    let _: () = unsafe { msg_send![&*configuration, setSessionSendsLaunchEvents: true] };

    let delegate: Retained<BackgroundWake> =
        unsafe { msg_send![super(BackgroundWake::alloc().set_ivars(())), init] };

    let nothing: *mut AnyObject = core::ptr::null_mut();

    unsafe {
        msg_send![class!(NSURLSession), sessionWithConfiguration: &*configuration, delegate: &*delegate, delegateQueue: nothing]
    }
}

pub fn install(identifier: &str) {
    let identifier = identifier.to_owned();

    observe(
        unsafe { UIApplicationDidFinishLaunchingNotification },
        move || {
            SESSION.get_or_init(|| (identifier.clone(), Shared(open_session(&identifier))));
            answer_for_the_delegate();
        },
    );
    observe(
        unsafe { UIApplicationDidEnterBackgroundNotification },
        schedule,
    );
}

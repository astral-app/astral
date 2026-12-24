use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use astral_core::app;
use astral_core::app::host::Reply;
use astral_core::support::enums::BackgroundWork;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

use super::main_thread::{background, main_after};
use super::ns;
use crate::host::background_refresh::{continued_task, scheduler_class, shared_scheduler};

const LAUNCH_WAIT: Duration = Duration::from_secs(3);
const FAIL_WHEN_BUSY: isize = 0;
const PROGRESS_UNITS: i64 = 1000;
const NO_BACKGROUND_TASK: usize = 0;

enum Work {
    Waiting,
    Continued(usize),
    Short(usize),
}

static WORK: Mutex<BTreeMap<u64, Work>> = Mutex::new(BTreeMap::new());

fn works() -> MutexGuard<'static, BTreeMap<u64, Work>> {
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn scheduler() -> Option<Retained<AnyObject>> {
    shared_scheduler(scheduler_class()?)
}

fn started(request: u64, kind: BackgroundWork) {
    background(move || app::background_work_started(request, kind));
}

fn expired(request: u64) {
    background(move || {
        app::background_work_stopped(request);
        end(request, false);
    });
}

fn complete(task: usize, success: bool) {
    if let Some(task) = unsafe { Retained::from_raw(task as *mut AnyObject) } {
        let _: () = unsafe { msg_send![&*task, setTaskCompletedWithSuccess: Bool::new(success)] };
    }
}

fn launched(request: u64, task: NonNull<AnyObject>) {
    let Some(task) = (unsafe { Retained::retain(task.as_ptr()) }) else {
        return;
    };

    let handler = RcBlock::new(move || expired(request));
    let _: () = unsafe { msg_send![&*task, setExpirationHandler: &*handler] };
    let progress: Retained<AnyObject> = unsafe { msg_send![&*task, progress] };
    let _: () = unsafe { msg_send![&*progress, setTotalUnitCount: PROGRESS_UNITS] };
    let task = Retained::into_raw(task) as usize;
    let mut works = works();

    match works.get_mut(&request) {
        Some(work @ Work::Waiting) => *work = Work::Continued(task),
        _ => {
            drop(works);
            complete(task, false);
            return;
        }
    }

    drop(works);
    started(request, BackgroundWork::Continued);
}

fn submit(request: u64, title: &str) -> bool {
    let (Some(scheduler), Some(class), Some(identifier)) = (
        scheduler(),
        AnyClass::get(c"BGContinuedProcessingTaskRequest"),
        continued_task(request),
    ) else {
        return false;
    };

    let identifier = ns(&identifier);
    let nothing: *mut AnyObject = core::ptr::null_mut();
    let handler = RcBlock::new(move |task: NonNull<AnyObject>| launched(request, task));

    let registered: Bool = unsafe {
        msg_send![&*scheduler, registerForTaskWithIdentifier: &*identifier, usingQueue: nothing, launchHandler: &*handler]
    };

    if !registered.as_bool() {
        return false;
    }

    let task: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class, alloc], initWithIdentifier: &*identifier, title: &*ns(title), subtitle: &*NSString::new()]
    };

    let _: () = unsafe { msg_send![&*task, setStrategy: FAIL_WHEN_BUSY] };
    let error: *mut *mut AnyObject = core::ptr::null_mut();

    let submitted: Bool =
        unsafe { msg_send![&*scheduler, submitTaskRequest: &*task, error: error] };

    submitted.as_bool()
}

fn application() -> Retained<AnyObject> {
    unsafe { msg_send![class!(UIApplication), sharedApplication] }
}

fn hold_briefly(request: u64, title: &str) {
    let handler = RcBlock::new(move || expired(request));

    let task: usize = unsafe {
        msg_send![&*application(), beginBackgroundTaskWithName: &*ns(title), expirationHandler: &*handler]
    };

    if task == NO_BACKGROUND_TASK {
        works().remove(&request);
        started(request, BackgroundWork::None);
        return;
    }

    works().insert(request, Work::Short(task));
    started(request, BackgroundWork::Short);
}

fn cancel(request: u64) {
    if let (Some(scheduler), Some(identifier)) = (scheduler(), continued_task(request)) {
        let _: () =
            unsafe { msg_send![&*scheduler, cancelTaskRequestWithIdentifier: &*ns(&identifier)] };
    }
}

pub(super) fn start(request: u64, title: &str) -> Reply {
    works().insert(request, Work::Waiting);

    if !submit(request, title) {
        hold_briefly(request, title);
        return Reply::Flag(true);
    }

    let title = title.to_owned();
    main_after(LAUNCH_WAIT, move || {
        let unanswered = {
            let mut works = works();
            let waiting = matches!(works.get(&request), Some(Work::Waiting));

            if waiting {
                works.remove(&request);
            }

            waiting
        };

        if unanswered {
            cancel(request);
            hold_briefly(request, &title);
        }
    });

    Reply::Flag(true)
}

pub(super) fn report(request: u64, title: &str, permille: i64, subtitle: &str) -> Reply {
    let works = works();

    let Some(Work::Continued(task)) = works.get(&request) else {
        return Reply::Flag(works.contains_key(&request));
    };

    let task = *task as *mut AnyObject;
    let progress: Retained<AnyObject> = unsafe { msg_send![task, progress] };
    let _: () = unsafe { msg_send![&*progress, setCompletedUnitCount: permille] };

    if !subtitle.is_empty() {
        let _: () = unsafe { msg_send![task, updateTitle: &*ns(title), subtitle: &*ns(subtitle)] };
    }

    Reply::Flag(true)
}

pub(super) fn end(request: u64, success: bool) -> Reply {
    let work = works().remove(&request);

    match work {
        Some(Work::Waiting) => cancel(request),
        Some(Work::Continued(task)) => complete(task, success),
        Some(Work::Short(task)) => {
            let _: () = unsafe { msg_send![&*application(), endBackgroundTask: task] };
        }
        None => return Reply::Flag(false),
    }

    Reply::Flag(true)
}

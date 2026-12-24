use std::ptr::NonNull;
use std::sync::OnceLock;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSString};

use astral_core::support::refresh_task::{self, RefreshTask};

use crate::launch::environment_report::in_live_container;

const PERMITTED_IDENTIFIERS: &str = "BGTaskSchedulerPermittedIdentifiers";
pub const EARLIEST_BEGIN_SECONDS: f64 = 4.0 * 60.0 * 60.0;

unsafe extern "C" {
    static UIApplicationDidEnterBackgroundNotification: &'static NSString;
}

pub fn scheduler_class() -> Option<&'static AnyClass> {
    unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/BackgroundTasks.framework/BackgroundTasks".as_ptr(),
            libc::RTLD_LAZY,
        )
    };

    AnyClass::get(c"BGTaskScheduler")
}

fn permitted_tasks() -> Vec<String> {
    let identifiers: Option<Retained<NSArray<NSString>>> = unsafe {
        msg_send![&*NSBundle::mainBundle(), objectForInfoDictionaryKey: &*NSString::from_str(PERMITTED_IDENTIFIERS)]
    };

    identifiers
        .iter()
        .flat_map(|identifiers| identifiers.iter())
        .map(|identifier| identifier.to_string())
        .collect()
}

fn bundle_id() -> String {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|identifier| identifier.to_string())
        .unwrap_or_default()
}

fn refresh_task() -> &'static RefreshTask {
    static TASK: OnceLock<RefreshTask> = OnceLock::new();

    TASK.get_or_init(|| refresh_task::find(&permitted_tasks(), &bundle_id(), in_live_container()))
}

pub fn continued_task(request: u64) -> Option<String> {
    refresh_task::continued(
        &permitted_tasks(),
        &bundle_id(),
        in_live_container(),
        request,
    )
}

fn task_identifier() -> Option<Retained<NSString>> {
    match refresh_task() {
        RefreshTask::Ready(identifier) => Some(NSString::from_str(identifier)),
        RefreshTask::Undeclared | RefreshTask::Unreachable => None,
    }
}

fn wake_session() -> Option<String> {
    refresh_task::wake_session(refresh_task(), &bundle_id(), in_live_container())
}

pub fn unreachable() -> bool {
    *refresh_task() == RefreshTask::Unreachable && wake_session().is_none()
}

pub fn woken_by_download() -> bool {
    wake_session().is_some()
}

pub fn shared_scheduler(class: &AnyClass) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![class, sharedScheduler] }
}

fn schedule(class: &AnyClass) {
    let (Some(scheduler), Some(request_class), Some(identifier)) = (
        shared_scheduler(class),
        AnyClass::get(c"BGAppRefreshTaskRequest"),
        task_identifier(),
    ) else {
        return;
    };

    let request: Retained<AnyObject> =
        unsafe { msg_send![msg_send![request_class, alloc], initWithIdentifier: &*identifier] };

    let begin: Retained<AnyObject> =
        unsafe { msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: EARLIEST_BEGIN_SECONDS] };

    let _: () = unsafe { msg_send![&*request, setEarliestBeginDate: &*begin] };
    let error: *mut *mut AnyObject = core::ptr::null_mut();
    let _: Bool = unsafe { msg_send![&*scheduler, submitTaskRequest: &*request, error: error] };
}

fn run(class: &'static AnyClass, task: NonNull<AnyObject>) {
    schedule(class);

    let Some(task) = (unsafe { Retained::retain(task.as_ptr()) }) else {
        return;
    };

    let task = Retained::into_raw(task) as usize;
    let completed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    let complete = move || {
        if completed.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }

        let Some(task) = (unsafe { Retained::from_raw(task as *mut AnyObject) }) else {
            return;
        };

        let _: () = unsafe { msg_send![&*task, setTaskCompletedWithSuccess: Bool::YES] };
    };

    let expired = RcBlock::new(complete.clone());
    let _: () = unsafe { msg_send![task as *mut AnyObject, setExpirationHandler: &*expired] };
    astral_core::app::background::refresh(complete);
}

fn launch_now() -> bool {
    let Some(class) = scheduler_class() else {
        return false;
    };

    let Some(scheduler) = shared_scheduler(class) else {
        return false;
    };

    let selector = objc2::sel!(_simulateLaunchForTaskWithIdentifier:);
    let responds: Bool = unsafe { msg_send![&*scheduler, respondsToSelector: selector] };

    if !responds.as_bool() {
        return false;
    }

    let Some(identifier) = task_identifier() else {
        return false;
    };

    schedule(class);

    let _: () =
        unsafe { msg_send![&*scheduler, _simulateLaunchForTaskWithIdentifier: &*identifier] };

    true
}

fn observe_backgrounding(class: &'static AnyClass) {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let nothing: *mut AnyObject = core::ptr::null_mut();
    let handler = RcBlock::new(move |_: NonNull<AnyObject>| schedule(class));

    let _: Option<Retained<AnyObject>> = unsafe {
        msg_send![&*center, addObserverForName: UIApplicationDidEnterBackgroundNotification, object: nothing, queue: nothing, usingBlock: &*handler]
    };
}

pub fn install() {
    if let Some(session) = wake_session() {
        crate::host::background_wake::install(&session);
        return;
    }

    let Some(identifier) = task_identifier() else {
        return;
    };

    let Some(class) = scheduler_class() else {
        return;
    };

    let Some(scheduler) = shared_scheduler(class) else {
        return;
    };

    let nothing: *mut AnyObject = core::ptr::null_mut();
    let handler = RcBlock::new(move |task: NonNull<AnyObject>| run(class, task));

    let _: Bool = unsafe {
        msg_send![&*scheduler, registerForTaskWithIdentifier: &*identifier, usingQueue: nothing, launchHandler: &*handler]
    };

    observe_backgrounding(class);
    astral_core::app::background::set_platform_launch(launch_now);
}

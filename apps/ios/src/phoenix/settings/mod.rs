use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_void};
use core::time::Duration;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

use astral_core::app;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::sel;
use objc2_core_foundation::{CGFloat, CGPoint};
use objc2_foundation::NSString;
use serde_json::{Map, Value};

use crate::runtime::shared::Shared;

pub use delivery::{
    astral_phoenix_deliver, astral_phoenix_lock_wire, astral_phoenix_refresh_decorations,
    astral_phoenix_send_updates, astral_phoenix_unlock_wire,
};

use identifier_hooks::{hook_should_receive, hook_view, set_identifier};
use overlays::overlay_did_move_to_window;
pub use rewrite::{plugins_ready, wake_tweens};
use route::start_phoenix_route;
pub use route::{on_route_change, route, start_route_when_loaded};
use sheet_inputs::observe_sheet_inputs;
use targets::{SettingsTarget, SliderTarget, target};
pub use timings::{record_moment, timings};

mod capture;
mod delivery;
mod identifier_hooks;
mod overlays;
mod rewrite;
mod route;
mod sheet_inputs;
mod targets;
mod timings;
mod view_routing;
mod wire_hooks;

const PHOENIX_FRAMEWORK: &str = "/PhoenixFatClient.framework/PhoenixFatClient";
const EDGE_SWIPE_DISTANCE: CGFloat = 60.0;
const LEFT_EDGE: usize = 1 << 1;
const NO_ANSWER: isize = -1;
const HOST_CALL_SLOT: usize = 3;
const HOST_VTABLE_WORDS: usize = 16;
const MAX_CAPTURED: usize = 400;
const MAX_REWRITE_FAILURES: u32 = 3;
const PROPERTY_CAPACITY: usize = 2048;
const PROPERTY_STORAGE: usize = 65_536;
const VTABLE_ATTEMPTS: usize = 20;
const HOST_CALL_ATTEMPTS: usize = 550;
const FAST_ATTEMPTS: usize = 250;
const TWEEN_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const SOON: Duration = Duration::from_millis(100);
const LATER: Duration = Duration::from_secs(1);
const PLUGIN_WAIT: Duration = Duration::from_millis(300);
const VTABLE_RETRY: Duration = Duration::from_millis(100);
const FAST_RETRY: Duration = Duration::from_millis(2);
const SLOW_RETRY: Duration = Duration::from_millis(100);
const OVERLAY_GONE_DELAY: Duration = Duration::from_millis(500);
const GESTURE_BEGAN: isize = 1;
const GESTURE_ENDED: isize = 3;
const TOUCH_UP_INSIDE_OR_OUTSIDE: usize = (1 << 6) | (1 << 7);
const RETAIN_NONATOMIC: usize = 1;
const COPY_NONATOMIC: usize = 3;
const ROUTE_DEPTH: usize = 5;
const SHEET_INPUT_DEPTH: usize = 4;
const HIERARCHY_DEPTH: usize = 4;
const LOAD_COMMAND_SEGMENT_64: u32 = 0x19;
const MACH_HEADER_64_SIZE: usize = 32;
const TOAST_PREFIX: &str = "astral.toast.";
const OVERLAY_PREFIX: &str = "astral.overlay.";
const SHEET_INPUT_PREFIX: &str = "astral.input.";
const SEARCH_INPUT_PREFIX: &str = "astral.search.";

const EXPRESSION_PREFIXES: [&str; 3] =
    ["expression.sticker:", "expression.gif:", "message.sticker:"];

const SHOULD_RECEIVE_ENCODING: &CStr = c"B32@0:8@16@24";
const COMMIT: &str = env!("ASTRAL_COMMIT");

type HostCall = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut c_void) -> bool;
type HostVtableCall = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> HostAnswer;

type GuestDispatch =
    unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut c_void) -> *mut c_void;

type SetIdentifier = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSString);
type DidMoveToWindow = unsafe extern "C-unwind" fn(*mut AnyObject, Sel);

type ShouldReceive =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject) -> Bool;

type HitTest =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, CGPoint, *mut AnyObject) -> *mut AnyObject;

#[repr(C)]
struct HostAnswer {
    capacity: isize,
    bytes: *mut u8,
    length: usize,
}

unsafe extern "C" {
    static UITextFieldTextDidChangeNotification: &'static NSString;
    static UITextViewTextDidChangeNotification: &'static NSString;
    fn NSLog(format: &NSString, ...);
    fn _dyld_register_func_for_add_image(callback: extern "C" fn(*const c_void, isize));
    fn objc_setAssociatedObject(
        object: *mut AnyObject,
        key: *const c_void,
        value: *mut AnyObject,
        policy: usize,
    );
    fn objc_getAssociatedObject(object: *const AnyObject, key: *const c_void) -> *mut AnyObject;
    fn class_getMethodImplementation(class: *const AnyClass, selector: Sel) -> Option<Imp>;
    fn method_getTypeEncoding(method: *const c_void) -> *const c_char;
    fn class_getInstanceMethod(class: *const AnyClass, selector: Sel) -> *const c_void;
}

struct WireLock(UnsafeCell<libc::pthread_mutex_t>);

unsafe impl Sync for WireLock {}

impl WireLock {
    fn lock(&self) {
        unsafe { libc::pthread_mutex_lock(self.0.get()) };
    }

    fn unlock(&self) {
        unsafe { libc::pthread_mutex_unlock(self.0.get()) };
    }

    fn held<T>(&self, work: impl FnOnce() -> T) -> T {
        self.lock();
        let result = work();
        self.unlock();

        result
    }
}

static LOCK: WireLock = WireLock(UnsafeCell::new(libc::PTHREAD_MUTEX_INITIALIZER));
static HOST_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static HOST_CONTEXT: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static HOST_VTABLE_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static GUEST_DISPATCH_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static HOST_CALLBACKS: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static QUEUE: OnceLock<DispatchRetained<DispatchQueue>> = OnceLock::new();
static NAVIGATOR_QUEUE: OnceLock<DispatchRetained<DispatchQueue>> = OnceLock::new();
static INSTALLED: AtomicBool = AtomicBool::new(false);
static GUEST_TAP: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
static TARGET: OnceLock<Shared<SettingsTarget>> = OnceLock::new();
static SLIDER_TARGET: OnceLock<Shared<SliderTarget>> = OnceLock::new();
static ORIGINAL_SET_IDENTIFIER: OnceLock<SetIdentifier> = OnceLock::new();
static ORIGINAL_SHOULD_RECEIVE: OnceLock<ShouldReceive> = OnceLock::new();
static ORIGINAL_DID_MOVE_TO_WINDOW: OnceLock<DidMoveToWindow> = OnceLock::new();
static ORIGINAL_WINDOW_HIT_TEST: OnceLock<HitTest> = OnceLock::new();
static CAPTURE: OnceLock<(String, DispatchRetained<DispatchQueue>)> = OnceLock::new();
static CAPTURED: AtomicUsize = AtomicUsize::new(0);
static ROUTE: Mutex<String> = Mutex::new(String::new());
static TIMINGS: Mutex<Option<Map<String, Value>>> = Mutex::new(None);
static ROUTE_CHANGED: OnceLock<fn()> = OnceLock::new();
static ROUTE_STARTED: OnceLock<fn()> = OnceLock::new();
static ROUTE_REFUSAL: OnceLock<Option<String>> = OnceLock::new();
static FIRST_FRAME_RECORDED: AtomicBool = AtomicBool::new(false);
static REWRITE_DISABLED: AtomicBool = AtomicBool::new(false);
static RETRY_SCHEDULED: AtomicBool = AtomicBool::new(false);
static TWEEN_SCHEDULED: AtomicBool = AtomicBool::new(false);
static PLUGIN_WAIT_OVER: AtomicBool = AtomicBool::new(false);
static PLUGINS_READY: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
static ROUTED_KEY: u8 = 1;
static EXPRESSION_TAP_KEY: u8 = 2;
static FALLBACK_TAP_KEY: u8 = 3;
static SLIDER_KEY: u8 = 4;
static EDGE_SWIPE_KEY: u8 = 5;
static LONG_PRESS_KEY: u8 = 6;

fn key(marker: &'static u8) -> *const c_void {
    core::ptr::from_ref(marker).cast()
}

fn associated(object: &AnyObject, marker: &'static u8) -> Option<Retained<AnyObject>> {
    unsafe { Retained::retain(objc_getAssociatedObject(object, key(marker))) }
}

fn associate(object: &AnyObject, marker: &'static u8, value: &AnyObject, policy: usize) {
    unsafe {
        objc_setAssociatedObject(
            core::ptr::from_ref(object).cast_mut(),
            key(marker),
            core::ptr::from_ref(value).cast_mut(),
            policy,
        );
    };
}

fn log(line: &str) {
    unsafe { NSLog(&NSString::from_str("astral %@"), &*NSString::from_str(line)) };
    app::developer_log(line);
}

fn state_path(name: &str) -> String {
    format!("{}/{name}", crate::launch::bootstrap::state_directory())
}

fn hooks_path() -> std::path::PathBuf {
    std::path::PathBuf::from(state_path("hooks.toml"))
}

fn phoenix_uuid() -> String {
    let header = crate::phoenix::image::astral_phoenix_image();

    if header.is_null() {
        return String::new();
    }

    crate::phoenix::image::image_uuid(header)
}

pub fn install() -> Option<String> {
    if INSTALLED.load(Ordering::SeqCst) {
        return None;
    }

    if let Some(refusal) = start_phoenix_route() {
        return Some(refusal);
    }

    let _ = GUEST_TAP.set(AnyClass::get(c"LibdiscordHost.GuestTapRecognizer"));
    INSTALLED.store(true, Ordering::SeqCst);
    let _ = NAVIGATOR_QUEUE.set(DispatchQueue::new("app.astral.settings-navigator", None));
    target();
    let _ = QUEUE.set(DispatchQueue::new("app.astral.phoenix-settings", None));
    hook_should_receive();
    let identifier = unsafe { core::mem::transmute::<SetIdentifier, Imp>(set_identifier) };

    if let Some(original) = hook_view(sel!(setAccessibilityIdentifier:), identifier) {
        let _ = ORIGINAL_SET_IDENTIFIER
            .set(unsafe { core::mem::transmute::<Imp, SetIdentifier>(original) });
    }

    let moved = unsafe { core::mem::transmute::<DidMoveToWindow, Imp>(overlay_did_move_to_window) };

    if let Some(original) = hook_view(sel!(didMoveToWindow), moved) {
        let _ = ORIGINAL_DID_MOVE_TO_WINDOW
            .set(unsafe { core::mem::transmute::<Imp, DidMoveToWindow>(original) });
    }

    observe_sheet_inputs();

    None
}

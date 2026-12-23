use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use std::collections::HashMap;

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSRange, NSString};
use objc2_ui_kit::{UIResponder, UIViewController};
use serde_json::Value;

use crate::runtime::core_graphics::CGImage;
use crate::runtime::shared::Sendable;

pub use presentation::{astral_close_sheet, astral_open_sheet, astral_update_sheet};

mod actions;
mod blocks;
mod images;
mod inputs;
mod items;
mod layout;
mod palette;
mod presentation;
mod spec;
mod text;
mod video;
mod views;

const INSET: CGFloat = 16.0;
const FILL_MINIMUM_HEIGHT: CGFloat = 140.0;
const CORNER_RADIUS: CGFloat = 8.0;
const MAXIMUM_INPUT: usize = 4000;
const COMPACT_PLACEHOLDER_HEIGHT: CGFloat = 320.0;
const LARGE_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAXIMUM_FRAMES: usize = 100;
const MINIMUM_FRAME_DELAY: f64 = 0.02;
const HORIZONTAL: isize = 0;
const VERTICAL: isize = 1;
const ALIGN_FILL: isize = 0;
const ALIGN_TOP: isize = 1;
const ALIGN_CENTER: isize = 3;
const FILL_EQUALLY: isize = 1;
const TEXT_CENTER: isize = 1;
const TEXT_RIGHT: isize = 2;
const TEXT_NATURAL: isize = 4;
const ASPECT_FIT: isize = 1;
const ASPECT_FILL: isize = 2;
const CONTENT_CENTER: isize = 4;
const DISMISS_INTERACTIVE: isize = 2;
const SYMBOL_SEMIBOLD: isize = 6;
const PAGE_SHEET: isize = 1;
const LIGHT_STYLE: isize = 1;
const GESTURE_BEGAN: isize = 1;
const UNDERLINE_SINGLE: isize = 1;
const TRAIT_ITALIC: u32 = 1;
const TRAIT_BOLD: u32 = 1 << 1;
const CORNER_FIXED: isize = -1;
const CORNER_CAPSULE: isize = 4;
const TOUCH_UP_INSIDE: usize = 1 << 6;
const PRIORITY_LOW: f32 = 250.0;
const PRIORITY_REQUIRED: f32 = 1000.0;
const PRIORITY_LOWEST: f32 = 1.0;
const RETAIN_NONATOMIC: usize = 1;
const LONG_PRESS_DURATION: f64 = 0.35;

const SYMBOLS: [(&str, &str); 13] = [
    ("thumbs_up", "hand.thumbsup.fill"),
    ("thumbs_down", "hand.thumbsdown.fill"),
    ("star", "star.fill"),
    ("star_outline", "star"),
    ("voice_normal", "speaker.wave.2.fill"),
    ("chevron_right", "chevron.right"),
    ("flag", "flag.fill"),
    ("deny", "nosign"),
    ("trash", "trash.fill"),
    ("info", "info.circle.fill"),
    ("link", "link"),
    ("file", "doc.fill"),
    ("warning", "exclamationmark.triangle.fill"),
];

unsafe extern "C" {
    static NSFontAttributeName: &'static NSString;
    static NSForegroundColorAttributeName: &'static NSString;
    static NSBackgroundColorAttributeName: &'static NSString;
    static NSUnderlineStyleAttributeName: &'static NSString;
    static NSStrikethroughStyleAttributeName: &'static NSString;
    static UITextViewTextDidChangeNotification: &'static NSString;
    static AVPlayerItemDidPlayToEndTimeNotification: &'static NSString;
    static AVLayerVideoGravityResizeAspect: &'static NSString;
    static kCGImagePropertyGIFDictionary: &'static NSString;
    static kCGImagePropertyGIFUnclampedDelayTime: &'static NSString;
    static kCGImagePropertyGIFDelayTime: &'static NSString;
    fn CGImageSourceCreateWithData(
        data: *const AnyObject,
        options: *const AnyObject,
    ) -> *mut c_void;
    fn CGImageSourceGetCount(source: *const c_void) -> usize;
    fn CGImageSourceCreateImageAtIndex(
        source: *const c_void,
        index: usize,
        options: *const AnyObject,
    ) -> *mut CGImage;
    fn CGImageSourceCopyPropertiesAtIndex(
        source: *const c_void,
        index: usize,
        options: *const AnyObject,
    ) -> *mut AnyObject;
    fn CGImageRelease(image: *mut CGImage);
    fn CFRelease(object: *const c_void);
    fn objc_setAssociatedObject(
        object: *mut AnyObject,
        key: *const c_void,
        value: *mut AnyObject,
        policy: usize,
    );
    fn objc_getAssociatedObject(object: *const AnyObject, key: *const c_void) -> *mut AnyObject;
}

static BASE_FONT_KEY: u8 = 0;

thread_local! {
    static SHEETS: RefCell<HashMap<u64, Retained<PluginSheet>>> = RefCell::new(HashMap::new());
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

fn pointer(object: &AnyObject) -> usize {
    core::ptr::from_ref(object) as usize
}

fn on_main(work: impl FnOnce() + 'static) {
    let work = Sendable(work);
    DispatchQueue::main().exec_async(move || (work.into_inner())());
}

struct Views {
    title: Retained<AnyObject>,
    subtitle: Retained<AnyObject>,
    stack: Retained<AnyObject>,
    header_stack: Retained<AnyObject>,
    header_gap: Retained<AnyObject>,
    footer_stack: Retained<AnyObject>,
    footer_gap: Retained<AnyObject>,
    fill_height: Retained<AnyObject>,
    scroll: Retained<AnyObject>,
}

struct SheetState {
    sheet: u64,
    spec: RefCell<Value>,
    views: RefCell<Option<Views>>,
    actions: RefCell<HashMap<usize, String>>,
    long_actions: RefCell<HashMap<usize, String>>,
    inputs: RefCell<HashMap<usize, Retained<AnyObject>>>,
    keyed_inputs: RefCell<HashMap<String, Retained<AnyObject>>>,
    item_labels: RefCell<Vec<Retained<AnyObject>>>,
    rendered_shape: RefCell<Option<Value>>,
    kept_texts: RefCell<Option<HashMap<String, String>>>,
    observers: RefCell<Vec<Retained<AnyObject>>>,
    finished: Cell<bool>,
    compact_height: Cell<CGFloat>,
    resizing: Cell<bool>,
}

impl SheetState {
    fn new(sheet: u64, spec: Value) -> Self {
        Self {
            sheet,
            spec: RefCell::new(spec),
            views: RefCell::new(None),
            actions: RefCell::default(),
            long_actions: RefCell::default(),
            inputs: RefCell::default(),
            keyed_inputs: RefCell::default(),
            item_labels: RefCell::default(),
            rendered_shape: RefCell::new(None),
            kept_texts: RefCell::new(None),
            observers: RefCell::default(),
            finished: Cell::new(false),
            compact_height: Cell::new(0.0),
            resizing: Cell::new(false),
        }
    }
}

fn remove_observers(observers: Vec<Retained<AnyObject>>) {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    for observer in observers {
        let _: () = unsafe { msg_send![&*center, removeObserver: &*observer] };
    }
}

impl Drop for SheetState {
    fn drop(&mut self) {
        remove_observers(self.observers.take());
    }
}

define_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[name = "AstralPluginSheet"]
    #[thread_kind = MainThreadOnly]
    #[ivars = SheetState]
    struct PluginSheet;

    impl PluginSheet {
        #[unsafe(method(viewDidLoad))]
        fn view_did_load(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidLoad] };
            self.build();
            self.render();
        }

        #[unsafe(method(viewDidLayoutSubviews))]
        fn view_did_layout_subviews(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidLayoutSubviews] };
            self.fit_compact();
        }

        #[unsafe(method(viewDidDisappear:))]
        fn view_did_disappear(&self, animated: bool) {
            let _: () = unsafe { msg_send![super(self), viewDidDisappear: animated] };
            let dismissed: bool = unsafe { msg_send![self, isBeingDismissed] };
            let presenter: Option<Retained<AnyObject>> = unsafe { msg_send![self, presentingViewController] };
            if dismissed || presenter.is_none() {
                self.finish();
            }
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn presentation_did_dismiss(&self, _presentation: &AnyObject) {
            self.finish();
        }

        #[unsafe(method(tapped:))]
        fn tapped(&self, recognizer: &AnyObject) {
            self.send_for(&self.ivars().actions, recognizer);
        }

        #[unsafe(method(held:))]
        fn held(&self, recognizer: &AnyObject) {
            let state: isize = unsafe { msg_send![recognizer, state] };
            if state == GESTURE_BEGAN {
                self.send_for(&self.ivars().long_actions, recognizer);
            }
        }

        #[unsafe(method(pressed:))]
        fn pressed(&self, button: &AnyObject) {
            let action = self.ivars().actions.borrow().get(&pointer(button)).cloned().unwrap_or_default();
            self.send(&action, "");
        }

        #[unsafe(method(submitted:))]
        fn submitted(&self, button: &AnyObject) {
            self.submit(button);
        }

        #[unsafe(method(textView:shouldChangeTextInRange:replacementText:))]
        fn should_change(&self, text_view: &AnyObject, range: NSRange, text: &NSString) -> bool {
            let current: Option<Retained<NSString>> = unsafe { msg_send![text_view, text] };
            let current = current.map_or(0, |current| current.length());
            current.saturating_sub(range.length) + text.length() <= MAXIMUM_INPUT
        }
    }
);

impl PluginSheet {
    fn create(sheet: u64, spec: Value, marker: MainThreadMarker) -> Retained<Self> {
        let controller = Self::alloc(marker).set_ivars(SheetState::new(sheet, spec));

        unsafe { msg_send![super(controller), init] }
    }

    fn marker(&self) -> MainThreadMarker {
        MainThreadMarker::from(self)
    }

    fn spec(&self) -> Value {
        self.ivars().spec.borrow().clone()
    }

    fn view_of(&self) -> Retained<AnyObject> {
        unsafe { msg_send![self, view] }
    }
}

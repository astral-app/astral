use core::cell::RefCell;
use core::ffi::c_void;
use core::time::Duration;
use std::collections::HashSet;
use std::sync::{Once, OnceLock};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGPoint};
use objc2_foundation::{NSArray, NSCache, NSHashTable, NSRange, NSString};

use crate::runtime::core_graphics::CGImage;
use crate::runtime::shared::Sendable;
use crate::runtime::swizzle::{self, Kind};

use glyphs::draw_glyphs;
use painting::{paint, paint_storage, track, tracked};

mod glyphs;
mod images;
mod painting;

const OVERLAY_TAG: isize = 0x5545_4D4A;
const MAX_EMOJI: usize = 64;
const MAX_FRAMES: usize = 120;
const OVERLAY_PIXELS: f64 = 96.0;
const MINIMUM_DELAY: f64 = 0.01;
const DEFAULT_DELAY: f64 = 0.05;
const DEFAULT_LINE_HEIGHT: CGFloat = 20.0;
const FIRST_EMOJI_UNIT: u16 = 0x2000;
const SHOWN_ATTEMPTS: u32 = 20;
const RETRY_DELAY: Duration = Duration::from_millis(500);
const SEARCH_DEPTH: usize = 40;
const COMPOSED_SEQUENCES: usize = 2;
const EDITED_CHARACTERS: usize = 2;
const CACHES_DIRECTORY: usize = 13;
const USER_DOMAIN: usize = 1;
const HTTP_OK: isize = 200;
const ORIENTATION_UP: isize = 0;
const COPY_NONATOMIC: usize = 3;

static HIDDEN_RANGES_KEY: u8 = 0;

type DrawGlyphs = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, NSRange, CGPoint);
type DidMoveToWindow = unsafe extern "C-unwind" fn(*mut AnyObject, Sel);

unsafe extern "C" {
    static kCGImagePropertyWebPDictionary: &'static NSString;
    static kCGImagePropertyGIFDictionary: &'static NSString;
    static kCGImagePropertyWebPUnclampedDelayTime: &'static NSString;
    static kCGImagePropertyWebPDelayTime: &'static NSString;
    static kCGImagePropertyGIFUnclampedDelayTime: &'static NSString;
    static kCGImagePropertyGIFDelayTime: &'static NSString;
    static kCGImageSourceCreateThumbnailFromImageAlways: &'static NSString;
    static kCGImageSourceThumbnailMaxPixelSize: &'static NSString;
    static kCGImageSourceCreateThumbnailWithTransform: &'static NSString;
    static NSTextStorageDidProcessEditingNotification: &'static NSString;
    static UITextViewTextDidChangeNotification: &'static NSString;
    fn CGImageSourceCreateWithData(
        data: *const AnyObject,
        options: *const AnyObject,
    ) -> *mut c_void;
    fn CGImageSourceGetCount(source: *const c_void) -> usize;
    fn CGImageSourceCreateThumbnailAtIndex(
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
    fn NSSearchPathForDirectoriesInDomains(
        directory: usize,
        domains: usize,
        expand: bool,
    ) -> *mut NSArray<NSString>;
    fn objc_setAssociatedObject(
        object: *mut AnyObject,
        key: *const c_void,
        value: *mut AnyObject,
        policy: usize,
    );
    fn objc_getAssociatedObject(object: *const AnyObject, key: *const c_void) -> *mut AnyObject;
}

static ORIGINAL_DRAW_GLYPHS: OnceLock<DrawGlyphs> = OnceLock::new();
static ORIGINAL_DID_MOVE: OnceLock<DidMoveToWindow> = OnceLock::new();

thread_local! {
    static IMAGES: RefCell<Option<Retained<NSCache<NSString, AnyObject>>>> = const { RefCell::new(None) };
    static LOADING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static BROKEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static TEXT_VIEWS: RefCell<Option<Retained<NSHashTable<AnyObject>>>> = const { RefCell::new(None) };
}

fn hidden_key() -> *const c_void {
    core::ptr::from_ref(&HIDDEN_RANGES_KEY).cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralRepaintEmojiComposers() {
    for text_view in tracked() {
        paint(&text_view);
    }
}

unsafe extern "C-unwind" fn did_move_to_window(view: *mut AnyObject, selector: Sel) {
    if let Some(original) = ORIGINAL_DID_MOVE.get() {
        unsafe { original(view, selector) };
    }

    let Some(text_view) = (unsafe { view.as_ref() }) else {
        return;
    };

    let window: Option<Retained<AnyObject>> = unsafe { msg_send![text_view, window] };
    let text: Option<Retained<NSString>> = unsafe { msg_send![text_view, text] };

    if window.is_none() || text.is_none_or(|text| text.length() == 0) {
        return;
    }

    track(text_view);
    let target = Sendable(Weak::from_retained(&text_view.retain()));
    DispatchQueue::main().exec_async(move || {
        if let Some(text_view) = target.into_inner().load() {
            paint(&text_view);
        }
    });
}

fn hook_glyph_drawing() {
    let replacement = unsafe { core::mem::transmute::<DrawGlyphs, Imp>(draw_glyphs) };
    let selector = sel!(drawGlyphsForGlyphRange:atPoint:);

    if let Some(previous) = unsafe {
        swizzle::replace(
            class!(NSLayoutManager),
            &Kind::Instance,
            selector,
            replacement,
        )
    } {
        let _ =
            ORIGINAL_DRAW_GLYPHS.set(unsafe { core::mem::transmute::<Imp, DrawGlyphs>(previous) });
    }
}

fn hook_window_moves() {
    let replacement = unsafe { core::mem::transmute::<DidMoveToWindow, Imp>(did_move_to_window) };
    let selector = sel!(didMoveToWindow);

    if let Some(previous) = unsafe { swizzle::install(class!(UITextView), selector, replacement) } {
        let _ = ORIGINAL_DID_MOVE
            .set(unsafe { core::mem::transmute::<Imp, DidMoveToWindow>(previous) });
    }
}

fn observe(
    name: &NSString,
    queue: Option<&AnyObject>,
    handler: &block2::DynBlock<dyn Fn(core::ptr::NonNull<AnyObject>)>,
) {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };

    let nothing: *const AnyObject = core::ptr::null();

    let _: Retained<AnyObject> = unsafe {
        msg_send![&*center, addObserverForName: name, object: nothing, queue: queue, usingBlock: handler]
    };
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralInstallEmojiComposer() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        hook_window_moves();
        hook_glyph_drawing();
        IMAGES.set(Some(unsafe { NSCache::new() }));
        TEXT_VIEWS.set(Some(NSHashTable::weakObjectsHashTable()));
        let edited = RcBlock::new(|notification: core::ptr::NonNull<AnyObject>| {
            let storage: Option<Retained<AnyObject>> =
                unsafe { msg_send![notification.as_ref(), object] };

            let Some(storage) = storage.filter(|storage| unsafe {
                msg_send![&**storage, isKindOfClass: class!(NSTextStorage)]
            }) else {
                return;
            };

            let mask: usize = unsafe { msg_send![&*storage, editedMask] };

            if mask & EDITED_CHARACTERS != 0 {
                paint_storage(Weak::from_retained(&storage), SHOWN_ATTEMPTS);
            }
        });
        observe(
            unsafe { NSTextStorageDidProcessEditingNotification },
            None,
            &edited,
        );
        let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
        let changed = RcBlock::new(|notification: core::ptr::NonNull<AnyObject>| {
            let text_view: Option<Retained<AnyObject>> =
                unsafe { msg_send![notification.as_ref(), object] };

            let Some(text_view) = text_view
                .filter(|view| unsafe { msg_send![&**view, isKindOfClass: class!(UITextView)] })
            else {
                return;
            };

            track(&text_view);
            paint(&text_view);
        });
        observe(
            unsafe { UITextViewTextDidChangeNotification },
            Some(&main),
            &changed,
        );
    });
}

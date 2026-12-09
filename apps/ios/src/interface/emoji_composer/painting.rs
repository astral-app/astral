use core::cell::RefCell;
use core::time::Duration;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool};
use objc2::{Message, class, msg_send};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSRange, NSString};
use objc2_ui_kit::UIEdgeInsets;

use crate::runtime::shared::Sendable;

use super::glyphs::{hidden_ranges, remove_overlays};
use super::images::{codepoints, image_for};

use super::{
    COMPOSED_SEQUENCES, COPY_NONATOMIC, DEFAULT_LINE_HEIGHT, FIRST_EMOJI_UNIT, MAX_EMOJI,
    OVERLAY_TAG, RETRY_DELAY, SEARCH_DEPTH, SHOWN_ATTEMPTS, TEXT_VIEWS, hidden_key,
    objc_setAssociatedObject,
};

fn hide_ranges(text_view: &AnyObject, mut ranges: Vec<NSRange>) {
    let layout: Retained<AnyObject> = unsafe { msg_send![text_view, layoutManager] };

    if hidden_ranges(&*layout).is_empty() && ranges.is_empty() {
        return;
    }

    ranges.sort_by_key(|range| range.location);
    let values: Vec<Retained<AnyObject>> = ranges
        .iter()
        .map(|range| unsafe { msg_send![class!(NSValue), valueWithRange: *range] })
        .collect();
    let list = (!values.is_empty()).then(|| NSArray::from_retained_slice(&values));
    let pointer = list.as_ref().map_or(core::ptr::null_mut(), |list| {
        Retained::as_ptr(list).cast_mut().cast()
    });

    unsafe {
        objc_setAssociatedObject(
            Retained::as_ptr(&layout).cast_mut(),
            hidden_key(),
            pointer,
            COPY_NONATOMIC,
        )
    };

    let storage: Retained<AnyObject> = unsafe { msg_send![text_view, textStorage] };
    let length: usize = unsafe { msg_send![&*storage, length] };

    let _: () =
        unsafe { msg_send![&*layout, invalidateDisplayForCharacterRange: NSRange::new(0, length)] };
}

fn overlay_frame(text_view: &AnyObject, characters: NSRange, side: CGFloat) -> Option<CGRect> {
    let layout: Retained<AnyObject> = unsafe { msg_send![text_view, layoutManager] };
    let container: Retained<AnyObject> = unsafe { msg_send![text_view, textContainer] };
    let _: () = unsafe { msg_send![&*layout, ensureLayoutForTextContainer: &*container] };
    let nothing: *mut NSRange = core::ptr::null_mut();

    let glyphs: NSRange = unsafe {
        msg_send![&*layout, glyphRangeForCharacterRange: characters, actualCharacterRange: nothing]
    };

    if glyphs.length == 0 {
        return None;
    }

    let line: CGRect = unsafe {
        msg_send![&*layout, lineFragmentUsedRectForGlyphAtIndex: glyphs.location, effectiveRange: nothing]
    };

    let at: CGRect = unsafe {
        msg_send![&*layout, boundingRectForGlyphRange: glyphs, inTextContainer: &*container]
    };

    let inset: UIEdgeInsets = unsafe { msg_send![text_view, textContainerInset] };

    if line.size.height <= 0.0 || at.size.width <= 0.0 {
        return None;
    }

    let size = side.min(at.size.width.max(side * 0.8));

    Some(CGRect::new(
        CGPoint::new(
            at.origin.x + inset.left + (at.size.width - size) / 2.0,
            line.origin.y + inset.top + (line.size.height - size) / 2.0,
        ),
        CGSize::new(size, size),
    ))
}

fn paint_when_shown(text_view: &AnyObject, attempts: u32) {
    if attempts == 0 {
        return;
    }

    let target = Sendable(Weak::from_retained(&text_view.retain()));
    let later = DispatchTime::try_from(RETRY_DELAY).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(later, move || {
        let Some(text_view) = target.into_inner().load() else {
            return;
        };

        let window: Option<Retained<AnyObject>> = unsafe { msg_send![&*text_view, window] };

        if window.is_some() {
            paint(&text_view);
        } else {
            paint_when_shown(&text_view, attempts - 1);
        }
    });
}

fn emoji_runs(text: &NSString) -> Vec<(NSRange, Retained<AnyObject>)> {
    let runs: RefCell<Vec<(NSRange, Retained<AnyObject>)>> = RefCell::new(Vec::new());
    let visit = RcBlock::new(
        |sequence: *mut NSString, range: NSRange, _: NSRange, stop: *mut Bool| {
            if runs.borrow().len() >= MAX_EMOJI {
                unsafe { *stop = Bool::YES };
                return;
            }

            let Some(sequence) = (unsafe { sequence.as_ref() }) else {
                return;
            };

            let first: u16 = if range.length > 0 {
                unsafe { msg_send![sequence, characterAtIndex: 0usize] }
            } else {
                0
            };

            if first < FIRST_EMOJI_UNIT {
                return;
            }

            let url = astral_core::app::emoji_url(&codepoints(&sequence.to_string()));

            if let Some(image) = (!url.is_empty()).then(|| image_for(&url)).flatten() {
                runs.borrow_mut().push((range, image));
            }
        },
    );

    let _: () = unsafe {
        msg_send![text, enumerateSubstringsInRange: NSRange::new(0, text.length()), options: COMPOSED_SEQUENCES, usingBlock: &*visit]
    };

    runs.take()
}

pub(super) fn paint(text_view: &AnyObject) {
    let window: Option<Retained<AnyObject>> = unsafe { msg_send![text_view, window] };

    if window.is_none() {
        paint_when_shown(text_view, SHOWN_ATTEMPTS);
        return;
    }

    let marked: Option<Retained<AnyObject>> = unsafe { msg_send![text_view, markedTextRange] };

    if marked.is_some() {
        return;
    }

    remove_overlays(text_view);
    let text: Option<Retained<NSString>> = unsafe { msg_send![text_view, text] };

    let Some(text) = text.filter(|text| text.length() > 0 && astral_core::app::custom_emoji_pack())
    else {
        hide_ranges(text_view, Vec::new());
        return;
    };

    let font: Option<Retained<AnyObject>> = unsafe { msg_send![text_view, font] };
    let line_height: CGFloat = font.map_or(0.0, |font| unsafe { msg_send![&*font, lineHeight] });
    let side = if line_height > 0.0 {
        line_height
    } else {
        DEFAULT_LINE_HEIGHT
    }
    .ceil();
    let mut hidden = Vec::new();

    for (range, image) in emoji_runs(&text) {
        let Some(frame) = overlay_frame(text_view, range, side) else {
            continue;
        };

        let overlay: Retained<AnyObject> =
            unsafe { msg_send![msg_send![class!(UIImageView), alloc], initWithFrame: frame] };

        let _: () = unsafe { msg_send![&*overlay, setImage: &*image] };
        let _: () = unsafe { msg_send![&*overlay, setContentMode: crate::runtime::ui::ASPECT_FIT] };
        let _: () = unsafe { msg_send![&*overlay, setUserInteractionEnabled: false] };
        let _: () = unsafe { msg_send![&*overlay, setTag: OVERLAY_TAG] };
        let _: () = unsafe { msg_send![text_view, addSubview: &*overlay] };
        hidden.push(range);
    }

    hide_ranges(text_view, hidden);
}

pub(super) fn track(text_view: &AnyObject) {
    TEXT_VIEWS.with_borrow(|views| {
        if let Some(views) = views {
            views.addObject(Some(text_view));
        }
    });
}

pub(super) fn tracked() -> Vec<Retained<AnyObject>> {
    TEXT_VIEWS.with_borrow(|views| {
        views
            .as_ref()
            .map(|views| views.allObjects().to_vec())
            .unwrap_or_default()
    })
}

fn find_in(view: &AnyObject, storage: &AnyObject, depth: usize) -> Option<Retained<AnyObject>> {
    let is_text_view: bool = unsafe { msg_send![view, isKindOfClass: class!(UITextView)] };

    if is_text_view {
        let own: Retained<AnyObject> = unsafe { msg_send![view, textStorage] };

        if core::ptr::eq(&*own, storage) {
            return Some(view.retain());
        }
    }

    if depth > SEARCH_DEPTH {
        return None;
    }

    let children: Retained<NSArray<AnyObject>> = unsafe { msg_send![view, subviews] };

    children
        .iter()
        .find_map(|child| find_in(&child, storage, depth + 1))
}

fn text_view_for(storage: &AnyObject) -> Option<Retained<AnyObject>> {
    let known = tracked().into_iter().find(|text_view| {
        let own: Retained<AnyObject> = unsafe { msg_send![&**text_view, textStorage] };
        core::ptr::eq(&*own, storage)
    });

    if known.is_some() {
        return known;
    }

    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let scenes: Retained<AnyObject> = unsafe { msg_send![&*application, connectedScenes] };
    let scenes: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scenes, allObjects] };

    scenes
        .iter()
        .filter(|scene| unsafe { msg_send![&**scene, isKindOfClass: class!(UIWindowScene)] })
        .find_map(|scene| {
            let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*scene, windows] };
            windows
                .iter()
                .find_map(|window| find_in(&window, storage, 0))
        })
}

pub(super) fn paint_storage(storage: Weak<AnyObject>, attempts: u32) {
    let delay = if attempts == SHOWN_ATTEMPTS {
        Duration::ZERO
    } else {
        RETRY_DELAY
    };

    let later = DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW);
    let storage = Sendable(storage);
    let _ = DispatchQueue::main().after(later, move || {
        let storage = storage.into_inner();

        let Some(strong) = storage.load() else {
            return;
        };

        let Some(text_view) = text_view_for(&strong) else {
            if attempts > 1 {
                paint_storage(storage, attempts - 1);
            }

            return;
        };

        track(&text_view);
        paint(&text_view);
    });
}

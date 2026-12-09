use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSRange};

use super::{ORIGINAL_DRAW_GLYPHS, OVERLAY_TAG, hidden_key, objc_getAssociatedObject};

pub(super) fn remove_overlays(text_view: &AnyObject) {
    let subviews: Retained<NSArray<AnyObject>> = unsafe { msg_send![text_view, subviews] };

    for view in subviews.iter() {
        let tag: isize = unsafe { msg_send![&*view, tag] };

        if tag == OVERLAY_TAG {
            let _: () = unsafe { msg_send![&*view, removeFromSuperview] };
        }
    }
}

pub(super) fn hidden_ranges(layout: *const AnyObject) -> Vec<NSRange> {
    let ranges = unsafe { objc_getAssociatedObject(layout, hidden_key()) };

    let Some(ranges) = (unsafe { ranges.as_ref() }) else {
        return Vec::new();
    };

    let ranges: &NSArray<AnyObject> = unsafe { &*core::ptr::from_ref(ranges).cast() };

    ranges
        .iter()
        .map(|value| unsafe { msg_send![&*value, rangeValue] })
        .collect()
}

fn intersection(first: NSRange, second: NSRange) -> NSRange {
    let start = first.location.max(second.location);
    let end = first.end().min(second.end());

    if end <= start {
        NSRange::new(start, 0)
    } else {
        NSRange::new(start, end - start)
    }
}

pub(super) unsafe extern "C-unwind" fn draw_glyphs(
    layout: *mut AnyObject,
    selector: Sel,
    glyphs: NSRange,
    origin: CGPoint,
) {
    let Some(original) = ORIGINAL_DRAW_GLYPHS.get() else {
        return;
    };

    let hidden = hidden_ranges(layout);

    let Some(manager) = (unsafe { layout.as_ref() }).filter(|_| !hidden.is_empty()) else {
        return unsafe { original(layout, selector, glyphs, origin) };
    };

    let storage: Option<Retained<AnyObject>> = unsafe { msg_send![manager, textStorage] };
    let length: usize = storage.map_or(0, |storage| unsafe { msg_send![&*storage, length] });
    let mut cursor = glyphs.location;

    for range in hidden.into_iter().filter(|range| range.end() <= length) {
        let nothing: *mut NSRange = core::ptr::null_mut();

        let glyph_range: NSRange = unsafe {
            msg_send![manager, glyphRangeForCharacterRange: range, actualCharacterRange: nothing]
        };

        let skip = intersection(glyph_range, glyphs);

        if skip.length == 0 || skip.location < cursor {
            continue;
        }

        if skip.location > cursor {
            unsafe {
                original(
                    layout,
                    selector,
                    NSRange::new(cursor, skip.location - cursor),
                    origin,
                )
            };
        }

        cursor = skip.end();
    }

    if cursor < glyphs.end() {
        unsafe {
            original(
                layout,
                selector,
                NSRange::new(cursor, glyphs.end() - cursor),
                origin,
            )
        };
    }
}

use std::ffi::c_void;

use astral_yoga::*;

const MAX_ULPS: u32 = 4;
const CHAR_WIDTH: f32 = 10.0;
const CHAR_HEIGHT: f32 = 10.0;

fn biased(value: f32) -> u32 {
    const SIGN: u32 = 1 << 31;
    let bits = value.to_bits();
    if bits & SIGN != 0 {
        (!bits).wrapping_add(1)
    } else {
        SIGN | bits
    }
}

fn almost_equal(expected: f32, actual: f32) -> bool {
    if expected.is_nan() || actual.is_nan() {
        return false;
    }
    biased(expected).abs_diff(biased(actual)) <= MAX_ULPS
}

#[track_caller]
pub fn assert_float_eq(expected: f32, actual: f32) {
    assert!(
        almost_equal(expected, actual),
        "expected {expected}, got {actual}"
    );
}

pub fn text_context(text: &'static str) -> *mut c_void {
    Box::into_raw(Box::new(text)).cast()
}

fn text_of(node: NodeRef) -> &'static str {
    unsafe { *node_get_context(node).cast::<&'static str>() }
}

fn longest_word_width(text: &str) -> f32 {
    text.split(' ').map(str::len).max().unwrap_or(0) as f32 * CHAR_WIDTH
}

fn calculate_height(text: &str, measured_width: f32) -> f32 {
    if text.len() as f32 * CHAR_WIDTH <= measured_width {
        return CHAR_HEIGHT;
    }
    let mut lines = 1.0;
    let mut current_line_length = 0.0;
    for word in text.split(' ') {
        let word_width = word.len() as f32 * CHAR_WIDTH;
        if word_width > measured_width {
            if current_line_length > 0.0 {
                lines += 1.0;
            }
            lines += 1.0;
            current_line_length = 0.0;
        } else if current_line_length + word_width <= measured_width {
            current_line_length += word_width + CHAR_WIDTH;
        } else {
            lines += 1.0;
            current_line_length = word_width + CHAR_WIDTH;
        }
    }
    (if current_line_length == 0.0 {
        lines - 1.0
    } else {
        lines
    }) * CHAR_HEIGHT
}

pub fn intrinsic_size_measure(
    node: NodeRef,
    width: f32,
    width_mode: MeasureMode,
    height: f32,
    height_mode: MeasureMode,
) -> Size {
    let text = text_of(node);
    let natural_width = text.len() as f32 * CHAR_WIDTH;
    let measured_width = match width_mode {
        MeasureMode::Exactly => width,
        MeasureMode::AtMost => natural_width.min(width),
        MeasureMode::Undefined => natural_width,
    };
    let wrap_width = if node_style_get_flex_direction(node) == FlexDirection::Column {
        measured_width
    } else {
        longest_word_width(text).max(measured_width)
    };
    let natural_height = calculate_height(text, wrap_width);
    let measured_height = match height_mode {
        MeasureMode::Exactly => height,
        MeasureMode::AtMost => natural_height.min(height),
        MeasureMode::Undefined => natural_height,
    };
    Size {
        width: measured_width,
        height: measured_height,
    }
}

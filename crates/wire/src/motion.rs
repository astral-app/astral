use core::ffi::c_int;
use std::sync::atomic::{AtomicBool, Ordering};

use super::format::{Span, find_tag, spans_of};
use super::tag::Tag;
use super::out::Out;
use super::properties;
use super::tag::Op;

static FADE_OFF: AtomicBool = AtomicBool::new(false);
static LAYOUT_OFF: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Fade,
    Layout,
}

impl Motion {
    pub fn parse(name: &str) -> Option<Motion> {
        match name {
            "fade" => Some(Motion::Fade),
            "layout" => Some(Motion::Layout),
            _ => None,
        }
    }

    fn switch(self) -> &'static AtomicBool {
        match self {
            Motion::Fade => &FADE_OFF,
            Motion::Layout => &LAYOUT_OFF,
        }
    }

    fn property(self) -> &'static str {
        match self {
            Motion::Fade => "fade",
            Motion::Layout => "animateLayout",
        }
    }
}

pub fn set_disabled(disabled: &[Motion]) {
    for motion in [Motion::Fade, Motion::Layout] {
        motion
            .switch()
            .store(disabled.contains(&motion), Ordering::Release);
    }
}

pub fn enabled(motion: Motion) -> bool {
    !motion.switch().load(Ordering::Acquire)
}

fn animates(tag: Option<u8>) -> bool {
    tag.is_some_and(|tag| tag != Tag::False as u8 && tag != Tag::Null as u8)
}

fn disabled_properties() -> Vec<u16> {
    [Motion::Fade, Motion::Layout]
        .into_iter()
        .filter(|motion| !enabled(*motion))
        .filter_map(|motion| properties::property_named(motion.property()))
        .collect()
}

#[unsafe(export_name = "wireMotion")]
pub unsafe extern "C" fn wire_motion(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let disabled = disabled_properties();

    if disabled.is_empty() || bytes.is_null() || length == 0 {
        return;
    }

    let bytes = unsafe { core::slice::from_raw_parts(bytes, length) };

    for span in spans_of(pointer, count)
        .iter()
        .filter(|span| span.op == Op::Create || span.op == Op::Update)
    {
        let animated: Vec<u16> = disabled
            .iter()
            .copied()
            .filter(|property| animates(find_tag(&bytes[..span.end], span, *property)))
            .collect();

        if animated.is_empty() {
            continue;
        }

        if *changed == 0 {
            out.put(bytes);
        }

        *changed = 1;
        out.update(span.id, u16::try_from(animated.len()).unwrap_or_default());

        for property in animated {
            out.prop_bool(property, false);
        }
    }
}

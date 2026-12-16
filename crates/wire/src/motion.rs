use core::ffi::c_int;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use super::format::{Span, find_tag, find_words, spans_of};
use super::out::Out;
use super::properties;
use super::tag::Op;
use super::tag::Tag;

static FADE_OFF: AtomicBool = AtomicBool::new(false);
static LAYOUT_OFF: AtomicBool = AtomicBool::new(false);
static SPRINGS_OFF: AtomicBool = AtomicBool::new(false);
static TRANSITIONS_OFF: AtomicBool = AtomicBool::new(false);
static TRANSITIONS_LISTENER: OnceLock<fn(bool)> = OnceLock::new();

const MOTIONS: [Motion; 4] = [
    Motion::Fade,
    Motion::Layout,
    Motion::Springs,
    Motion::Transitions,
];
const TIMING_RANGE: core::ops::RangeInclusive<f32> = 16.0..=5000.0;
const EASING_LIMIT: u32 = 32;
const SPRING_MARKERS: [u32; 2] = [1, 2];
const SPRING_TRAILER: f32 = 2.0;
const SPRING_WORDS: usize = 6;
const SETTLED_STIFFNESS: f32 = 10000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Fade,
    Layout,
    Springs,
    Transitions,
}

impl Motion {
    pub fn parse(name: &str) -> Option<Motion> {
        match name {
            "fade" => Some(Motion::Fade),
            "layout" => Some(Motion::Layout),
            "springs" => Some(Motion::Springs),
            "transitions" => Some(Motion::Transitions),
            _ => None,
        }
    }

    fn switch(self) -> &'static AtomicBool {
        match self {
            Motion::Fade => &FADE_OFF,
            Motion::Layout => &LAYOUT_OFF,
            Motion::Springs => &SPRINGS_OFF,
            Motion::Transitions => &TRANSITIONS_OFF,
        }
    }

    fn property(self) -> Option<&'static str> {
        match self {
            Motion::Fade => Some("fade"),
            Motion::Layout => Some("animateLayout"),
            Motion::Springs => Some("viewMotion"),
            Motion::Transitions => None,
        }
    }
}

pub fn set_disabled(disabled: &[Motion]) {
    let transitions_were_off = !enabled(Motion::Transitions);

    for motion in MOTIONS {
        motion
            .switch()
            .store(disabled.contains(&motion), Ordering::Release);
    }

    let transitions_off = !enabled(Motion::Transitions);

    if transitions_off != transitions_were_off
        && let Some(listener) = TRANSITIONS_LISTENER.get()
    {
        listener(transitions_off);
    }
}

pub fn on_transitions_change(listener: fn(bool)) -> bool {
    TRANSITIONS_LISTENER.set(listener).is_ok()
}

pub fn enabled(motion: Motion) -> bool {
    !motion.switch().load(Ordering::Acquire)
}

fn animates(tag: Option<u8>) -> bool {
    tag.is_some_and(|tag| tag != Tag::False as u8 && tag != Tag::Null as u8)
}

fn float(word: u32) -> f32 {
    f32::from_bits(word)
}

fn is_timing(words: &[u32]) -> bool {
    matches!(words, [duration, easing, ..]
        if TIMING_RANGE.contains(&float(*duration)) && *easing < EASING_LIMIT)
}

fn is_spring(words: &[u32]) -> bool {
    let [
        marker,
        mass,
        stiffness,
        damping,
        velocity,
        rest,
        trailer,
        ..,
    ] = words
    else {
        return false;
    };

    SPRING_MARKERS.contains(marker)
        && float(*trailer) == SPRING_TRAILER
        && (0.0..=100.0).contains(&float(*mass))
        && float(*mass) > 0.0
        && float(*stiffness) >= 1.0
        && float(*stiffness).is_finite()
        && float(*damping) >= 0.0
        && float(*damping).is_finite()
        && float(*velocity).is_finite()
        && float(*rest) > 0.0
        && float(*rest) <= 1.0
}

fn settle_spring(spring: &mut [u32]) {
    let mass = float(spring[1]);
    spring[2] = SETTLED_STIFFNESS.to_bits();
    spring[3] = (2.0 * (SETTLED_STIFFNESS * mass).sqrt()).to_bits();
    spring[4] = 0.0f32.to_bits();
}

pub fn settle(words: &mut [u32]) -> bool {
    let mut changed = false;
    let mut index = 0;

    while index < words.len() {
        if is_spring(&words[index..]) {
            settle_spring(&mut words[index..index + SPRING_WORDS]);
            changed = true;
            index += SPRING_WORDS;
        } else if is_timing(&words[index..]) {
            words[index] = 0.0f32.to_bits();
            changed = true;
            index += 2;
        } else {
            index += 1;
        }
    }

    changed
}

fn settled_motion(bytes: &[u8], span: &Span) -> Option<(u16, Vec<u32>)> {
    if enabled(Motion::Springs) {
        return None;
    }

    let property = properties::property_named(Motion::Springs.property()?)?;
    let mut words = find_words(bytes, span, property)?;

    settle(&mut words).then_some((property, words))
}

fn disabled_properties() -> Vec<u16> {
    [Motion::Fade, Motion::Layout]
        .into_iter()
        .filter(|motion| !enabled(*motion))
        .filter_map(|motion| motion.property())
        .filter_map(properties::property_named)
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

    if (disabled.is_empty() && enabled(Motion::Springs)) || bytes.is_null() || length == 0 {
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
        let settled = settled_motion(&bytes[..span.end], span);

        if animated.is_empty() && settled.is_none() {
            continue;
        }

        if *changed == 0 {
            out.put(bytes);
        }

        *changed = 1;
        let count = animated.len() + usize::from(settled.is_some());
        out.update(span.id, u16::try_from(count).unwrap_or_default());

        for property in animated {
            out.prop_bool(property, false);
        }

        if let Some((property, words)) = settled {
            out.prop_words(property, &words);
        }
    }
}

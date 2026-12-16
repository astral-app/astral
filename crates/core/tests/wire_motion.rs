use core::ffi::c_int;

use astral_core::wire::format::find_words;
use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
use std::sync::Mutex;

use astral_core::wire::motion::{
    Motion, enabled, on_transitions_change, set_disabled, settle, wire_motion,
};
use astral_core::wire::out::Out;
use astral_core::wire::properties::{property_named, resolve_names};

const VIEW_MOTION: u16 = 7;

fn names() -> (u16, u16) {
    let mut names: Vec<Option<String>> = vec![None; 8];
    names[5] = Some("fade".into());
    names[6] = Some("animateLayout".into());
    names[7] = Some("viewMotion".into());
    resolve_names(&names);

    (
        property_named("fade").expect("fade resolves"),
        property_named("animateLayout").expect("animateLayout resolves"),
    )
}

fn batch(fade: u16, layout: u16) -> Vec<u8> {
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_bool(fade, true);
    out.create(2, b"view", 1);
    out.prop_bool(layout, true);
    out.create(3, b"view", 1);
    out.prop_bool(fade, false);
    out.create(4, b"view", 1);
    out.prop_number(fade, 250.0);
    out.create(5, b"view", 1);
    out.prop_unset(fade);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn stage(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut out = Out::default();
    let mut changed: c_int = 0;
    unsafe {
        wire_motion(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };
    let result = (changed != 0)
        .then(|| unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec());
    out.discard();

    result
}

fn updates(rewritten: &[u8]) -> Vec<(i32, Vec<(u16, bool)>)> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                rewritten.as_ptr(),
                rewritten.len(),
                spans.as_mut_ptr(),
                &mut count,
            )
        },
        0
    );

    spans[..count]
        .iter()
        .filter(|span| span.op == astral_core::wire::tag::Op::Update)
        .map(|span| {
            let flags = [5u16, 6]
                .into_iter()
                .filter_map(|property| {
                    astral_core::wire::format::find_flag(&rewritten[..span.end], span, property)
                        .map(|value| (property, value))
                })
                .collect();
            (span.id, flags)
        })
        .collect()
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn timing_program() -> Vec<u32> {
    let mut words = vec![0x15, 3, 5, u32::MAX, 0, 0x18];
    words.extend(bits(&[300.0]));
    words.push(5);
    words.extend(bits(&[0.42, 0.0, 0.58, 1.0]));
    words
}

fn spring_program() -> Vec<u32> {
    let mut words = vec![0x1a, 2];
    words.extend(bits(&[1.0, 100.0, 10.0, 0.0, 0.01, 2.0]));
    words
}

fn motion_batch() -> Vec<u8> {
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_words(VIEW_MOTION, &timing_program());
    out.create(2, b"view", 1);
    out.prop_words(VIEW_MOTION, &[0x15, 4, 5, u32::MAX, 0]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

#[test]
fn settle_ends_timing_curves_at_once() {
    let mut words = timing_program();
    assert!(settle(&mut words));

    let mut expected = timing_program();
    expected[6] = 0.0f32.to_bits();
    assert_eq!(words, expected);
}

#[test]
fn settle_makes_springs_critically_damped() {
    let mut words = spring_program();
    assert!(settle(&mut words));

    let settled: Vec<f32> = words[2..7]
        .iter()
        .map(|word| f32::from_bits(*word))
        .collect();
    assert_eq!(settled, vec![1.0, 10000.0, 200.0, 0.0, 0.01]);
    assert_eq!(words[0..2], [0x1a, 2]);
}

#[test]
fn settle_makes_kind_one_springs_critically_damped() {
    let mut words = vec![0x1a, 1];
    words.extend(bits(&[0.5, 280.0, 20.0, 0.0, 0.01, 2.0]));
    assert!(settle(&mut words));

    let settled: Vec<f32> = words[2..8]
        .iter()
        .map(|word| f32::from_bits(*word))
        .collect();
    let damping = 2.0 * (10000.0f32 * 0.5).sqrt();
    assert_eq!(settled, vec![0.5, 10000.0, damping, 0.0, 0.01, 2.0]);
}

#[test]
fn settle_skips_spring_lookalikes_without_the_trailer() {
    let mut words = vec![0x1a, 1];
    words.extend(bits(&[0.5, 280.0, 13.0, 0.0, 0.01, 3.0]));
    let original = words.clone();

    assert!(!settle(&mut words));
    assert_eq!(words, original);
}

#[test]
fn settle_leaves_programs_without_curves_alone() {
    let mut words = vec![0x15, 4, 5, u32::MAX, 0, 0x1e, 2, 7];
    assert!(!settle(&mut words));
    assert_eq!(words, vec![0x15, 4, 5, u32::MAX, 0, 0x1e, 2, 7]);
}

#[test]
fn turns_off_only_the_disabled_motion() {
    let (fade, layout) = names();
    set_disabled(&[]);
    assert_eq!(stage(&batch(fade, layout)), None);
    assert_eq!(stage(&motion_batch()), None);

    set_disabled(&[Motion::Fade]);

    let rewritten = stage(&batch(fade, layout)).expect("fade is turned off");
    assert_eq!(
        updates(&rewritten),
        vec![(1, vec![(fade, false)]), (4, vec![(fade, false)])]
    );

    set_disabled(&[Motion::Fade, Motion::Layout]);
    let rewritten = stage(&batch(fade, layout)).expect("both are turned off");
    assert_eq!(
        updates(&rewritten),
        vec![
            (1, vec![(fade, false)]),
            (2, vec![(layout, false)]),
            (4, vec![(fade, false)])
        ]
    );

    set_disabled(&[Motion::Springs]);
    let rewritten = stage(&motion_batch()).expect("springs are turned off");
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    unsafe {
        wire_scan(
            rewritten.as_ptr(),
            rewritten.len(),
            spans.as_mut_ptr(),
            &mut count,
        )
    };
    let settled: Vec<(i32, Vec<u32>)> = spans[..count]
        .iter()
        .filter(|span| span.op == astral_core::wire::tag::Op::Update)
        .filter_map(|span| {
            find_words(&rewritten[..span.end], span, VIEW_MOTION).map(|words| (span.id, words))
        })
        .collect();
    let mut expected = timing_program();
    expected[6] = 0.0f32.to_bits();
    assert_eq!(settled, vec![(1, expected)]);
    set_disabled(&[]);

    assert!(on_transitions_change(record_transitions));
    set_disabled(&[Motion::Transitions]);
    assert!(!enabled(Motion::Transitions));
    assert_eq!(stage(&batch(fade, layout)), None);
    set_disabled(&[Motion::Transitions, Motion::Fade]);
    set_disabled(&[]);
    assert_eq!(*TRANSITIONS.lock().expect("lock"), vec![true, false]);
}

static TRANSITIONS: Mutex<Vec<bool>> = Mutex::new(Vec::new());

fn record_transitions(off: bool) {
    TRANSITIONS.lock().expect("lock").push(off);
}

use core::ffi::c_int;

use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
use astral_core::wire::motion::{Motion, set_disabled, wire_motion};
use astral_core::wire::out::Out;
use astral_core::wire::properties::{property_named, resolve_names};

fn names() -> (u16, u16) {
    let mut names: Vec<Option<String>> = vec![None; 8];
    names[5] = Some("fade".into());
    names[6] = Some("animateLayout".into());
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

#[test]
fn leaves_batches_alone_while_every_motion_is_on() {
    let (fade, layout) = names();
    set_disabled(&[]);

    assert_eq!(stage(&batch(fade, layout)), None);
}

#[test]
fn turns_off_only_the_disabled_motion() {
    let (fade, layout) = names();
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
    set_disabled(&[]);
}

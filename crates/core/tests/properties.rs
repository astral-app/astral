use astral_core::wire::format::{MAX_SPANS, Span, find_string, find_tag, property_cursor, scan};
use astral_core::wire::out::{Out, PropertyOut};

use astral_core::wire::properties::{
    ABSENT, FALLBACK, NAMES, any_absent, astral_wire_reset_properties, current, name_of, refused,
    resolve_names,
};

use astral_core::wire::tag::Tag;

const VIEW: i32 = 7;
const RED: u32 = 0xFFFF_0000;

fn shifted_without(missing: &str) -> Vec<Option<String>> {
    core::iter::once(None)
        .chain(
            NAMES
                .iter()
                .map(|name| (*name != missing).then(|| (*name).to_owned())),
        )
        .collect()
}

fn shifted_id(name: &str) -> u16 {
    let index = NAMES.iter().position(|known| *known == name);

    u16::try_from(index.expect("a known property") + 1).expect("an id")
}

fn only_span(batch: &[u8]) -> Span {
    let mut spans = vec![Span::default(); MAX_SPANS];
    assert_eq!(scan(batch, &mut spans), Some(1));

    spans[0]
}

#[test]
fn a_renamed_property_leaves_the_others_right() {
    let resolution = resolve_names(&shifted_without("tint"));

    assert_eq!(resolution.found, NAMES.len() - 1);
    assert_eq!(resolution.absent, ["tint"]);
    assert_eq!(resolution.refusal(), None);
    assert!(any_absent() && !refused());
    assert_eq!(current().tint, ABSENT);
    assert_eq!(name_of(ABSENT), None);
    assert_eq!(current().angle, shifted_id("angle"));
    assert_eq!(current().width, shifted_id("width"));

    let mut out = Out::batch();
    out.update(VIEW, 3);
    out.prop_int(current().width, 20);
    out.prop_string(current().tint, b"red");
    out.prop_string(current().text, b"hello");
    let batch = out.to_vec();
    out.discard();

    let span = only_span(&batch);
    assert_eq!(property_cursor(&batch, &span).1, 2);
    assert_eq!(
        find_string(&batch, &span, current().text),
        Some(b"hello".as_slice())
    );
    assert_eq!(find_tag(&batch, &span, ABSENT), None);

    astral_wire_reset_properties();
    assert!(!any_absent());
    assert_eq!(current().angle, FALLBACK.angle);
}

#[test]
fn nested_values_lose_only_what_is_absent() {
    resolve_names(&shifted_without("weight"));
    let properties = current();
    let mut out = Out::batch();
    out.create(VIEW, b"text", 1);
    out.put16(properties.spans);
    out.put_tag(Tag::Array);
    out.put32(1);
    out.put_tag(Tag::Map);
    out.put32(2);
    out.prop_string(properties.weight, b"bold");
    out.prop_string(properties.text, b"kept");
    let batch = out.to_vec();
    out.discard();

    let mut expected = Out::batch();
    expected.create(VIEW, b"text", 1);
    expected.put16(properties.spans);
    expected.put_tag(Tag::Array);
    expected.put32(1);
    expected.put_tag(Tag::Map);
    expected.put32(1);
    expected.prop_string(properties.text, b"kept");
    assert_eq!(batch, expected.written());
    expected.discard();
}

#[test]
fn a_gradient_without_its_colors_is_left_out() {
    resolve_names(&shifted_without("colors"));
    let properties = current();
    let mut out = Out::batch();
    out.create(VIEW, b"view", 2);
    out.prop_gradient(properties.background_gradient, 90.0, &[RED, RED]);
    out.prop_int(properties.width, 20);
    let batch = out.to_vec();
    out.discard();

    let span = only_span(&batch);
    assert_eq!(property_cursor(&batch, &span).1, 1);
    assert_eq!(
        find_tag(&batch, &span, properties.width),
        Some(Tag::Int as u8)
    );
}

#[test]
fn a_missing_property_astral_needs_refuses_the_build() {
    let resolution = resolve_names(&shifted_without("press"));

    assert_eq!(resolution.refusal(), Some("press"));
    assert!(refused());
    assert_eq!(current().width, shifted_id("width"));

    resolve_names(&shifted_without(""));
    assert!(!refused() && !any_absent());
}

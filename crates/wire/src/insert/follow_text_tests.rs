use super::colors::discord_text_color;
use super::colors::followed;
use super::colors::target_text_color;
use super::writing::property_count;
use super::*;
use crate::format::scan;

fn observe(batch: &Out) {
    let original = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
    let mut spans = [Span::default(); 16];
    let mut count = scan(original, &mut spans).expect("profile fixture");
    let mut length = 0;

    let expanded = unsafe {
        super::super::children::wire_expand_child_edits(
            batch.bytes,
            batch.length,
            spans.as_mut_ptr(),
            &mut count,
            &mut length,
        )
    };

    assert!(expanded.is_null());
    unsafe { super::super::theme::wire_track_colors(batch.bytes, spans.as_ptr(), count) };
}

#[test]
fn follows_the_colour_of_discord_text_near_the_target() {
    let properties = properties::current();
    let mut batch = Out::batch();
    batch.create(7_001, b"view", 0);
    batch.create(7_002, b"view", 1);
    batch.prop_long(properties.color, 0xFF00_00FF);
    batch.create(7_003, b"text", 2);
    batch.prop_string(properties.text, b"Bio");
    batch.prop_long(properties.color, 0xFF11_2C01);
    batch.create(7_004, b"view", 0);
    batch.put_children(7_002, &[7_003]);
    batch.put_children(7_001, &[7_002, 7_004]);
    observe(&batch);
    assert_eq!(discord_text_color(7_001), Some(0xFF11_2C01));
    assert_eq!(discord_text_color(7_004), Some(0xFF11_2C01));
    assert_eq!(discord_text_color(7_999), None);
    batch.discard();
}

#[test]
fn profile_pages_follow_the_body_instead_of_the_header_button() {
    let properties = properties::current();
    let mut batch = Out::batch();
    batch.create(7_101, b"view", 0);
    batch.create(7_102, b"text", 1);
    batch.prop_long(properties.color, 0xFFFF_FFFF);
    batch.create(7_103, b"hscroll", 0);
    batch.create(7_104, b"text", 1);
    batch.prop_long(properties.color, 0xFF11_1111);
    batch.create(7_105, b"view", 0);
    batch.put_children(7_103, &[7_104]);
    batch.put_children(7_101, &[7_102, 7_103, 7_105]);
    observe(&batch);

    let target = Target {
        style_source: 7_103,
        ..Target::default()
    };

    assert_eq!(target_text_color(7_105, &target), Some(0xFF11_1111));
    batch.discard();
}

#[test]
fn colours_followers_and_clears_the_flag() {
    let mut text = AstralInsertNode::empty();
    text.kind = INSERT_TEXT;
    text.fields = INSERT_FOLLOW_TEXT | BOLD;
    let mut icon = AstralInsertNode::empty();
    icon.kind = INSERT_IMAGE;
    icon.fields = INSERT_FOLLOW_TEXT;
    let mut fixed = AstralInsertNode::empty();
    fixed.kind = INSERT_TEXT;
    fixed.fields = COLOR;
    fixed.color = 0xFFFF_FFFF;
    let mut dock = AstralInsertNode::empty();
    dock.kind = INSERT_VIEW;
    dock.fields = INSERT_FOLLOW_SURFACE;
    dock.fields |= INSERT_FOLLOW_SURFACE_RADIUS;

    let surface = Surface {
        color: Some(0xFF20_2024),
        radius: Some(20.0),
    };

    let resolved = followed(
        &[text.clone(), icon.clone(), fixed, dock],
        Some(0xFF11_2C01),
        surface,
    );
    assert_eq!(
        (resolved[0].fields, resolved[0].color),
        (COLOR | BOLD, 0xFF11_2C01)
    );
    assert_eq!((resolved[1].fields, resolved[1].color), (TINT, 0xFF11_2C01));
    assert_eq!(
        (resolved[2].fields, resolved[2].color),
        (COLOR, 0xFFFF_FFFF)
    );
    assert_eq!(
        (
            resolved[3].fields,
            resolved[3].background,
            resolved[3].radius
        ),
        (BACKGROUND | RADIUS, 0xFF20_2024, 20.0)
    );
    let unresolved = followed(&[text.clone(), icon], None, Surface::default());
    assert_eq!((unresolved[0].fields, unresolved[1].fields), (BOLD, 0));
    assert_eq!(property_count(&text), property_count(&unresolved[0]));
}

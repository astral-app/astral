use super::gif_taps::forget_gif_taps;
use super::gif_taps::gif_pick_url;
use super::gif_taps::remember_gif_results;
use super::gif_taps::remember_gif_tap;
use super::*;
use crate::format::scan;

#[test]
fn gif_taps_route_only_a_known_picker_result_and_forget_reused_images() {
    let source = "https://static.klipy.com/result.webp";
    let link = "https://klipy.com/gifs/result";
    remember_gif_results(
        serde_json::json!([{ "preview": source, "url": link }])
            .to_string()
            .as_bytes(),
    );

    let properties = properties::current();
    let mut batch = Out::batch();
    batch.create(1, b"sheet", 1);
    batch.prop_string(properties.accessibility_id, b"xp-sheet");

    for (target, image) in [(2, 3), (4, 5)] {
        batch.create(target, b"stack", 0);
        batch.create(image, b"image", 1);
        batch.prop_string(properties.uri, source.as_bytes());
        batch.put_children(target, &[image]);
    }

    batch.put_children(1, &[2]);

    let original = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
    let mut spans = [Span::default(); 16];
    let count = scan(original, &mut spans).expect("gif fixture");
    let spans = &spans[..count];
    let mut state = State::default();
    state.note_seen(batch.bytes, spans);
    let mut output = Out::default();
    let mut changed = 0;

    let mut writer = Writer {
        out: &mut output,
        changed: &mut changed,
        original,
    };

    for span in spans {
        if span.op == Op::Create {
            remember_gif_tap(&state, batch.bytes, spans, span, &mut writer);
        }
    }

    assert_eq!(gif_pick_url("expression.gif:2").as_deref(), Some(link));
    assert_eq!(gif_pick_url("expression.gif:4"), None);
    assert_eq!(changed, 1);

    let mut removal = Out::batch();
    removal.remove(&[3]);
    let bytes = unsafe { core::slice::from_raw_parts(removal.bytes, removal.length) };
    let mut removed = [Span::default(); 4];
    let count = scan(bytes, &mut removed).expect("remove image");
    forget_gif_taps(removal.bytes, &removed[..count]);
    assert_eq!(gif_pick_url("expression.gif:2"), None);
    batch.discard();
    output.discard();
    removal.discard();
}

#[test]
fn gif_taps_route_an_image_attached_in_a_later_batch() {
    let source = "https://static.klipy.com/later-tile.webp";
    let properties = properties::current();
    let mut created = Out::batch();
    created.create(21, b"image", 1);
    created.prop_string(properties.uri, source.as_bytes());
    let mut created_spans = [Span::default(); 4];
    let count = scan(
        unsafe { core::slice::from_raw_parts(created.bytes, created.length) },
        &mut created_spans,
    )
    .expect("image");
    unsafe { crate::media::wire_track_media(created.bytes, created_spans.as_ptr(), count) };

    let mut attached = Out::batch();
    attached.create(19, b"sheet", 1);
    attached.prop_string(properties.accessibility_id, b"xp-sheet");
    attached.create(20, b"stack", 0);
    attached.put_children(20, &[21]);
    attached.put_children(19, &[20]);
    let original = unsafe { core::slice::from_raw_parts(attached.bytes, attached.length) };
    let mut spans = [Span::default(); 8];
    let count = scan(original, &mut spans).expect("attach");
    let spans = &spans[..count];
    let mut state = State::default();
    state.note_seen(attached.bytes, spans);
    let mut output = Out::default();
    let mut changed = 0;

    let mut writer = Writer {
        out: &mut output,
        changed: &mut changed,
        original,
    };

    for span in spans
        .iter()
        .filter(|span| span.op == Op::Create || span.op == Op::SetChildren)
    {
        remember_gif_tap(&state, attached.bytes, spans, span, &mut writer);
    }

    assert_eq!(gif_pick_url("expression.gif:20").as_deref(), Some(source));
    assert_eq!(changed, 1);
    created.discard();
    attached.discard();
    output.discard();
}

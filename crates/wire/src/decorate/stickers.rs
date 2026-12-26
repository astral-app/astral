use super::{
    Batch, CONTENT_PREFIX, HashMap, Op, Span, find_string, is_media_block, properties, type_is,
};

const STICKER_DEPTH: usize = 8;

pub(super) fn is_sticker_node(batch: &Batch, span: &Span) -> bool {
    if span.op != Op::Create {
        return false;
    }

    let properties = properties::current();

    let source = if type_is(batch.bytes, span, b"lottie") {
        properties.src
    } else if type_is(batch.bytes, span, b"image") || type_is(batch.bytes, span, b"player") {
        properties.uri
    } else {
        return false;
    };

    find_string(batch.bytes, span, source)
        .is_some_and(|url| astral_base::bytes::contains(url, b"/stickers/"))
}

pub(super) fn sticker_bubble_block(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    id: i32,
) -> Option<i32> {
    let properties = properties::current();
    let mut child = id;

    for _ in 0..STICKER_DEPTH {
        let Some(parent) = links.get(&child).copied() else {
            return Some(id);
        };

        let Some(creation) = batch.creation(parent) else {
            return Some(id);
        };

        if type_is(batch.bytes, creation, b"view") && is_media_block(batch, creation) {
            return None;
        }

        child = parent;

        if find_string(batch.bytes, creation, properties.accessibility_id)
            .is_some_and(|value| value.starts_with(CONTENT_PREFIX))
        {
            return Some(parent);
        }
    }

    Some(id)
}

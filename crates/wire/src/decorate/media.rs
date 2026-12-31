use super::{
    Batch, Block, EMBEDDED_MEDIA_DEPTH, HashMap, HashSet, MEDIA_CAPACITY, MEDIA_INSET,
    MEDIA_SIZE_NODES, Op, Out, Row, SizedNode, Span, Tag, add_block, number_property, properties,
    property_cursor, property_value, quad_property, string_is, tag_id, type_is,
};

const AVATAR_PREFIX: &[u8] = b"message.avatar:";
const MEDIA_SIZE_DEPTH: usize = 8;
const EMBEDDED_MEDIA_NODES: usize = 128;

pub(super) fn is_media_block(batch: &Batch, span: &Span) -> bool {
    let properties = properties::current();
    span.op == Op::Create
        && type_is(batch.bytes, span, b"view")
        && string_is(batch.bytes, span, properties.width, b"fill")
        && quad_property(batch.bytes, span, properties.padding).is_some_and(|padding| {
            padding[0] == 0.0
                && padding[2] == 0.0
                && padding[3] == 0.0
                && padding[1] > 0.0
                && padding[1] <= 12.0
        })
}

pub(super) fn has_property(bytes: &[u8], span: &Span, wanted: u16) -> bool {
    property_value(bytes, span, wanted, |_| true).is_some()
}

#[derive(Clone, Copy, Default)]
pub(super) struct MediaFacts {
    pub(super) avatar: bool,
    pub(super) video: bool,
    pub(super) image: bool,
    pub(super) interactive: bool,
}

#[derive(Default)]
pub(super) struct MediaStrings<'a> {
    pub(super) identifier: Option<&'a [u8]>,
    pub(super) uri: Option<&'a [u8]>,
    pub(super) src: Option<&'a [u8]>,
    pub(super) role: Option<&'a [u8]>,
    pub(super) link: bool,
    pub(super) on: bool,
}

pub(super) fn media_strings<'a>(bytes: &'a [u8], span: &Span) -> MediaStrings<'a> {
    let properties = properties::current();
    let mut found = MediaStrings::default();
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == properties.on {
            found.on = true;
        }

        if tag != Tag::String {
            cursor.skip_value(tag, 0);
            continue;
        }

        let length = cursor.read32() as usize;

        let Some(text) = cursor.take(length) else {
            break;
        };

        let slot = match property {
            property if property == properties.accessibility_id => &mut found.identifier,
            property if property == properties.uri => &mut found.uri,
            property if property == properties.src => &mut found.src,
            property if property == properties.role => &mut found.role,
            property if property == properties.link => {
                found.link = true;
                continue;
            }
            _ => continue,
        };

        slot.get_or_insert(text);
    }

    found
}

pub(super) fn media_facts(batch: &Batch, creation: &Span) -> MediaFacts {
    let found = media_strings(batch.bytes, creation);
    let (lottie, image, player) = (
        type_is(batch.bytes, creation, b"lottie"),
        type_is(batch.bytes, creation, b"image"),
        type_is(batch.bytes, creation, b"player"),
    );

    let source = if lottie {
        found.src
    } else if image || player {
        found.uri
    } else {
        None
    };

    let sticker = creation.op == Op::Create
        && source.is_some_and(|url| astral_base::bytes::contains(url, b"/stickers/"));

    MediaFacts {
        avatar: found
            .identifier
            .is_some_and(|id| id.starts_with(AVATAR_PREFIX)),
        video: player && !sticker,
        image: (image && found.uri.is_some()) || (lottie && sticker),
        interactive: found.role == Some(b"button".as_slice()) || found.link || found.on,
    }
}

pub(super) fn embedded_media_flags(
    batch: &Batch,
    id: i32,
    known: &mut HashMap<i32, MediaFacts>,
) -> (bool, bool, bool) {
    let mut nodes = vec![(id, 0)];
    let mut seen = HashSet::default();
    let (mut video, mut image, mut interactive) = (false, false, false);

    while let Some((node, depth)) = nodes.pop() {
        if !seen.insert(node) {
            continue;
        }

        if seen.len() > EMBEDDED_MEDIA_NODES {
            break;
        }

        let Some(creation) = batch.creation(node) else {
            continue;
        };

        let facts = *known
            .entry(node)
            .or_insert_with(|| media_facts(batch, creation));

        if facts.avatar {
            return (false, false, false);
        }

        video |= facts.video;
        image |= facts.image;
        interactive |= facts.interactive;

        if depth >= EMBEDDED_MEDIA_DEPTH {
            continue;
        }

        if let Some(list) = batch.list(node) {
            let remaining = EMBEDDED_MEDIA_NODES.saturating_sub(seen.len() + nodes.len());

            for position in (0..list.child_count.min(remaining as u32)).rev() {
                nodes.push((batch.child(list, position), depth + 1));
            }
        }
    }

    (video, image, interactive)
}

pub(super) fn is_embedded_media_block(
    batch: &Batch,
    span: &Span,
    known: &mut HashMap<i32, MediaFacts>,
) -> bool {
    let properties = properties::current();

    if span.op != Op::Create
        || !type_is(batch.bytes, span, b"view")
        || !string_is(batch.bytes, span, properties.width, b"fill")
    {
        return false;
    }

    let (video, image, interactive) = embedded_media_flags(batch, span.id, known);
    video || (image && interactive)
}

pub(super) fn has_media_wrapper_ancestor(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    id: i32,
) -> bool {
    let mut node = id;

    for _ in 0..EMBEDDED_MEDIA_DEPTH {
        let Some(parent) = links.get(&node).copied() else {
            return false;
        };

        let Some(creation) = batch.creation(parent) else {
            return false;
        };

        if is_media_block(batch, creation) {
            return true;
        }

        node = parent;
    }

    false
}

pub(super) fn is_nested_media_candidate(
    links: &HashMap<i32, i32>,
    candidate: i32,
    other: i32,
) -> bool {
    let mut node = other;

    for _ in 0..EMBEDDED_MEDIA_DEPTH {
        let Some(parent) = links.get(&node).copied() else {
            return false;
        };

        if parent == candidate {
            return true;
        }

        node = parent;
    }

    false
}

pub(super) fn embedded_media_blocks(batch: &Batch, links: &HashMap<i32, i32>) -> Vec<i32> {
    let mut known = HashMap::default();
    let candidates: Vec<i32> = batch
        .spans
        .iter()
        .filter(|span| is_embedded_media_block(batch, span, &mut known))
        .take(MEDIA_CAPACITY)
        .map(|span| span.id)
        .collect();
    candidates
        .iter()
        .copied()
        .filter(|candidate| {
            !has_media_wrapper_ancestor(batch, links, *candidate)
                && !candidates.iter().any(|other| {
                    other != candidate && is_nested_media_candidate(links, *candidate, *other)
                })
        })
        .collect()
}

pub(super) fn full_width_media(batch: &Batch, block: i32) -> Vec<SizedNode> {
    let properties = properties::current();
    let mut sized = Vec::new();
    let mut queue = vec![(block, 0)];
    let mut cursor = 0;

    while cursor < queue.len() && cursor < MEDIA_SIZE_NODES {
        let (node, depth) = queue[cursor];
        cursor += 1;

        if let Some(creation) = batch.creation(node)
            && let Some(width) = number_property(batch.bytes, creation, properties.width)
        {
            sized.push(SizedNode {
                id: node,
                width,
                height: number_property(batch.bytes, creation, properties.height),
                radius: number_property(batch.bytes, creation, properties.radius),
            });
        }

        if depth >= MEDIA_SIZE_DEPTH {
            continue;
        }

        if let Some(list) = batch.list(node) {
            for child in batch.children(list, MEDIA_SIZE_NODES) {
                queue.push((child, depth + 1));
            }
        }
    }

    let widest_picture = sized
        .iter()
        .filter(|node| node.height.is_some())
        .map(|node| node.width)
        .fold(0.0, f64::max);
    let widest = sized.iter().map(|node| node.width).fold(0.0, f64::max);

    let narrowest_kept = if widest_picture > 0.0 {
        widest_picture
    } else {
        widest
    };

    sized.retain(|node| node.width >= narrowest_kept);
    sized
}

pub(super) fn inset_size(node: &SizedNode) -> (f64, Option<f64>) {
    let inset = f64::from(MEDIA_INSET) * 2.0;

    if node.width <= inset {
        return (node.width, node.height);
    }

    let width = node.width - inset;
    (width, node.height.map(|height| height * width / node.width))
}

pub(super) fn write_media_sizes(out: &mut Out, block: &Block, inset: bool) {
    for node in &block.sized {
        write_media_size(out, node, inset);
    }
}

/// The width Discord gave a block's card, or none when the card only fills its row.
pub(super) fn card_width(block: &Block) -> Option<f64> {
    block
        .sized
        .iter()
        .find(|node| node.id == block.card)
        .map(|card| card.width)
}

/// Narrows a card and the pictures as wide as it, and leaves a small thumbnail as it is.
pub(super) fn write_card_sizes(out: &mut Out, block: &Block, inset: bool) {
    let widest = card_width(block).unwrap_or_default();

    for node in &block.sized {
        if node.width * 2.0 > widest {
            write_media_size(out, node, inset);
        }
    }
}

fn write_media_size(out: &mut Out, node: &SizedNode, inset: bool) {
    let properties = properties::current();

    let (width, height) = if inset {
        inset_size(node)
    } else {
        (node.width, node.height)
    };

    out.update(node.id, 1 + u16::from(height.is_some()));
    out.prop_number(properties.width, width);

    if let Some(height) = height {
        out.prop_number(properties.height, height);
    }
}

pub(super) fn wants_media_host(state: &Row, bubble: bool, name_inside: bool) -> bool {
    bubble
        && name_inside
        && state.header != 0
        && state.column != 0
        && state.column_children.contains(&state.header)
        && !state.blocks.is_empty()
        && state
            .blocks
            .iter()
            .all(|block| block.media || block.id == state.media_host)
}

pub(super) fn create_media_host(out: &mut Out, state: &mut Row) {
    let properties = properties::current();
    let node = tag_id();
    out.create(node, b"view", 2);
    out.prop_string(properties.direction, b"column");
    out.prop_string(properties.width, b"fill");

    let Some(index) = add_block(state, node, false) else {
        out.remove(&[node]);
        return;
    };

    state.blocks[index].parent = state.column;
    state.media_host = node;
}

pub(super) fn detach_media_host(state: &mut Row) -> i32 {
    let host = state.media_host;
    state.media_host = 0;
    state.blocks.retain(|block| block.id != host);
    host
}

pub(super) fn remove_media_host(out: &mut Out, host: i32) {
    if host != 0 {
        out.put_children(host, &[]);
        out.remove(&[host]);
    }
}

use super::PropertyOut;
use super::{
    AstralDecorationContext, AstralDecorator, AstralTag, Batch, Decorated, HashMap, Icons,
    MAX_DECORATED, MAX_TAGGED_CHILDREN, MAX_TAGS, Mutex, Op, Ordering, OsStrExt, Out, STAT_AUTHORS,
    STAT_TAGGED, STAT_WITH_CHANNEL, STAT_WITH_USER, TAG_BARS, TAG_ICON, TAG_ORIGINAL_POSTER,
    TAG_TEXT, TRACK_AUTHOR, TRACK_TIMESTAMP, Tags, TimePlacement, absorb_badge, author_of, c_int,
    current_channel, discord_children, field, find_string, kind_of, lock, note_unauthored,
    prefixed, properties, put_original_once, remove_tags, tag_id, with_backgrounds, with_decorated,
    with_tracked,
};

static ICONS: Mutex<(Icons, usize)> = Mutex::new((Vec::new(), 0));
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const MAX_ICON_FILE_BYTES: usize = 64 * 1024;
const ICON_CACHE_SIZE: usize = 8;
const ICON_TAG_SIZE: f64 = 16.0;
const MERGED_CHILDREN: usize = MAX_TAGGED_CHILDREN + MAX_TAGS;

pub(super) fn encode_base64(bytes: &[u8], into: &mut Vec<u8>) {
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        into.push(BASE64[(value >> 18) as usize & 63]);
        into.push(BASE64[(value >> 12) as usize & 63]);
        into.push(if chunk.len() > 1 {
            BASE64[(value >> 6) as usize & 63]
        } else {
            b'='
        });
        into.push(if chunk.len() > 2 {
            BASE64[value as usize & 63]
        } else {
            b'='
        });
    }
}

pub(super) fn encoded_icon(path: &[u8]) -> Option<Vec<u8>> {
    let data = std::fs::read(std::ffi::OsStr::from_bytes(path)).ok()?;

    if data.is_empty() || data.len() > MAX_ICON_FILE_BYTES {
        return None;
    }

    let webp = astral_base::bytes::contains(path, b".webp");

    let mut uri = if webp {
        b"data:image/webp;base64,".to_vec()
    } else {
        b"data:image/png;base64,".to_vec()
    };

    encode_base64(&data, &mut uri);
    Some(uri)
}

pub fn icon_uri(icon: &[u8]) -> Option<Vec<u8>> {
    let Some(path) = icon.strip_prefix(b"file://") else {
        return Some(icon.to_vec());
    };

    if let Some((_, uri)) = lock(&ICONS).0.iter().find(|(cached, _)| cached == path) {
        return Some(uri.clone());
    }

    let uri = encoded_icon(path)?;
    let mut icons = lock(&ICONS);
    let slot = icons.1 % ICON_CACHE_SIZE;
    icons.1 = icons.1.wrapping_add(1);
    let entry = (path.to_vec(), uri.clone());

    if slot < icons.0.len() {
        icons.0[slot] = entry;
    } else {
        icons.0.push(entry);
    }

    Some(uri)
}

pub(super) fn build_icon_tag(out: &mut Out, tag: &AstralTag, nodes: &mut Vec<i32>) -> i32 {
    let Some(uri) = icon_uri(field(&tag.icon)) else {
        return 0;
    };

    let properties = properties::current();
    let icon = tag_id();
    let action = field(&tag.action_id);
    let count = 6 + u16::from(tag.tint != 0) + if action.is_empty() { 0 } else { 2 };
    out.create(icon, b"image", count);
    out.prop_string(properties.uri, &uri);
    out.prop_number(properties.width, ICON_TAG_SIZE);
    out.prop_number(properties.height, ICON_TAG_SIZE);
    out.prop_string(properties.scale, b"fit");
    out.prop_number(properties.shrink, 0.0);

    if action.is_empty() {
        out.prop_bool(properties.accessibility_hidden, true);
    } else {
        out.prop_string(properties.accessibility_label, field(&tag.text));
        out.prop_string(properties.accessibility_id, action);
        out.prop_events(properties.on, b"press");
    }

    if tag.tint != 0 {
        out.prop_long(properties.tint, i64::from(tag.tint));
    }

    nodes.push(icon);
    icon
}

pub(super) fn build_bars_tag(out: &mut Out, tag: &AstralTag, nodes: &mut Vec<i32>) -> i32 {
    let properties = properties::current();
    let action = field(&tag.action_id);
    let label = field(&tag.text);
    let root = tag_id();
    out.create(root, b"view", if action.is_empty() { 8 } else { 11 });
    out.prop_string(properties.direction, b"row");
    out.prop_string(properties.align, b"end");
    out.prop_string(properties.justify, b"start");
    out.prop_number(properties.width, 9.6);
    out.prop_number(properties.height, 20.0);
    out.prop_number(properties.gap, 1.2);
    out.prop_quad(properties.padding, [0.0, 5.2, 0.0, 5.2]);

    if action.is_empty() {
        out.prop_bool(properties.accessibility_hidden, true);
    } else {
        out.prop_string(properties.role, b"button");
        out.prop_string(properties.accessibility_id, action);
        out.prop_string(properties.accessibility_label, label);
        out.prop_events(properties.on, b"press");
    }

    let frames = [(2.4, 2.4), (2.4, 6.0), (2.4, 9.6)];

    let colors = if tag.gradient_count >= 3 {
        tag.gradient
    } else {
        [tag.foreground, tag.foreground, tag.foreground]
    };

    let mut children = [0; 3];

    for index in 0..3 {
        let bar = tag_id();
        children[index] = bar;
        out.create(bar, b"view", 4);
        out.prop_number(properties.width, frames[index].0);
        out.prop_number(properties.height, frames[index].1);
        out.prop_long(properties.background, i64::from(colors[index]));
        out.prop_number(properties.radius, 0.5);
        nodes.push(bar);
    }

    out.put_children(root, &children);
    nodes.push(root);
    root
}

pub(crate) fn build_tag(out: &mut Out, tag: &AstralTag, nodes: &mut Vec<i32>) -> i32 {
    if tag.shape == TAG_ICON {
        return build_icon_tag(out, tag, nodes);
    }

    if tag.shape == TAG_BARS {
        return build_bars_tag(out, tag, nodes);
    }

    let properties = properties::current();
    let original_poster = tag.shape == TAG_ORIGINAL_POSTER;
    let plain = tag.shape == TAG_TEXT;
    let action = field(&tag.action_id);
    let text = field(&tag.text);
    let sheen = tag.sheen != 0 && tag.gradient_count >= 2 && !plain;
    let pill = tag_id();
    let pill_properties =
        if action.is_empty() { 6 } else { 9 } + u16::from(sheen) + u16::from(plain);
    out.create(pill, b"view", pill_properties);
    out.prop_string(properties.align, b"center");

    if plain {
        out.prop_number(properties.shrink, PLAIN_TAG_SHRINK);
    }

    if tag.gradient_count >= 2 && !plain {
        let count = tag.gradient_count.min(3) as usize;
        out.prop_gradient(properties.background_gradient, 90.0, &tag.gradient[..count]);
    } else {
        out.prop_long(
            properties.background,
            if plain { 0 } else { i64::from(tag.background) },
        );
    }

    out.prop_string(properties.direction, b"row");
    out.prop_number(properties.height, if original_poster { 16.0 } else { 18.0 });

    let inset = if plain {
        0.0
    } else if original_poster {
        5.0
    } else {
        4.0
    };

    out.prop_quad(properties.padding, [inset, 0.0, inset, 0.0]);
    out.prop_number(properties.radius, if original_poster { 8.0 } else { 4.0 });

    if sheen {
        out.prop_bool(properties.clip, true);
    }

    if !action.is_empty() {
        out.prop_string(properties.accessibility_id, action);
        out.prop_string(properties.accessibility_label, text);
        out.prop_events(properties.on, b"press");
    }

    let label = tag_id();
    out.create(
        label,
        b"text",
        if original_poster { 8 } else { 7 } + u16::from(plain),
    );

    if plain {
        out.prop_number(properties.shrink, PLAIN_TAG_SHRINK);
    }

    out.prop_long(properties.color, i64::from(tag.foreground));
    out.prop_number(
        properties.font_size,
        if original_poster { 10.0 } else { 12.0 },
    );
    out.prop_int(
        properties.font_weight,
        if original_poster {
            700
        } else if plain {
            500
        } else {
            600
        },
    );
    out.prop_number(
        properties.line_height,
        if original_poster { 13.0 } else { 16.0 },
    );
    out.prop_int(properties.max_lines, 1);
    out.prop_string(properties.text, text);
    out.prop_bool(properties.noto_fallback, true);

    if original_poster {
        out.prop_string(properties.text_transform, b"uppercase");
    }

    nodes.push(pill);
    nodes.push(label);

    if sheen {
        let font_size = if original_poster { 10.0 } else { 12.0 };
        let band = build_sheen(out, nodes);
        out.put_children(pill, &[label, band]);
        crate::tween::wire_tween_sweep(
            band,
            estimated_width(text, font_size, f64::from(inset)),
            SHEEN_WIDTH,
        );
    } else {
        out.put_children(pill, &[label]);
    }

    pill
}

pub(super) const SHEEN_WIDTH: f64 = 18.0;

pub(super) const PLAIN_TAG_SHRINK: f64 = 100.0;

pub(super) const SHEEN_STOPS: [u32; 3] = [0x00FF_FFFF, 0x66FF_FFFF, 0x00FF_FFFF];

pub(super) const GLYPH_WIDTH_RATIO: f64 = 0.62;

pub(super) fn estimated_width(text: &[u8], font_size: f64, inset: f64) -> f64 {
    let glyphs = String::from_utf8_lossy(text).chars().count() as f64;
    glyphs * font_size * GLYPH_WIDTH_RATIO + inset * 2.0
}

pub(super) fn build_sheen(out: &mut Out, nodes: &mut Vec<i32>) -> i32 {
    let properties = properties::current();
    let band = tag_id();
    out.create(band, b"view", 5);
    out.prop_bool(properties.absolute, true);
    out.prop_number(properties.width, SHEEN_WIDTH);
    out.prop_string(properties.height, b"fill");
    out.prop_gradient(properties.background_gradient, 90.0, &SHEEN_STOPS);
    out.prop_number(properties.translate_x, -SHEEN_WIDTH);
    nodes.push(band);
    band
}

pub unsafe fn wire_build_tag(out: *mut Out, tag: *const AstralTag, slot: *mut Decorated) -> i32 {
    let (Some(out), Some(tag), Some(slot)) =
        (unsafe { out.as_mut() }, unsafe { tag.as_ref() }, unsafe {
            slot.as_mut()
        })
    else {
        return 0;
    };

    let mut nodes = Vec::new();
    let root = build_tag(out, tag, &mut nodes);

    for node in nodes {
        let index = slot.count as usize;

        if index < slot.tags.len() {
            slot.tags[index] = node;
            slot.count += 1;
        }
    }

    root
}

pub(super) fn tag_signature(tags: &[AstralTag]) -> u64 {
    let bytes = unsafe {
        core::slice::from_raw_parts(tags.as_ptr().cast::<u8>(), core::mem::size_of_val(tags))
    };

    let hash = bytes
        .iter()
        .fold(1_469_598_103_934_665_603u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
        });
    hash ^ tags.len() as u64
}

pub(super) fn decorate_author(
    decorator: AstralDecorator,
    message: u64,
) -> Option<([AstralTag; MAX_TAGS], usize)> {
    let fallbacks = crate::runtime::runtime().busy_fallbacks();

    let context = AstralDecorationContext {
        prefix: c"message.author:".as_ptr(),
        message_id: message,
        user_id: author_of(message),
        channel_id: current_channel(),
    };

    let mut tags = [AstralTag::zeroed(); MAX_TAGS];
    let count = unsafe { decorator(&context, tags.as_mut_ptr(), MAX_TAGS) };
    STAT_AUTHORS.fetch_add(1, Ordering::Relaxed);

    if context.user_id == 0 {
        note_unauthored(message);
    } else {
        STAT_WITH_USER.fetch_add(1, Ordering::Relaxed);
    }

    if context.channel_id != 0 {
        STAT_WITH_CHANNEL.fetch_add(1, Ordering::Relaxed);
    }

    if count != 0 {
        STAT_TAGGED.fetch_add(1, Ordering::Relaxed);
    }

    if crate::runtime::runtime().busy_fallbacks() != fallbacks {
        return None;
    }

    Some((tags, count.min(MAX_TAGS)))
}

pub(super) fn put_tagged_children(out: &mut Out, parent: i32, children: &[i32], slot: &Tags) {
    let children: Vec<i32> = children
        .iter()
        .copied()
        .filter(|child| slot.absorbed == 0 || *child != slot.absorbed)
        .collect();
    keep_author_width(out, &children);
    let children = with_leading(&children, &slot.leading);
    let children = children.as_slice();
    let timestamp = timestamp_position(children);

    let after_time_row = if timestamp.is_none() {
        time_row_of(parent)
    } else {
        None
    };

    let own_trailing: &[i32] = if after_time_row.is_some() {
        &[]
    } else {
        &slot.trailing
    };

    let insert_at = timestamp.unwrap_or(children.len());
    let trailing_at = timestamp.map_or(children.len(), |position| position + 1);
    out.put_children(
        parent,
        &merged_children(children, insert_at, &slot.roots, trailing_at, own_trailing),
    );

    if let Some((row, row_children, time_at)) = after_time_row {
        out.put_children(
            row,
            &merged_children(
                &row_children,
                row_children.len(),
                &[],
                time_at + 1,
                &slot.trailing,
            ),
        );
    }
}

pub(super) fn keep_author_width(out: &mut Out, children: &[i32]) {
    let Some(author) = author_position(children).map(|position| children[position]) else {
        return;
    };

    out.update(author, 1);
    out.prop_number(properties::current().shrink, 0.0);
}

pub(super) fn with_leading(children: &[i32], leading: &[i32]) -> Vec<i32> {
    let author = author_position(children).unwrap_or(0);
    let mut merged = Vec::with_capacity(children.len() + leading.len());
    merged.extend_from_slice(&children[..author]);
    merged.extend_from_slice(leading);
    merged.extend_from_slice(&children[author..]);
    merged
}

pub(super) fn author_position(children: &[i32]) -> Option<usize> {
    with_tracked(|tracked| {
        children.iter().position(|node| {
            tracked
                .get(node)
                .is_some_and(|slot| slot.kind == TRACK_AUTHOR)
        })
    })
}

pub(super) fn timestamp_position(children: &[i32]) -> Option<usize> {
    with_tracked(|tracked| {
        children
            .iter()
            .position(|node| kind_of(tracked, *node) == TRACK_TIMESTAMP)
    })
}

pub(super) fn time_row_of(parent: i32) -> Option<(i32, Vec<i32>, usize)> {
    let row = crate::children::discord_parent(parent)?;
    let row_children = without_moved_times(row, &discord_children(row));
    let time_at = timestamp_position(&row_children)?;
    row_children
        .contains(&parent)
        .then_some((row, row_children, time_at))
}

pub(super) fn merged_children(
    children: &[i32],
    insert_at: usize,
    roots: &[i32],
    trailing_at: usize,
    trailing: &[i32],
) -> Vec<i32> {
    let mut merged = Vec::with_capacity(children.len() + roots.len() + trailing.len());

    for position in 0..=children.len() {
        if merged.len() >= MERGED_CHILDREN {
            break;
        }

        if position == insert_at {
            merged.extend_from_slice(roots);
        }

        if position == trailing_at {
            merged.extend_from_slice(trailing);
        }

        if let Some(node) = children.get(position) {
            merged.push(*node);
        }
    }

    merged
}

pub(super) fn write_tags(
    out: &mut Out,
    parent: i32,
    children: &[i32],
    tags: &[AstralTag],
    absorbed: i32,
    slot: &mut Tags,
) {
    remove_tags(out, slot);
    slot.signature = tag_signature(tags);
    slot.absorbed = absorbed;

    for tag in tags {
        let built = slot.nodes.len();
        let root = build_tag(out, tag, &mut slot.nodes);

        for node in &slot.nodes[built..] {
            crate::provenance::claim_made(*node, tag.owner, "astral.ui.decorate");
        }

        if root == 0 {
            continue;
        }

        if tag.leading != 0 {
            slot.leading.push(root);
        } else if tag.shape == TAG_TEXT || tag.trailing != 0 {
            slot.trailing.push(root);
        } else {
            slot.roots.push(root);
        }
    }

    put_tagged_children(out, parent, children, slot);
}

pub(super) fn decorated_slot(decorated: &mut HashMap<i32, Tags>, parent: i32) -> Option<&mut Tags> {
    if !decorated.contains_key(&parent) && decorated.len() >= MAX_DECORATED {
        return None;
    }

    Some(decorated.entry(parent).or_default())
}

pub(super) fn author_in(children: &[i32]) -> Option<u64> {
    with_tracked(|tracked| {
        children.iter().find_map(|node| {
            tracked
                .get(node)
                .filter(|slot| slot.kind == TRACK_AUTHOR)
                .map(|slot| slot.value)
        })
    })
}

pub(super) fn defer_author_tags(
    batch: &Batch,
    out: &mut Out,
    changed: &mut c_int,
    parent: i32,
    children: &[i32],
    message: u64,
) {
    with_decorated(|decorated| {
        let Some(slot) = decorated_slot(decorated, parent) else {
            return;
        };

        if slot.message == message {
            if !(slot.roots.is_empty() && slot.trailing.is_empty() && slot.leading.is_empty()) {
                put_original_once(out, batch.bytes, changed);
                put_tagged_children(out, parent, children, slot);
            }

            return;
        }

        slot.message = message;
        slot.signature = tag_signature(&[]);

        if !slot.nodes.is_empty() {
            put_original_once(out, batch.bytes, changed);
            remove_tags(out, slot);
            out.put_children(parent, children);
        }
    });
}

pub(super) fn decorate_tags(
    batch: &Batch,
    decorator: AstralDecorator,
    out: &mut Out,
    changed: &mut c_int,
) {
    let mut handled = Vec::new();

    for span in batch.spans {
        if span.op != Op::SetChildren
            || span.child_count == 0
            || span.child_count as usize > MAX_TAGGED_CHILDREN
        {
            continue;
        }

        let children = batch.children(span, MAX_TAGGED_CHILDREN);

        let Some(message) = author_in(&children) else {
            continue;
        };

        handled.push(span.id);
        apply_author_tags(batch, decorator, out, changed, span.id, &children, message);
    }

    for (parent, message) in recycled_authors(batch, &handled) {
        let children = discord_children(parent);

        if children.is_empty() || children.len() > MAX_TAGGED_CHILDREN {
            continue;
        }

        apply_author_tags(batch, decorator, out, changed, parent, &children, message);
    }
}

pub(super) fn recycled_authors(batch: &Batch, handled: &[i32]) -> Vec<(i32, u64)> {
    let accessibility = properties::current().accessibility_id;
    let mut recycled = Vec::new();

    for span in batch.spans.iter().filter(|span| span.op == Op::Update) {
        let Some(message) = find_string(batch.bytes, span, accessibility)
            .and_then(|text| prefixed(text, b"message.author:"))
        else {
            continue;
        };

        let parent = crate::children::wire_discord_parent(span.id);

        if parent == 0 || handled.contains(&parent) {
            continue;
        }

        let stale = with_decorated(|decorated| {
            decorated
                .get(&parent)
                .is_some_and(|slot| slot.message != message)
        });

        if stale {
            recycled.push((parent, message));
        }
    }

    recycled
}

pub(super) fn without_moved_times(parent: i32, children: &[i32]) -> Vec<i32> {
    let moved: Vec<i32> = with_backgrounds(|backgrounds| {
        backgrounds
            .rows
            .values()
            .filter(|state| {
                state.time_parent == parent
                    && state.timestamp != 0
                    && state.time_shown != TimePlacement::Header
            })
            .map(|state| state.timestamp)
            .collect()
    });
    children
        .iter()
        .copied()
        .filter(|child| !moved.contains(child))
        .collect()
}

pub(super) fn apply_author_tags(
    batch: &Batch,
    decorator: AstralDecorator,
    out: &mut Out,
    changed: &mut c_int,
    parent: i32,
    children: &[i32],
    message: u64,
) {
    let children = &without_moved_times(parent, children);

    let Some((tags, count)) = decorate_author(decorator, message) else {
        defer_author_tags(batch, out, changed, parent, children, message);
        return;
    };

    let mut tags = tags;
    let absorbed = absorb_badge(children, &mut tags[..count]);
    let tags = &tags[..count];
    with_decorated(|decorated| {
        let Some(slot) = decorated_slot(decorated, parent) else {
            return;
        };

        slot.message = message;

        if tags.is_empty() && slot.nodes.is_empty() {
            slot.signature = tag_signature(&[]);
            return;
        }

        put_original_once(out, batch.bytes, changed);

        if tags.is_empty() {
            remove_tags(out, slot);
            slot.signature = tag_signature(&[]);
            out.put_children(parent, children);
            return;
        }

        if !(slot.roots.is_empty() && slot.trailing.is_empty())
            && tag_signature(tags) == slot.signature
        {
            put_tagged_children(out, parent, children, slot);
            return;
        }

        write_tags(out, parent, children, tags, absorbed, slot);
    });
}

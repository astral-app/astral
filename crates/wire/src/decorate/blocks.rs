use super::{
    AstralMessageBackgroundContext, AstralMessageBackgroundDecorator, AstralMessageBackgroundStyle,
    BACKGROUND_DECORATOR, BUBBLE_CHILDREN, Backgrounds, Batch, Block, CONTENT_PREFIX, HashMap,
    LateBlockKind, MEDIA_BLOCK_PADDING, MEDIA_SIZE_NODES, Op, Out, ReplyPlacement, Row, Span,
    TimePlacement, ancestor_row, apply_background_style, bubble_properties, c_int,
    clear_column_paint, color_property, find_string, forget_block, full_width_media, has_property,
    header_is_current, is_sticker_node, known_parent_of, loses_content_identifier, mergeable,
    number_property, properties, property_cursor, put_original_once, quad_property,
    release_moved_header, remember_known_header, string_is, wire_mark_refresh_busy,
    write_bubble_update, write_quote_move,
};

const BUBBLE_BLOCKS: usize = 6;
const DARK_LUMA: u32 = 64;
const LUMA_SCALE: u32 = 1000;
const LUMA_BLUE: u32 = 114;
const LUMA_GREEN: u32 = 587;
const LUMA_RED: u32 = 299;
const OPAQUE_ALPHA: u32 = 0xFF;

pub(super) fn add_block(state: &mut Row, id: i32, media: bool) -> Option<usize> {
    if let Some(index) = state.blocks.iter().position(|block| block.id == id) {
        return Some(index);
    }

    if state.blocks.len() >= BUBBLE_BLOCKS {
        return None;
    }

    state.blocks.push(Block {
        id,
        media,
        padding: MEDIA_BLOCK_PADDING,
        ..Block::default()
    });
    Some(state.blocks.len() - 1)
}

pub(super) fn is_dark_opaque(color: u32) -> bool {
    let red = (color >> 16) & 0xFF;
    let green = (color >> 8) & 0xFF;
    let blue = color & 0xFF;
    color >> 24 == OPAQUE_ALPHA
        && red * LUMA_RED + green * LUMA_GREEN + blue * LUMA_BLUE < DARK_LUMA * LUMA_SCALE
}

pub(super) fn remember_default_accent(batch: &Batch, block: &mut Block) {
    let properties = properties::current();
    block.accent = 0;
    let mut node = block.card;

    for _ in 0..2 {
        node = batch.child_of(node, 0);

        let Some(creation) = batch.creation(node) else {
            return;
        };

        match number_property(batch.bytes, creation, properties.width) {
            Some(width) if width <= 6.0 => {}
            _ => continue,
        }

        let Some(color) = color_property(batch.bytes, creation, properties.background)
            .filter(|color| is_dark_opaque(*color))
        else {
            return;
        };

        block.accent = node;
        block.accent_color = color;
        return;
    }
}

pub(super) fn remember_block_children(batch: &Batch, block: &mut Block) {
    let properties = properties::current();

    let children = match batch.list(block.id) {
        Some(list) => batch.children(list, list.child_count as usize),
        None if block.children.is_empty() => crate::children::discord_children(block.id),
        None => return,
    };

    block.children.clear();
    block.wide = false;
    block.has_content = !children.is_empty();

    for (position, node) in children.into_iter().enumerate() {
        if block.children.len() >= BUBBLE_CHILDREN {
            break;
        }

        let creation = batch.creation(node);
        let card_color = creation
            .and_then(|creation| color_property(batch.bytes, creation, properties.background));

        if block.media
            && position == 0
            && let Some(card_color) = card_color.filter(|color| *color != 0)
        {
            block.card = node;
            block.card_color = card_color;
            block.card_radius = creation
                .and_then(|creation| number_property(batch.bytes, creation, properties.radius))
                .unwrap_or(0.0);
            remember_default_accent(batch, block);
            return;
        }

        if block.media
            && !creation
                .is_some_and(|creation| string_is(batch.bytes, creation, properties.width, b"fill"))
        {
            continue;
        }

        block.wide |= !block.media && holds_code(batch, node);
        block.children.push(node);
    }
}

pub(super) const VOICE_PLAYER_DEPTH: usize = 6;

pub(super) const VOICE_IDENTIFIERS: [&[u8]; 2] = [b"Play", b"Pause"];

pub(super) const VOICE_LABEL: &[u8] = b"Voice Message";

pub(super) fn holds_voice_player(batch: &Batch, node: i32) -> bool {
    let properties = properties::current();
    let mut queue = vec![(node, 0)];
    let mut cursor = 0;

    while cursor < queue.len() && cursor < MEDIA_SIZE_NODES {
        let (current, depth) = queue[cursor];
        cursor += 1;

        if let Some(creation) = batch.creation(current) {
            let identifier = find_string(batch.bytes, creation, properties.accessibility_id);
            let label = find_string(batch.bytes, creation, properties.accessibility_label);

            if identifier.is_some_and(|id| VOICE_IDENTIFIERS.contains(&id))
                || label == Some(VOICE_LABEL)
            {
                return true;
            }
        }

        if depth < VOICE_PLAYER_DEPTH
            && let Some(list) = batch.list(current)
        {
            queue.extend(
                (0..list.child_count).map(|position| (batch.child(list, position), depth + 1)),
            );
        }
    }

    false
}

pub(super) fn holds_code(batch: &Batch, node: i32) -> bool {
    let is_code = |id: i32| match batch.creation(id) {
        Some(creation) => crate::code_blocks::is_code_block(batch.bytes, creation),
        None => crate::code_blocks::is_known_code_block(id),
    };

    is_code(node)
        || batch.list(node).is_some_and(|list| {
            (0..list.child_count).any(|position| is_code(batch.child(list, position)))
        })
}

pub(super) fn find_block(state: &Row, id: i32) -> Option<Block> {
    state.blocks.iter().find(|block| block.id == id).cloned()
}

pub(super) fn mark_sticker_block(batch: &Batch, state: &mut Row, id: i32) {
    let media_node = batch
        .creation(id)
        .is_some_and(|span| is_sticker_node(batch, span));

    if let Some(block) = state.blocks.iter_mut().find(|block| block.id == id) {
        block.sticker = true;
        block.media_node |= media_node;
    }
}

pub(super) fn text_block(state: &Row) -> Option<Block> {
    state
        .blocks
        .iter()
        .find(|block| !block.media && !block.sticker)
        .cloned()
}

pub(super) fn has_ancestor(links: &HashMap<i32, i32>, id: i32, ancestor: i32) -> bool {
    let mut node = id;

    for _ in 0..24 {
        if node == 0 {
            return false;
        }

        if node == ancestor {
            return true;
        }

        node = known_parent_of(links, node);
    }

    false
}

pub(super) fn block_column(links: &HashMap<i32, i32>, state: &Row, id: i32) -> i32 {
    if state.column != 0 && has_ancestor(links, id, state.column) {
        return state.column;
    }

    known_parent_of(links, id)
}

pub(super) fn inside_reply(links: &HashMap<i32, i32>, state: &Row, id: i32) -> bool {
    state.reply_bar != 0
        && (has_ancestor(links, id, state.reply_bar) || has_ancestor(links, state.reply_bar, id))
}

pub(super) fn remember_block(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    state: &mut Row,
    id: i32,
    media: bool,
) {
    if inside_reply(links, state, id) {
        return;
    }

    let voice = media && holds_voice_player(batch, id);
    let media = media && !voice;
    let text = text_block(state);

    if media
        && text
            .as_ref()
            .is_some_and(|block| has_ancestor(links, block.id, id))
    {
        return;
    }

    let Some(index) = add_block(state, id, media) else {
        return;
    };

    let properties = properties::current();

    if media
        && let Some(quad) = batch
            .creation(id)
            .and_then(|creation| quad_property(batch.bytes, creation, properties.padding))
    {
        state.blocks[index].padding = quad;
    }

    if media
        && let Some(quad) = batch
            .creation(id)
            .and_then(|creation| quad_property(batch.bytes, creation, properties.margin))
    {
        state.blocks[index].margin = quad;
    }

    remember_block_children(batch, &mut state.blocks[index]);
    state.blocks[index].sticker |= voice;

    if media {
        state.blocks[index].sized = full_width_media(batch, id);
    }

    let primary = !media && text.is_none_or(|block| block.id == id);

    let column = if primary {
        known_parent_of(links, id)
    } else {
        block_column(links, state, id)
    };

    state.blocks[index].parent = column;

    if column != 0 && (state.column == 0 || primary || state.column == column) {
        if column != state.column {
            state.column = column;
            state.column_flex = None;
            state.column_fill = None;

            for block in &mut state.blocks {
                if has_ancestor(links, block.id, column) {
                    block.parent = column;
                }
            }
        }

        if let Some(creation) = batch.creation(column) {
            state.column_flex = number_property(batch.bytes, creation, properties.flex);
            state.column_fill = Some(string_is(batch.bytes, creation, properties.width, b"fill"));
        }
    }
}

pub(super) fn replace_text_block(state: &mut Row, id: i32) {
    let Some(index) = state
        .blocks
        .iter()
        .position(|block| !block.media && block.id != id)
    else {
        return;
    };

    if state.quoted_in == state.blocks[index].id {
        state.quoted_in = id;
    }

    state.blocks[index] = Block {
        id,
        ..Block::default()
    };

    if state.shown_blocks > index {
        state.shown_blocks = index;
    }
}

pub(super) fn bubble_late_blocks(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    backgrounds: &mut Backgrounds,
    blocks: &[i32],
    kind: LateBlockKind,
    out: &mut Out,
    changed: &mut c_int,
) {
    for block in blocks.iter().copied().filter(|block| *block != 0) {
        let Some(row) = ancestor_row(&backgrounds.rows, links, block) else {
            continue;
        };

        let Backgrounds { rows, inside } = backgrounds;

        let Some(state) = rows.get_mut(&row) else {
            continue;
        };

        if matches!(kind, LateBlockKind::Content) {
            replace_text_block(state, block);
        }

        remember_block(
            batch,
            links,
            state,
            block,
            matches!(kind, LateBlockKind::Media),
        );

        if matches!(kind, LateBlockKind::Sticker) {
            mark_sticker_block(batch, state, block);
        }

        let header = state.header;

        if !header_is_current(state) {
            state.header = 0;
            remember_known_header(batch, links, state);
        }

        let moved = state.header != header;

        if moved && state.name_shown {
            put_original_once(out, batch.bytes, changed);
            release_moved_header(out, state, inside, header);
        }

        if !state.bubble || moved {
            if state.has_original {
                apply_background_style(out, state, inside, Some(batch.bytes), changed);
            }

            continue;
        }

        if state.shown_blocks == state.blocks.len() {
            continue;
        }

        put_original_once(out, batch.bytes, changed);
        let merged = mergeable(state, true, state.header == 0 || state.name_shown);
        let (color, radius) = (state.applied_color, state.applied_radius);
        write_bubble_update(out, state, true, merged, color, radius);
        state.shown_blocks = state.blocks.len();

        if state.reply_shown == ReplyPlacement::Inside
            && let Some(quoted) = find_block(state, state.quoted_in)
        {
            write_quote_move(out, state, &quoted, true, state.applied_radius);
        }
    }
}

pub(super) fn refilled_text_blocks(
    batch: &Batch,
    rows: &HashMap<i32, Row>,
    handled: &[i32],
) -> Vec<i32> {
    batch
        .spans
        .iter()
        .filter(|span| {
            span.op == Op::SetChildren && span.child_count > 0 && !handled.contains(&span.id)
        })
        .map(|span| span.id)
        .filter(|id| {
            rows.values().any(|state| {
                state.has_original
                    && !state.bubble
                    && !has_block_content(state)
                    && state
                        .blocks
                        .iter()
                        .any(|block| block.id == *id && !block.media)
            })
        })
        .collect()
}

pub(super) fn holds_live_children(block: &Block) -> bool {
    !block.media && !crate::children::discord_children(block.id).is_empty()
}

pub(super) fn has_block_content(state: &Row) -> bool {
    state.blocks.iter().any(|block| {
        block.has_content
            || !block.children.is_empty()
            || block.card != 0
            || holds_live_children(block)
    })
}

pub(super) fn background_style(state: &Row) -> Option<(c_int, AstralMessageBackgroundStyle)> {
    let mut style = AstralMessageBackgroundStyle::default();

    let Some(decorator) = BACKGROUND_DECORATOR.get::<AstralMessageBackgroundDecorator>() else {
        return Some((0, style));
    };

    let context = AstralMessageBackgroundContext {
        message_id: state.message,
        user_id: state.user,
        channel_id: state.channel,
    };

    let result = unsafe { decorator(&context, &mut style) };

    if result < 0 {
        wire_mark_refresh_busy();
        return None;
    }

    Some((result, style))
}

pub(super) fn span_sets(bytes: &[u8], span: &Span, wanted: u16) -> bool {
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            return false;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted {
            return true;
        }

        cursor.skip_value(tag, 0);
    }

    false
}

pub(super) fn release_reused_blocks(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    out: &mut Out,
    changed: &mut c_int,
) {
    let properties = properties::current();

    for span in batch.spans.iter().filter(|span| span.op == Op::Update) {
        if !span_sets(batch.bytes, span, properties.accessibility_id) {
            continue;
        }

        if find_string(batch.bytes, span, properties.accessibility_id)
            .is_some_and(|identifier| identifier.starts_with(CONTENT_PREFIX))
        {
            continue;
        }

        for state in backgrounds.rows.values_mut() {
            let Some(index) = state.blocks.iter().position(|block| block.id == span.id) else {
                continue;
            };

            state.blocks.remove(index);
            state.shown_blocks = state.shown_blocks.min(state.blocks.len());
            let reset: Vec<u16> = [properties.background, properties.radius, properties.padding]
                .into_iter()
                .filter(|property| !span_sets(batch.bytes, span, *property))
                .collect();

            if reset.is_empty() {
                continue;
            }

            put_original_once(out, batch.bytes, changed);
            out.update(span.id, reset.len() as u16);

            for property in reset {
                out.prop_unset(property);
            }
        }
    }
}

pub(super) fn prune_detached_blocks(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    out: &mut Out,
    changed: &mut c_int,
) {
    for state in backgrounds
        .rows
        .values_mut()
        .filter(|state| state.column != 0)
    {
        let Some(list) = batch.list(state.column) else {
            continue;
        };

        let children = batch.children(list, usize::MAX);
        let (column, host) = (state.column, state.media_host);
        let known: Vec<i32> = state
            .column_children
            .iter()
            .copied()
            .chain(
                state
                    .blocks
                    .iter()
                    .filter(|block| block.parent == column)
                    .map(|block| block.id),
            )
            .filter(|node| *node != host)
            .collect();

        if !known.is_empty() && !known.iter().any(|node| children.contains(node)) {
            if state.merged {
                put_original_once(out, batch.bytes, changed);
                clear_column_paint(out, column);
            }

            state
                .blocks
                .retain(|block| block.parent != column || block.id == host);
            forget_column(state);
            state.quoted_in = 0;
            state.shown_blocks = state.shown_blocks.min(state.blocks.len());
            continue;
        }

        let detached = |block: &Block| {
            block.parent == column && block.id != host && !children.contains(&block.id)
        };

        if !state.blocks.iter().any(detached) {
            continue;
        }

        if state
            .blocks
            .iter()
            .any(|block| detached(block) && !block.media)
        {
            state.name_shown = false;
            state.time_shown = TimePlacement::Header;
        }

        state.blocks.retain(|block| !detached(block));

        if !state.blocks.iter().any(|block| block.id == state.quoted_in) {
            state.quoted_in = 0;
        }

        state.shown_blocks = state.shown_blocks.min(state.blocks.len());
    }
}

pub(super) fn forget_column(state: &mut Row) {
    state.column = 0;
    state.column_children.clear();
    state.column_flex = None;
    state.column_fill = None;
    state.merged = false;
    state.name_shown = false;
    state.time_shown = TimePlacement::Header;
    state.media_host = 0;
    state.header = 0;
}

pub(super) fn forget_untagged_blocks(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    out: &mut Out,
    changed: &mut c_int,
) {
    for span in batch
        .spans
        .iter()
        .filter(|span| loses_content_identifier(batch, span))
    {
        let text_block = backgrounds.rows.values().any(|state| {
            state
                .blocks
                .iter()
                .any(|block| block.id == span.id && !block.media)
        });

        if !text_block {
            continue;
        }

        let kept: Vec<u16> = bubble_properties()
            .into_iter()
            .filter(|property| has_property(batch.bytes, span, *property))
            .collect();
        forget_block(batch, backgrounds, span.id, &kept, out, changed);
    }
}

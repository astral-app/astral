use super::{
    Backgrounds, Batch, CONTENT_PREFIX, HashMap, HashSet, LateBlockKind, LateBlocks, MAX_DECORATED,
    NO_PADDING, Op, Out, ReplyPlacement, Row, Span, TimePlacement, bubble_late_blocks, c_int,
    can_move_time, color_property, detach_media_host, find_block, find_string, grouped_corners,
    has_property, keep_quotes_inside, known_parent_of, listed_header, number_property, properties,
    publish_times, put_original_once, quad_property, reapply_times, refilled_text_blocks,
    refresh_time_texts, release_quote_box, release_reused_blocks, remove_media_host, text_block,
    track_inside, untrack_inside, wanted_inner_padding, with_backgrounds, write_avatar_shift,
    write_background_update, write_bubble_update, write_column_layout, write_corners,
    write_host_layout, write_inner_padding, write_quote_move, write_surface,
    write_time_parent_layout,
};

pub(super) fn parent_in(links: &HashMap<i32, i32>, id: i32) -> i32 {
    if id == 0 {
        return 0;
    }

    links.get(&id).copied().unwrap_or(0)
}

pub(super) fn known_parent(links: &HashMap<i32, i32>, id: i32) -> i32 {
    match parent_in(links, id) {
        0 if id != 0 => crate::children::wire_discord_parent(id),
        parent => parent,
    }
}

pub(super) fn ancestor_row(
    rows: &HashMap<i32, Row>,
    links: &HashMap<i32, i32>,
    block: i32,
) -> Option<i32> {
    let mut node = known_parent(links, block);

    for _ in 0..24 {
        if node == 0 {
            return None;
        }

        if rows.contains_key(&node) {
            return Some(node);
        }

        if let Some(row) = row_for_column(rows, node) {
            return Some(row);
        }

        node = known_parent(links, node);
    }

    None
}

pub(super) fn row_for_node(links: &HashMap<i32, i32>, rows: &HashSet<i32>, mut id: i32) -> i32 {
    for _ in 0..24 {
        if id == 0 {
            break;
        }

        if rows.contains(&id) {
            return id;
        }

        id = known_parent_of(links, id);
    }

    0
}

pub(super) fn capture_original(batch: &Batch, creation: Option<&Span>, state: &mut Row) {
    let properties = properties::current();
    state.original_color = creation
        .and_then(|creation| color_property(batch.bytes, creation, properties.background))
        .unwrap_or(0);
    state.original_radius = creation
        .and_then(|creation| number_property(batch.bytes, creation, properties.radius))
        .unwrap_or(0.0);
    state.inner = batch.child_of(state.id, 0);
    state.inner_padding = batch
        .creation(state.inner)
        .and_then(|inner| quad_property(batch.bytes, inner, properties.padding))
        .unwrap_or(NO_PADDING);
    state.has_original = true;
}

pub(super) fn host_row(backgrounds: &Backgrounds, parent: i32) -> Option<i32> {
    backgrounds.inside.iter().copied().find(|row| {
        backgrounds
            .rows
            .get(row)
            .is_some_and(|state| state.quoted_in == parent)
    })
}

pub unsafe fn wire_write_host_layout(out: *mut Out, parent: i32) -> c_int {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return 0;
    };

    with_backgrounds(|backgrounds| {
        let Some(state) = host_row(backgrounds, parent).and_then(|row| backgrounds.rows.get(&row))
        else {
            return 0;
        };

        let Some(text) = find_block(state, parent) else {
            return 0;
        };

        write_host_layout(out, state, &text);
        1
    })
}

pub(super) fn row_for_column(rows: &HashMap<i32, Row>, column: i32) -> Option<i32> {
    if column == 0 {
        return None;
    }

    rows.values()
        .find(|state| state.column == column)
        .map(|state| state.id)
}

pub(super) fn restore_recycled_row(
    batch: &Batch,
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    changed: &mut c_int,
) {
    put_original_once(out, batch.bytes, changed);

    if state.quote_box != 0 {
        match find_block(state, state.quoted_in) {
            Some(quoted) => write_quote_move(out, state, &quoted, false, state.applied_radius),
            None => release_quote_box(out, state),
        }
    }

    state.name_shown = false;
    state.time_shown = TimePlacement::Header;

    if let Some(text) = text_block(state).filter(|text| batch.list(text.id).is_none()) {
        write_host_layout(out, state, &text);
    }

    if state.column != 0 && batch.list(state.column).is_none() {
        write_column_layout(out, state);
    }

    if can_move_time(state) && batch.list(state.time_parent).is_none() {
        write_time_parent_layout(out, state);
    }

    let host = detach_media_host(state);
    clear_bubble_style(out, state, inside, changed);
    remove_media_host(out, host);
    reset_bubble_nodes(state, inside);
}

pub(super) fn reset_bubble_nodes(state: &mut Row, inside: &mut Vec<i32>) {
    state.blocks.clear();
    state.shown_blocks = 0;
    state.column = 0;
    state.reply = 0;
    state.bubble = false;
    state.reply_shown = ReplyPlacement::Above;
    state.reply_width_fill = false;
    state.column_flex = None;
    state.column_fill = None;
    state.reply_bar = 0;
    state.quoted_in = 0;
    state.quote_box = 0;
    state.media_host = 0;
    state.header = 0;
    state.timestamp = 0;
    state.time_parent = 0;
    state.time_parent_children.clear();
    state.column_children.clear();
    state.name_shown = false;
    state.time_shown = TimePlacement::Header;
    state.avatar = 0;
    state.avatar_shifted = false;
    state.corners = -1;
    track_inside(inside, state, false);
}

pub(super) fn clear_bubble_style(
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    changed: &mut c_int,
) {
    if state.bubble || state.merged {
        write_bubble_update(out, state, false, false, 0, 0.0);
        write_inner_padding(out, state);
    }

    if state.avatar_shifted {
        write_avatar_shift(out, state, false);
    }

    write_background_update(out, state.id, state.original_color, state.original_radius);
    track_inside(inside, state, false);
    *changed = 1;
}

pub(super) const BUBBLE_PROPERTIES: usize = 9;

pub(super) fn bubble_properties() -> [u16; BUBBLE_PROPERTIES] {
    let properties = properties::current();
    [
        properties.background,
        properties.radius,
        properties.padding,
        properties.margin,
        properties.width,
        properties.radius_top_left,
        properties.radius_top_right,
        properties.radius_bottom_left,
        properties.radius_bottom_right,
    ]
}

pub(super) fn forget_block(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    id: i32,
    kept: &[u16],
    out: &mut Out,
    changed: &mut c_int,
) {
    for state in backgrounds.rows.values_mut() {
        let Some(index) = state.blocks.iter().position(|block| block.id == id) else {
            continue;
        };

        state.blocks.remove(index);
        state.shown_blocks = state.shown_blocks.min(state.blocks.len());

        if state.quoted_in == id {
            state.quoted_in = 0;
        }

        let cleared: Vec<u16> = bubble_properties()
            .into_iter()
            .filter(|property| !kept.contains(property))
            .collect();

        if cleared.is_empty() {
            continue;
        }

        put_original_once(out, batch.bytes, changed);
        let width = properties::current().width;
        out.update(id, cleared.len() as u16);

        for property in cleared {
            if property == width {
                out.prop_string(width, b"fill");
            } else {
                out.prop_unset(property);
            }
        }

        *changed = 1;
    }
}

pub(super) fn forget_removed_rows(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    out: &mut Out,
    changed: &mut c_int,
) {
    for removed in crate::children::removed_descendants().iter().copied() {
        if backgrounds.rows.remove(&removed).is_some() {
            untrack_inside(&mut backgrounds.inside, removed);
        }
    }

    for span in batch.spans.iter().filter(|span| span.op == Op::Remove) {
        for position in 0..span.child_count {
            let id = batch.child(span, position);

            if batch.creation(id).is_some() {
                continue;
            }

            if let Some(mut state) = backgrounds.rows.remove(&id) {
                put_original_once(out, batch.bytes, changed);
                clear_bubble_style(out, &mut state, &mut backgrounds.inside, changed);
                untrack_inside(&mut backgrounds.inside, id);
            }

            forget_block(batch, backgrounds, id, &[], out, changed);
        }
    }
}

pub(super) fn loses_content_identifier(batch: &Batch, span: &Span) -> bool {
    let identifier = properties::current().accessibility_id;
    span.op == Op::Update
        && has_property(batch.bytes, span, identifier)
        && !find_string(batch.bytes, span, identifier)
            .is_some_and(|text| text.starts_with(CONTENT_PREFIX))
}

pub(super) fn clear_column_paint(out: &mut Out, column: i32) {
    let properties = properties::current();
    out.update(column, 7);
    out.prop_bool(properties.clip, false);
    out.prop_long(properties.background, 0);
    out.prop_number(properties.radius, 0.0);
    out.prop_unset(properties.radius_top_left);
    out.prop_unset(properties.radius_top_right);
    out.prop_unset(properties.radius_bottom_left);
    out.prop_unset(properties.radius_bottom_right);
}

pub(super) fn remember_inner_views(batch: &Batch, rows: &mut HashMap<i32, Row>) {
    let padding = properties::current().padding;

    for span in batch
        .spans
        .iter()
        .filter(|span| span.op == Op::SetChildren && span.child_count > 0)
    {
        let Some(state) = rows.get_mut(&span.id).filter(|state| state.has_original) else {
            continue;
        };

        let inner = batch.child(span, 0);

        if inner == state.inner {
            continue;
        }

        let Some(creation) = batch.creation(inner) else {
            continue;
        };

        state.inner = inner;
        state.inner_padding = quad_property(batch.bytes, creation, padding).unwrap_or(NO_PADDING);
        state.inner_applied = None;
    }
}

pub(super) fn follow_inner_padding(batch: &Batch, rows: &mut HashMap<i32, Row>) {
    let padding = properties::current().padding;

    for span in batch.spans.iter().filter(|span| span.op == Op::Update) {
        let Some(quad) = quad_property(batch.bytes, span, padding) else {
            continue;
        };

        for state in rows.values_mut().filter(|state| state.inner == span.id) {
            state.inner_padding = quad;
            state.inner_applied = None;
        }
    }
}

pub(super) fn listed_children(batch: &Batch) -> Vec<Vec<i32>> {
    batch
        .spans
        .iter()
        .filter_map(|span| match Op::parse(span.op) {
            Some(Op::SetChildren) => Some(batch.children(span, span.child_count as usize)),
            Some(Op::EditChildren) => Some(crate::children::discord_children(span.id)),
            _ => None,
        })
        .filter(|children| children.len() >= 2)
        .collect()
}

pub(super) fn group_rows(
    batch: &Batch,
    rows: &mut HashMap<i32, Row>,
    out: &mut Out,
    changed: &mut c_int,
) {
    remember_inner_views(batch, rows);

    for children in listed_children(batch) {
        let mut previous = false;

        for (position, &id) in children.iter().enumerate() {
            let Some(header) = listed_header(rows, id) else {
                previous = false;
                continue;
            };

            let next = children
                .get(position + 1)
                .and_then(|&below| listed_header(rows, below));
            let start = !previous || header != 0;
            let end = next.is_none_or(|header| header != 0);
            previous = true;

            let Some(state) = rows.get_mut(&id) else {
                continue;
            };

            state.group_start = start;
            state.group_end = end;
            let corners = grouped_corners(state);

            if !state.bubble {
                state.corners = corners;
                continue;
            }

            if corners == state.corners && wanted_inner_padding(state) == state.inner_applied {
                continue;
            }

            put_original_once(out, batch.bytes, changed);

            if corners != state.corners {
                state.corners = corners;
                write_corners(out, state, true, state.applied_radius);
                write_surface(out, state, true);
            }

            write_inner_padding(out, state);
        }
    }
}

pub(super) fn row_state(rows: &mut HashMap<i32, Row>, id: i32) -> Option<&mut Row> {
    if id == 0 {
        return None;
    }

    if !rows.contains_key(&id) && rows.len() >= MAX_DECORATED {
        let evicted = rows
            .iter()
            .find(|(_, state)| !state.has_original)
            .map(|(key, _)| *key)?;
        rows.remove(&evicted);
    }

    Some(rows.entry(id).or_insert_with(|| Row {
        id,
        corners: -1,
        group_end: true,
        group_start: true,
        ..Row::default()
    }))
}

pub(super) fn finish_backgrounds(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    links: &HashMap<i32, i32>,
    blocks: &LateBlocks<'_>,
    out: &mut Out,
    changed: &mut c_int,
) {
    release_reused_blocks(batch, backgrounds, out, changed);
    bubble_late_blocks(
        batch,
        links,
        backgrounds,
        blocks.contents,
        LateBlockKind::Content,
        out,
        changed,
    );
    let refilled = refilled_text_blocks(batch, &backgrounds.rows, blocks.contents);
    bubble_late_blocks(
        batch,
        links,
        backgrounds,
        &refilled,
        LateBlockKind::Content,
        out,
        changed,
    );
    bubble_late_blocks(
        batch,
        links,
        backgrounds,
        blocks.media,
        LateBlockKind::Media,
        out,
        changed,
    );
    bubble_late_blocks(
        batch,
        links,
        backgrounds,
        blocks.stickers,
        LateBlockKind::Sticker,
        out,
        changed,
    );
    keep_quotes_inside(batch, backgrounds, out, changed);
    group_rows(batch, &mut backgrounds.rows, out, changed);
    forget_removed_rows(batch, backgrounds, out, changed);
    let mut retimed = refresh_time_texts(batch, backgrounds);

    for message in publish_times(backgrounds) {
        if !retimed.contains(&message) {
            retimed.push(message);
        }
    }

    reapply_times(&retimed, batch.bytes, out, changed);
}

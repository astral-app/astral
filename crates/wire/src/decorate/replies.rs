use super::{
    BUBBLE_CHILDREN, Batch, NO_PADDING, Out, ReplyPlacement, Row, Span, TimePlacement, find_block,
    properties, quad_property, release_quote_box, shows_inside, string_is, text_block,
    track_inside, type_is, write_preview_style, write_quote_move,
};

pub(super) const HIGHLIGHT_DEPTH: usize = 4;

pub(super) fn view_with_direction(batch: &Batch, node: i32, direction: &[u8]) -> bool {
    let properties = properties::current();
    batch.creation(node).is_some_and(|creation| {
        type_is(batch.bytes, creation, b"view")
            && string_is(batch.bytes, creation, properties.direction, direction)
    })
}

pub(super) fn column_among_first(batch: &Batch, parent: i32) -> Option<i32> {
    (0..2)
        .map(|position| batch.child_of(parent, position))
        .find(|node| view_with_direction(batch, *node, b"column"))
}

pub(super) fn only_child(batch: &Batch, node: i32) -> Option<i32> {
    batch
        .list(node)
        .filter(|list| list.child_count == 1)
        .map(|list| batch.child(list, 0))
}

pub(super) fn highlight_body(batch: &Batch, row: i32) -> Option<i32> {
    let mut node = row;

    for _ in 0..HIGHLIGHT_DEPTH {
        let child = only_child(batch, node)?;
        let bar = batch.child_of(child, 0);

        if view_with_direction(batch, child, b"row") && bar != 0 && batch.list(bar).is_none() {
            return column_among_first(batch, child);
        }

        node = child;
    }

    None
}

pub(super) fn reply_body(batch: &Batch, row: i32) -> i32 {
    highlight_body(batch, row)
        .or_else(|| column_among_first(batch, row))
        .unwrap_or(0)
}

pub(super) fn reply_bar(batch: &Batch, body: i32) -> i32 {
    let bar = batch.child_of(body, 0);

    match batch.list(bar) {
        Some(list) if list.child_count == 1 => batch.child(list, 0),
        _ => bar,
    }
}

pub(super) fn reply_preview_type(batch: &Batch, preview: &Span) -> bool {
    type_is(batch.bytes, preview, b"stack") || type_is(batch.bytes, preview, b"view")
}

pub(super) fn remember_reply(batch: &Batch, state: &mut Row, row: i32) {
    let properties = properties::current();
    let body = reply_body(batch, row);

    if body == 0 {
        return;
    }

    let bar = reply_bar(batch, body);
    let preview = batch.child_of(bar, 1);

    let (Some(bar_creation), Some(bar_list), Some(preview_creation)) = (
        batch.creation(bar),
        batch.list(bar),
        batch.creation(preview),
    ) else {
        return;
    };

    let spine_stack = batch
        .creation(batch.child_of(bar, 0))
        .is_some_and(|span| type_is(batch.bytes, span, b"stack"));

    if !spine_stack || !reply_preview_type(batch, preview_creation) {
        return;
    }

    state.reply = preview;
    state.reply_bar = bar;
    state.bar_children = batch.children(bar_list, BUBBLE_CHILDREN);
    state.bar_padding =
        quad_property(batch.bytes, bar_creation, properties.padding).unwrap_or(NO_PADDING);
    state.bar_margin =
        quad_property(batch.bytes, bar_creation, properties.margin).unwrap_or(NO_PADDING);
    state.reply_width_fill = string_is(batch.bytes, preview_creation, properties.width, b"fill");
}

pub(super) const RECYCLED_REPLY_DEPTH: usize = HIGHLIGHT_DEPTH + 2;

pub(super) fn known_children(batch: &Batch, id: i32) -> Vec<i32> {
    match batch.list(id) {
        Some(list) => batch.children(list, BUBBLE_CHILDREN),
        None => crate::children::discord_children(id)
            .into_iter()
            .take(BUBBLE_CHILDREN)
            .collect(),
    }
}

pub(super) fn new_reply_bar(batch: &Batch, node: i32) -> Option<(i32, i32)> {
    let creation = batch.creation(node)?;

    if !type_is(batch.bytes, creation, b"view") {
        return None;
    }

    let list = batch.list(node).filter(|list| list.child_count == 2)?;
    let (spine, preview) = (batch.child(list, 0), batch.child(list, 1));
    let spine_stack = batch
        .creation(spine)
        .is_some_and(|span| type_is(batch.bytes, span, b"stack"));
    let preview_shaped = batch
        .creation(preview)
        .is_some_and(|span| reply_preview_type(batch, span));
    (spine_stack && preview_shaped).then_some((node, preview))
}

pub(super) fn recycled_reply(batch: &Batch, row: i32) -> Option<(i32, i32)> {
    let mut level = vec![row];

    for _ in 0..RECYCLED_REPLY_DEPTH {
        let mut next = Vec::new();

        for node in level {
            let children = known_children(batch, node);

            if let Some(found) = children
                .first()
                .and_then(|first| new_reply_bar(batch, *first))
            {
                return Some(found);
            }

            next.extend(children.into_iter().take(2));
        }

        level = next;
    }

    None
}

pub(super) fn remember_recycled_reply(batch: &Batch, state: &mut Row, row: i32) {
    let Some((bar, preview)) = recycled_reply(batch, row) else {
        return;
    };

    let (Some(bar_creation), Some(bar_list), Some(preview_creation)) = (
        batch.creation(bar),
        batch.list(bar),
        batch.creation(preview),
    ) else {
        return;
    };

    let properties = properties::current();
    state.reply = preview;
    state.reply_bar = bar;
    state.bar_children = batch.children(bar_list, BUBBLE_CHILDREN);
    state.bar_padding =
        quad_property(batch.bytes, bar_creation, properties.padding).unwrap_or(NO_PADDING);
    state.bar_margin =
        quad_property(batch.bytes, bar_creation, properties.margin).unwrap_or(NO_PADDING);
    state.reply_width_fill = string_is(batch.bytes, preview_creation, properties.width, b"fill");
}

pub(super) fn write_reply_style(
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    mode: ReplyPlacement,
    color: u32,
    radius: f64,
) {
    if state.reply_shown == ReplyPlacement::Inside && mode != ReplyPlacement::Inside {
        match find_block(state, state.quoted_in) {
            Some(quoted) => write_quote_move(out, state, &quoted, false, radius),
            None => release_quote_box(out, state),
        }

        if !state.name_shown && state.time_shown != TimePlacement::Inline {
            state.quoted_in = 0;
        }
    }

    if mode == ReplyPlacement::Inside
        && let Some(text) = text_block(state)
    {
        write_quote_move(out, state, &text, true, radius);
        state.quoted_in = text.id;
    }

    write_preview_style(out, state, mode, color);
    state.reply_shown = mode;
    track_inside(inside, state, shows_inside(state));
}

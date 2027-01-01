use super::PropertyOut;
use super::{
    AstralMessageBackgroundDecorator, AstralWireBuffer, BACKGROUND_DECORATOR, BUBBLE_PADDING,
    Backgrounds, Batch, BubbleSurface, HashMap, HashSet, LateBlocks, ListedRow, MEDIA_CAPACITY, Op,
    Ordering, Out, ReplyPlacement, Row, TRACK_AUTHOR, TRACKING, TimePlacement, ancestor_row,
    author_of, background_style, bubble_padding, c_int, can_move_time, capture_original,
    clear_bubble_style, content_message, create_media_host, current_channel, detach_media_host,
    drop_forwarded_parts, embedded_media_blocks, find_block, finish_backgrounds,
    follow_inner_padding, forget_untagged_blocks, grouped_corners, has_block_content,
    header_is_current, is_content_block, is_media_block, is_sticker_node, lift_forwarded_blocks,
    mark_sticker_block, mergeable, properties, prune_detached_blocks, publish_times,
    put_original_once, release_moved_header, remember_avatar, remember_block, remember_header,
    remember_recycled_reply, remember_reply, remember_timestamp, remembered_forwarded,
    remove_media_host, replace_text_block, reset_bubble_nodes, restore_recycled_row, row_for_node,
    row_state, shows_inside, sticker_bubble_block, string_is, text_block, track_inside,
    tracked_value, valid_style, wants_media_host, with_backgrounds, write_background_update,
    write_bubble_update, write_header_layout, write_inner_padding, write_reply_style,
};

const ROW_CAPACITY: usize = 512;

pub(super) fn apply_background_style(
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    original: Option<&[u8]>,
    changed: &mut c_int,
) {
    let Some((result, style)) = background_style(state) else {
        return;
    };

    let active = result > 0 && valid_style(&style);
    let bubble = active && style.bubble != 0 && has_block_content(state);
    let hosted = wants_media_host(state, bubble, style.name_inside != 0);

    if hosted && state.media_host == 0 {
        match original {
            Some(original) => put_original_once(out, original, changed),
            None => *changed = 1,
        }

        create_media_host(out, state);
    }

    let stale_host = if hosted { 0 } else { detach_media_host(state) };
    let text = text_block(state);

    let mut reply = if bubble && state.reply != 0 {
        style.reply
    } else {
        ReplyPlacement::Above
    };

    if reply == ReplyPlacement::Inside && text.is_none() {
        reply = ReplyPlacement::Bubble;
    }

    let name = bubble
        && style.name_inside != 0
        && state.header != 0
        && !state.column_children.is_empty()
        && text.is_some();

    let mut time = if bubble && can_move_time(state) {
        style.time
    } else {
        TimePlacement::Header
    };

    let has_text = text
        .as_ref()
        .is_some_and(|text| text.id != state.media_host && !remembered_forwarded(text.id));

    if time == TimePlacement::Inline && (!name || !has_text) {
        time = TimePlacement::Header;
    }

    let color = if active {
        style.color
    } else {
        state.original_color
    };

    let radius = if active {
        style.radius
    } else {
        state.original_radius
    };

    if stale_host == 0
        && active == state.active
        && bubble == state.bubble
        && reply == state.reply_shown
        && name == state.name_shown
        && time == state.time_shown
        && style.grouping == state.grouping
        && mergeable(state, bubble, state.header == 0 || name) == state.merged
        && (!bubble || state.shown_blocks == state.blocks.len())
        && (!active
            || (color == state.applied_color
                && radius == state.applied_radius
                && bubble_padding(&style) == state.applied_padding))
        && (!active || style.surface == state.surface)
    {
        return;
    }

    state.applied_padding = if active {
        bubble_padding(&style)
    } else {
        BUBBLE_PADDING
    };

    state.surface = if active {
        style.surface
    } else {
        BubbleSurface::default()
    };

    if style.grouping != state.grouping || (bubble && !state.bubble) {
        state.grouping = style.grouping;
        state.corners = grouped_corners(state);
    }

    match original {
        Some(original) => put_original_once(out, original, changed),
        None => *changed = 1,
    }

    let merged = mergeable(state, bubble, state.header == 0 || name);

    if bubble || state.bubble {
        write_bubble_update(out, state, bubble, merged, color, radius);
    }

    if reply != state.reply_shown {
        write_reply_style(out, state, inside, reply, color, radius);
    }

    if name != state.name_shown || time != state.time_shown {
        let text = if name {
            text_block(state)
        } else {
            find_block(state, state.quoted_in)
        };

        write_header_layout(out, state, inside, text.as_ref(), name, time);

        match text {
            Some(text) if name => state.quoted_in = text.id,
            _ if state.reply_shown != ReplyPlacement::Inside => state.quoted_in = 0,
            _ => {}
        }

        track_inside(inside, state, shows_inside(state));
    }

    if bubble || style.bubble != 0 {
        write_background_update(out, state.id, state.original_color, state.original_radius);
    } else {
        write_background_update(out, state.id, color, radius);
    }

    state.bubble = bubble;
    write_inner_padding(out, state);
    state.shown_blocks = if bubble { state.blocks.len() } else { 0 };

    if active {
        state.applied_color = color;
        state.applied_radius = radius;
    }

    state.active = active;
    remove_media_host(out, stale_host);
}

pub unsafe fn astral_wire_refresh_message_backgrounds(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let mut out = Out::batch();
    let channel = current_channel();
    let scope = crate::refresh_scope::current();
    let mut any: c_int = 0;
    with_backgrounds(|backgrounds| {
        let Backgrounds { rows, inside } = &mut *backgrounds;

        for state in rows.values_mut() {
            if state.id <= 0
                || !state.has_original
                || (channel != 0 && state.channel != 0 && state.channel != channel)
                || !crate::refresh_scope::covers(
                    scope.as_deref(),
                    crate::refresh_scope::Part {
                        message: state.message,
                        user: state.user,
                        ..Default::default()
                    },
                )
            {
                continue;
            }

            let mut changed: c_int = 0;
            apply_background_style(&mut out, state, inside, None, &mut changed);
            crate::refresh_scope::asked(
                scope.as_deref(),
                crate::refresh_scope::Part {
                    message: state.message,
                    user: state.user,
                    ..Default::default()
                },
                changed != 0,
            );
            any |= changed;
        }

        let fresh = publish_times(backgrounds);
        let mut update = Out::default();

        if crate::message_text::reapply_message_texts(&mut update, &fresh) && update.failed == 0 {
            out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
            any = 1;
        }

        update.discard();
    });

    if any == 0 {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}

pub(super) fn message_backgrounds(batch: &Batch, out: &mut Out, changed: &mut c_int) {
    let properties = properties::current();
    let mut links: HashMap<i32, i32> = HashMap::default();
    let mut row_ids: HashSet<i32> = HashSet::default();
    let mut listed: Vec<ListedRow> = Vec::new();
    let mut contents: Vec<i32> = Vec::new();
    let mut media: Vec<i32> = Vec::new();
    let mut sticker_nodes: Vec<i32> = Vec::new();
    let mut authors: Vec<i32> = Vec::new();

    for span in batch.spans {
        if span.op == Op::SetChildren {
            for position in 0..span.child_count {
                let node = batch.child(span, position);

                if node != 0 {
                    links.insert(node, span.id);
                }
            }
        } else if contents.len() < ROW_CAPACITY && is_content_block(batch, span) {
            contents.push(span.id);
        } else if span.op == Op::Create
            && listed.len() < ROW_CAPACITY
            && string_is(
                batch.bytes,
                span,
                properties.accessibility_id,
                b"message-row",
            )
        {
            listed.push(ListedRow {
                id: span.id,
                ..ListedRow::default()
            });
            row_ids.insert(span.id);
        } else if media.len() < MEDIA_CAPACITY && is_media_block(batch, span) {
            media.push(span.id);
        } else if sticker_nodes.len() < MEDIA_CAPACITY && is_sticker_node(batch, span) {
            sticker_nodes.push(span.id);
        }
    }

    media.extend(embedded_media_blocks(batch, &links));
    let mut stickers = Vec::new();

    for id in sticker_nodes {
        if let Some(block) = sticker_bubble_block(batch, &links, id)
            && !stickers.contains(&block)
        {
            stickers.push(block);
        }
    }

    drop_forwarded_parts(batch, &links, &mut contents);
    drop_forwarded_parts(batch, &links, &mut media);
    drop_forwarded_parts(batch, &links, &mut stickers);
    lift_forwarded_blocks(batch, &links, &mut contents);
    with_backgrounds(|backgrounds| {
        follow_inner_padding(batch, &mut backgrounds.rows);
        prune_detached_blocks(batch, backgrounds, out, changed);
        forget_untagged_blocks(batch, backgrounds, out, changed);

        for span in batch.spans {
            if listed.len() >= ROW_CAPACITY {
                break;
            }

            if !matches!(span.op, 1..=3) {
                continue;
            }

            let Some(state) = backgrounds
                .rows
                .get(&span.id)
                .filter(|state| state.has_original)
            else {
                continue;
            };

            if batch.was_removed(span.id) || listed.iter().any(|row| row.id == span.id) {
                continue;
            }

            listed.push(ListedRow {
                id: state.id,
                message: state.message,
                user: state.user,
                content: 0,
            });
            row_ids.insert(state.id);
        }

        for span in batch
            .spans
            .iter()
            .filter(|span| span.op == Op::Create || span.op == Op::Update)
        {
            if listed.len() >= ROW_CAPACITY || tracked_value(span.id, TRACK_AUTHOR).is_none() {
                continue;
            }

            let Some(row) = ancestor_row(&backgrounds.rows, &links, span.id) else {
                continue;
            };

            let Some(state) = backgrounds
                .rows
                .get(&row)
                .filter(|state| state.has_original)
            else {
                continue;
            };

            if batch.was_removed(row) || listed.iter().any(|listed| listed.id == row) {
                continue;
            }

            listed.push(ListedRow {
                id: state.id,
                message: state.message,
                user: state.user,
                content: 0,
            });
            row_ids.insert(state.id);
        }

        if listed.is_empty() {
            let blocks = LateBlocks {
                contents: &contents,
                media: &media,
                stickers: &stickers,
            };

            finish_backgrounds(batch, backgrounds, &links, &blocks, out, changed);
            return;
        }

        for span in batch
            .spans
            .iter()
            .filter(|span| span.op == Op::Create || span.op == Op::Update)
        {
            let Some(message) = tracked_value(span.id, TRACK_AUTHOR) else {
                continue;
            };

            if authors.len() < ROW_CAPACITY {
                authors.push(span.id);
            }

            let id = row_for_node(&links, &row_ids, span.id);

            let Some(row) = listed.iter_mut().find(|row| row.id == id) else {
                continue;
            };

            if row.message != 0 && batch.creation(id).is_none() && batch.creation(span.id).is_none()
            {
                continue;
            }

            row.message = message;
            row.user = author_of(message);
        }

        for content in contents.iter_mut() {
            let id = row_for_node(&links, &row_ids, *content);

            let Some(row) = listed.iter_mut().find(|row| row.id == id) else {
                continue;
            };

            row.content = *content;
            let shown = content_message(batch, *content);

            if shown != 0 {
                row.message = shown;
            }

            *content = 0;
        }

        let decorating = BACKGROUND_DECORATOR
            .get::<AstralMessageBackgroundDecorator>()
            .is_some();

        for row in &listed {
            let creation = batch.creation(row.id);
            let Backgrounds { rows, inside } = &mut *backgrounds;

            if row.message == 0
                && !rows.contains_key(&row.id)
                && !decorating
                && !TRACKING.load(Ordering::Acquire)
            {
                continue;
            }

            let Some(state) = row_state(rows, row.id) else {
                continue;
            };

            if let Some(creation) = creation {
                if state.has_original {
                    put_original_once(out, batch.bytes, changed);
                    clear_bubble_style(out, state, inside, changed);
                }

                capture_original(batch, Some(creation), state);
                reset_bubble_nodes(state, inside);
                remember_reply(batch, state, row.id);
                state.active = false;
                state.message = row.message;
                state.user = row.user;
                state.channel = current_channel();
            } else if row.message != 0 {
                if state.message != 0 && state.message != row.message && state.has_original {
                    restore_recycled_row(batch, out, state, inside, changed);
                }

                if state.message != row.message {
                    state.time_text.clear();
                    remember_timestamp(batch, &links, state);
                }

                if state.reply == 0 {
                    remember_recycled_reply(batch, state, row.id);
                }

                state.message = row.message;
                state.user = row.user;
                state.channel = current_channel();
            }

            if !state.has_original {
                capture_original(batch, creation, state);
            }

            if row.content != 0 {
                replace_text_block(state, row.content);
                remember_block(batch, &links, state, row.content, false);
            }

            for block in media.iter_mut() {
                if *block == 0 || row_for_node(&links, &row_ids, *block) != row.id {
                    continue;
                }

                remember_block(batch, &links, state, *block, true);
                *block = 0;
            }

            for block in stickers.iter_mut() {
                if *block == 0 || row_for_node(&links, &row_ids, *block) != row.id {
                    continue;
                }

                remember_block(batch, &links, state, *block, false);
                mark_sticker_block(batch, state, *block);
                *block = 0;
            }

            if !header_is_current(state) {
                let header = state.header;
                state.header = 0;
                remember_header(batch, &links, &authors, state);

                if state.header != header && state.name_shown {
                    put_original_once(out, batch.bytes, changed);
                    release_moved_header(out, state, inside, header);
                }
            }

            if state.avatar == 0 {
                remember_avatar(batch, &links, &row_ids, state);
            }

            apply_background_style(out, state, inside, Some(batch.bytes), changed);
        }

        let blocks = LateBlocks {
            contents: &contents,
            media: &media,
            stickers: &stickers,
        };

        finish_backgrounds(batch, backgrounds, &links, &blocks, out, changed);
    });
}

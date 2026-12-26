use super::{
    BUBBLE_CHILDREN, Backgrounds, Batch, Block, INSERT_CAPACITY, NO_PADDING, Out, ReplyPlacement,
    Row, TimePlacement, c_int, properties, put_original_once, remember_block_children, tag_id,
    untrack_inside, wire_inserted_children, write_preview_style, write_time_parent_layout,
};

const QUOTE_COLOR: i64 = 0x2600_0000;
const QUOTE_PADDING: [f32; 4] = [8.0, 4.0, 8.0, 4.0];

pub const QUOTE_PREFIX: &str = "astral.quote.";

pub fn quote_identifier(channel: u64, message: u64) -> String {
    format!("{QUOTE_PREFIX}{channel}.{message}")
}

pub(super) fn create_quote_box(out: &mut Out, state: &Row, radius: f64) -> i32 {
    let properties = properties::current();
    let node = tag_id();
    let jump = quote_identifier(state.channel, state.message);
    out.create(node, b"view", 8);
    out.prop_string(properties.accessibility_id, jump.as_bytes());
    out.prop_events(properties.on, b"press");
    out.prop_string(properties.direction, b"column");
    out.prop_string(properties.align, b"start");
    out.prop_long(properties.background, QUOTE_COLOR);
    out.prop_number(properties.radius, (radius - 4.0).max(4.0));
    out.prop_quad(properties.padding, QUOTE_PADDING);
    out.prop_quad(properties.margin, [0.0, 0.0, 0.0, 6.0]);
    node
}

pub(super) fn write_bar_layout(out: &mut Out, state: &Row, inside: bool) {
    let properties = properties::current();
    out.put_children(
        state.reply_bar,
        if inside { &[] } else { &state.bar_children },
    );
    out.update(state.reply_bar, 2);
    out.prop_quad(
        properties.padding,
        if inside {
            NO_PADDING
        } else {
            state.bar_padding
        },
    );
    out.prop_quad(
        properties.margin,
        if inside { NO_PADDING } else { state.bar_margin },
    );
}

pub(super) fn write_text_direction(out: &mut Out, text: i32, inside: bool) {
    let properties = properties::current();
    out.update(text, 1);

    if inside {
        out.prop_string(properties.direction, b"column");
    } else {
        out.prop_unset(properties.direction);
    }
}

pub(super) fn is_ancestor(node: i32, of: i32) -> bool {
    let mut current = of;

    for _ in 0..64 {
        if current == 0 {
            return false;
        }

        if current == node {
            return true;
        }

        current = crate::children::wire_discord_parent(current);
    }

    false
}

pub(super) fn put_safe_children(out: &mut Out, parent: i32, children: &[i32]) {
    let safe: Vec<i32> = children
        .iter()
        .copied()
        .filter(|child| !is_ancestor(*child, parent))
        .collect();
    out.put_children(parent, &safe);
}

pub(super) fn leading_children(state: &Row) -> Vec<i32> {
    let mut children = Vec::new();

    if state.name_shown && state.header != 0 {
        children.push(state.header);
    }

    if state.quote_box != 0 {
        children.push(state.quote_box);
    }

    children
}

pub(super) fn own_children(text: &Block, leading: &[i32]) -> Vec<i32> {
    let live: Vec<i32> = crate::children::discord_children(text.id)
        .into_iter()
        .filter(|child| !leading.contains(child))
        .collect();

    if live.is_empty() {
        text.children.clone()
    } else {
        live
    }
}

pub(super) fn write_host_layout(out: &mut Out, state: &Row, text: &Block) {
    let mut inserted = [0i32; INSERT_CAPACITY];
    let mut at_start: c_int = 0;
    let count = unsafe {
        wire_inserted_children(
            text.id,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY as u32,
            &mut at_start,
        )
    } as usize;
    let inserted = &inserted[..count.min(INSERT_CAPACITY)];
    let leading = leading_children(state);
    let mut children = leading.clone();

    if at_start != 0 {
        children.extend_from_slice(inserted);
    }

    children.extend(own_children(text, &leading));

    if at_start == 0 {
        children.extend_from_slice(inserted);
    }

    put_safe_children(out, text.id, &children);
    write_text_direction(out, text.id, !leading.is_empty());
}

pub(super) fn write_column_layout(out: &mut Out, state: &Row) {
    if state.column == 0 || state.column_children.is_empty() {
        return;
    }

    let children: Vec<i32> = state
        .column_children
        .iter()
        .filter_map(|node| match *node {
            node if state.name_shown && node == state.header => {
                (state.media_host != 0).then_some(state.media_host)
            }
            node => Some(node),
        })
        .collect();
    put_safe_children(out, state.column, &children);
}

pub(super) fn release_quote_box(out: &mut Out, state: &mut Row) {
    write_bar_layout(out, state, false);

    if state.quote_box != 0 {
        out.put_children(state.quote_box, &[]);
        out.remove(&[state.quote_box]);
        state.quote_box = 0;
    }
}

pub(super) fn write_quote_move(
    out: &mut Out,
    state: &mut Row,
    text: &Block,
    inside: bool,
    radius: f64,
) {
    if inside && state.quote_box == 0 {
        state.quote_box = create_quote_box(out, state, radius);
    }

    write_bar_layout(out, state, inside);

    if inside {
        put_safe_children(out, state.quote_box, &[state.reply]);
    }

    let quote_box = state.quote_box;

    if !inside {
        state.quote_box = 0;
    }

    write_host_layout(out, state, text);

    if inside || quote_box == 0 {
        return;
    }

    out.put_children(quote_box, &[]);
    out.remove(&[quote_box]);
}

pub(super) fn keep_quotes_inside(
    batch: &Batch,
    backgrounds: &mut Backgrounds,
    out: &mut Out,
    changed: &mut c_int,
) {
    let Backgrounds { rows, inside } = backgrounds;

    for row in inside.clone() {
        let Some(state) = rows.get_mut(&row) else {
            untrack_inside(inside, row);
            continue;
        };

        let quoting = state.reply_shown == ReplyPlacement::Inside;

        if !quoting && !state.name_shown && state.time_shown == TimePlacement::Header {
            untrack_inside(inside, row);
            continue;
        }

        let bar_list = if quoting {
            batch.list(state.reply_bar)
        } else {
            None
        };

        let text_list = batch.list(state.quoted_in);

        let column_list = if state.name_shown {
            batch.list(state.column)
        } else {
            None
        };

        let time_list = if state.time_shown != TimePlacement::Header {
            batch.list(state.time_parent)
        } else {
            None
        };

        if let Some(time_list) = time_list {
            state.time_parent_children = batch.children(time_list, BUBBLE_CHILDREN * 2);
            put_original_once(out, batch.bytes, changed);
            write_time_parent_layout(out, state);
        }

        if bar_list.is_none() && text_list.is_none() && column_list.is_none() {
            continue;
        }

        if let Some(bar_list) = bar_list {
            state.bar_children = batch.children(bar_list, BUBBLE_CHILDREN);

            if state.bar_children.len() > 1 {
                state.reply = state.bar_children[1];
            }
        }

        if let Some(column_list) = column_list {
            state.column_children = batch.children(column_list, BUBBLE_CHILDREN * 2);
        }

        let Some(index) = state
            .blocks
            .iter()
            .position(|block| block.id == state.quoted_in)
        else {
            continue;
        };

        if text_list.is_some() {
            remember_block_children(batch, &mut state.blocks[index]);
        }

        put_original_once(out, batch.bytes, changed);
        let text = state.blocks[index].clone();

        if quoting {
            write_quote_move(out, state, &text, true, state.applied_radius);

            if bar_list.is_some() {
                write_preview_style(out, state, ReplyPlacement::Inside, state.applied_color);
            }
        }

        if column_list.is_some() {
            write_column_layout(out, state);
        }

        if !quoting {
            write_host_layout(out, state, &text);
        }
    }
}

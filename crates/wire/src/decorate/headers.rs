use super::{
    BUBBLE_CHILDREN, Batch, Block, HashMap, HashSet, NO_PADDING, Op, Out, ReplyPlacement, Row,
    TRACK_AUTHOR, TRACK_AVATAR, TimePlacement, can_move_time, discord_children, find_block,
    has_ancestor, is_ancestor, known_parent, message_of_identifier, properties, quad_property,
    read_identifier, remember_timestamp, row_for_node, shows_inside, text_block, track_inside,
    tracked_value, wire_apply_message_text, write_column_layout, write_host_layout,
    write_time_parent_layout,
};

const AVATAR_DECORATION_INSET: f32 = 4.0;

pub(super) fn write_avatar_shift(out: &mut Out, state: &mut Row, shifted: bool) {
    if state.avatar == 0 || shifted == state.avatar_shifted {
        return;
    }

    let properties = properties::current();
    let margin = state.avatar_margin;
    let top = margin[1]
        + if shifted {
            AVATAR_DECORATION_INSET
        } else {
            0.0
        };
    out.update(state.avatar, 1);
    out.prop_quad(properties.margin, [margin[0], top, margin[2], margin[3]]);
    state.avatar_shifted = shifted;
}

pub(super) fn write_header_layout(
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    text: Option<&Block>,
    name: bool,
    time: TimePlacement,
) {
    state.name_shown = name;
    state.time_shown = time;
    write_column_layout(out, state);
    write_avatar_shift(out, state, name);

    if let Some(text) = text {
        write_host_layout(out, state, text);
    }

    if can_move_time(state) {
        write_time_parent_layout(out, state);

        if time == TimePlacement::Header {
            write_header_fit(out, state);
        }
    }

    track_inside(inside, state, shows_inside(state));

    if state.message != 0 {
        unsafe { wire_apply_message_text(out, state.message) };
    }
}

pub(super) fn author_node(node: i32, depth: u32) -> Option<i32> {
    if tracked_value(node, TRACK_AUTHOR).is_some() {
        return Some(node);
    }

    if depth >= 3 {
        return None;
    }

    discord_children(node)
        .into_iter()
        .find_map(|child| author_node(child, depth + 1))
}

pub(super) fn write_header_fit(out: &mut Out, state: &Row) {
    let properties = properties::current();

    for group in state
        .time_parent_children
        .iter()
        .copied()
        .filter(|node| *node != state.timestamp)
    {
        let Some(author) = author_node(group, 0).filter(|author| *author != group) else {
            continue;
        };

        out.update(group, 1);
        out.prop_bool(properties.clip, true);
        out.update(author, 1);
        out.prop_number(properties.shrink, 0.0);
    }
}

pub(super) fn content_message(batch: &Batch, content: i32) -> u64 {
    let created = batch
        .creation(content)
        .and_then(|creation| read_identifier(batch.bytes, creation))
        .map(|(identifier, _)| message_of_identifier(identifier))
        .filter(|message| *message != 0);
    created
        .or_else(|| crate::content_views::view_message(batch.bytes.as_ptr(), batch.spans, content))
        .unwrap_or(0)
}

pub(super) fn remember_avatar(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    rows: &HashSet<i32>,
    state: &mut Row,
) {
    let margin = properties::current().margin;
    let found = batch
        .spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .find(|span| {
            tracked_value(span.id, TRACK_AVATAR).is_some()
                && row_for_node(links, rows, span.id) == state.id
        });

    if let Some(span) = found {
        state.avatar = span.id;
        state.avatar_margin = quad_property(batch.bytes, span, margin).unwrap_or(NO_PADDING);
    }
}

pub(super) fn holds_author(node: i32, depth: u32) -> bool {
    if tracked_value(node, TRACK_AUTHOR).is_some() {
        return true;
    }

    depth < 4
        && discord_children(node)
            .into_iter()
            .any(|child| holds_author(child, depth + 1))
}

pub(super) fn release_moved_header(
    out: &mut Out,
    state: &mut Row,
    inside: &mut Vec<i32>,
    old_header: i32,
) {
    if !state.name_shown || old_header == 0 {
        state.name_shown = false;
        return;
    }

    let new_header = state.header;
    state.header = old_header;
    let quoted = find_block(state, state.quoted_in);
    write_header_layout(
        out,
        state,
        inside,
        quoted.as_ref(),
        false,
        TimePlacement::Header,
    );
    state.header = new_header;

    if state.reply_shown != ReplyPlacement::Inside {
        state.quoted_in = 0;
    }
}

pub(super) fn header_is_current(state: &Row) -> bool {
    state.header != 0 && state.column != 0 && discord_children(state.column).contains(&state.header)
}

pub(super) fn remember_known_header(batch: &Batch, links: &HashMap<i32, i32>, state: &mut Row) {
    if state.column == 0 {
        return;
    }

    let column_children: Vec<i32> = discord_children(state.column)
        .into_iter()
        .take(BUBBLE_CHILDREN * 2)
        .collect();
    let text = text_block(state).map_or(0, |block| block.id);

    let Some(header) = column_children
        .iter()
        .copied()
        .find(|child| holds_author(*child, 0) && !is_ancestor(*child, text))
    else {
        return;
    };

    state.header = header;
    state.column_children = column_children;
    remember_timestamp(batch, links, state);
}

pub(super) fn remember_header(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    authors: &[i32],
    state: &mut Row,
) {
    if state.column == 0 {
        return;
    }

    let column_children = match batch.list(state.column) {
        Some(list) => batch.children(list, BUBBLE_CHILDREN * 2),
        None => discord_children(state.column)
            .into_iter()
            .take(BUBBLE_CHILDREN * 2)
            .collect(),
    };

    if column_children.is_empty() {
        return;
    }

    let text = text_block(state).map_or(0, |block| block.id);

    for author in authors {
        let mut node = *author;
        let mut parent = known_parent(links, node);

        for _ in 0..8 {
            if parent == 0 || parent == state.column {
                break;
            }

            node = parent;
            parent = known_parent(links, node);
        }

        if parent != state.column || has_ancestor(links, text, node) {
            continue;
        }

        state.header = node;
        state.column_children = column_children;
        remember_timestamp(batch, links, state);
        return;
    }

    remember_known_header(batch, links, state);
}

pub(super) fn listed_header(rows: &HashMap<i32, Row>, id: i32) -> Option<i32> {
    rows.get(&id)
        .filter(|state| state.has_original)
        .map(|state| state.header)
}

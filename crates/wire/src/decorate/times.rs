use super::{
    BUBBLE_CHILDREN, Backgrounds, Batch, HashMap, Mutex, Op, Out, ReplyPlacement, Row, Span,
    TRACK_TIMESTAMP, TimePlacement, c_int, find_string, lock, parent_in, properties,
    put_original_once, put_safe_children, tracked_value, with_backgrounds, with_inline_times,
};

static ENSURED_TIMES: Mutex<Option<HashMap<u64, Vec<u8>>>> = Mutex::new(None);
const TIME_TEXT_CAPACITY: usize = 48;
const INSIDE_CAPACITY: usize = 256;

pub(super) fn write_time_parent_layout(out: &mut Out, state: &Row) {
    let children: Vec<i32> = state
        .time_parent_children
        .iter()
        .copied()
        .filter(|node| !(state.time_shown != TimePlacement::Header && *node == state.timestamp))
        .collect();
    put_safe_children(out, state.time_parent, &children);
}

pub(super) fn can_move_time(state: &Row) -> bool {
    state.timestamp != 0 && state.time_parent != 0 && !state.time_parent_children.is_empty()
}

pub(super) fn shows_inside(state: &Row) -> bool {
    state.reply_shown == ReplyPlacement::Inside
        || state.name_shown
        || state.time_shown != TimePlacement::Header
}

pub(super) fn publish_time(state: &Row, listed: bool) {
    with_inline_times(|times| {
        if listed
            && state.time_shown == TimePlacement::Inline
            && !state.time_text.is_empty()
            && state.message != 0
        {
            times.insert(state.message, (state.id, state.time_text.clone()));
        } else {
            times.retain(|_, (row, _)| *row != state.id);
        }
    });
}

pub(super) fn unpublish_row(row: i32) {
    with_inline_times(|times| times.retain(|_, (owner, _)| *owner != row));
}

pub(super) fn publish_times(backgrounds: &Backgrounds) -> Vec<u64> {
    let published: HashMap<u64, Vec<u8>> = with_inline_times(|times| {
        times.clear();

        for state in backgrounds
            .inside
            .iter()
            .filter_map(|id| backgrounds.rows.get(id))
        {
            if state.time_shown == TimePlacement::Inline
                && !state.time_text.is_empty()
                && state.message != 0
            {
                times.insert(state.message, (state.id, state.time_text.clone()));
            }
        }

        times
            .iter()
            .map(|(message, (_, text))| (*message, text.clone()))
            .collect()
    });
    let mut guard = lock(&ENSURED_TIMES);
    let ensured = guard.get_or_insert_with(HashMap::default);
    let fresh = published
        .iter()
        .filter(|(message, text)| ensured.get(*message) != Some(*text))
        .map(|(message, _)| *message)
        .collect();
    *ensured = published;
    fresh
}

pub(super) fn reapply_times(messages: &[u64], bytes: &[u8], out: &mut Out, changed: &mut c_int) {
    if messages.is_empty() {
        return;
    }

    let mut update = Out::default();

    if crate::message_text::reapply_message_texts(&mut update, messages) && update.failed == 0 {
        put_original_once(out, bytes, changed);
        out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    }

    update.discard();
}

pub(super) fn track_inside(inside: &mut Vec<i32>, state: &Row, shown: bool) {
    match inside.iter().position(|row| *row == state.id) {
        Some(position) if !shown => {
            inside.remove(position);
        }
        None if shown && inside.len() < INSIDE_CAPACITY => inside.push(state.id),
        _ => {}
    }

    publish_time(state, inside.contains(&state.id));
}

pub(super) fn untrack_inside(inside: &mut Vec<i32>, row: i32) {
    inside.retain(|listed| *listed != row);
    unpublish_row(row);
}

pub fn inline_time(message: u64) -> Vec<u8> {
    with_inline_times(|times| {
        times
            .get(&message)
            .map(|(_, text)| text.clone())
            .unwrap_or_default()
    })
}

pub(super) fn read_time_text(bytes: &[u8], span: &Span) -> Vec<u8> {
    find_string(bytes, span, properties::current().text)
        .filter(|text| text.len() < TIME_TEXT_CAPACITY)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

pub(super) fn known_parent_of(links: &HashMap<i32, i32>, id: i32) -> i32 {
    match parent_in(links, id) {
        0 if id != 0 => crate::children::wire_discord_parent(id),
        parent => parent,
    }
}

pub(super) fn remember_timestamp(batch: &Batch, links: &HashMap<i32, i32>, state: &mut Row) {
    let timestamps = batch
        .spans
        .iter()
        .filter(|span| span.op == Op::Create || span.op == Op::Update);

    for span in timestamps {
        if tracked_value(span.id, TRACK_TIMESTAMP).is_none() {
            continue;
        }

        let parent = known_parent_of(links, span.id);
        let mut ancestor = parent;

        for _ in 0..6 {
            if ancestor == 0 || ancestor == state.header {
                break;
            }

            ancestor = known_parent_of(links, ancestor);
        }

        if parent == 0 || ancestor != state.header {
            continue;
        }

        let children = match batch.list(parent) {
            Some(list) => batch.children(list, BUBBLE_CHILDREN * 2),
            None => crate::children::discord_children(parent)
                .into_iter()
                .take(BUBBLE_CHILDREN * 2)
                .collect(),
        };

        let mut text = read_time_text(batch.bytes, span);

        if text.is_empty() && span.op == Op::Update && state.known_time.0 == span.id {
            text.clone_from(&state.known_time.1);
        }

        if children.is_empty() || (span.op == Op::Update && text.is_empty()) {
            continue;
        }

        state.timestamp = span.id;
        state.time_parent = parent;
        state.known_time = (span.id, text.clone());
        state.time_text = text;
        state.time_parent_children = children;
        return;
    }
}

pub fn retime(node: i32, text: &[u8]) {
    if text.len() >= TIME_TEXT_CAPACITY {
        return;
    }

    with_backgrounds(|backgrounds| {
        if let Some(state) = backgrounds
            .rows
            .values_mut()
            .find(|state| state.timestamp == node)
        {
            state.known_time = (node, text.to_vec());
            state.time_text = text.to_vec();
            let listed = backgrounds.inside.contains(&state.id);
            publish_time(state, listed);
        }
    });
}

pub(super) fn refresh_time_texts(batch: &Batch, backgrounds: &mut Backgrounds) -> Vec<u64> {
    let mut retimed = Vec::new();

    for span in batch.spans.iter().filter(|span| span.op == Op::Update) {
        let text = read_time_text(batch.bytes, span);

        if text.is_empty() {
            continue;
        }

        let Some(state) = backgrounds
            .rows
            .values_mut()
            .find(|state| state.timestamp == span.id)
        else {
            continue;
        };

        if text == state.time_text {
            continue;
        }

        state.known_time = (span.id, text.clone());
        state.time_text = text;

        if state.time_shown == TimePlacement::Inline && state.message != 0 {
            retimed.push(state.message);
        }
    }

    retimed
}

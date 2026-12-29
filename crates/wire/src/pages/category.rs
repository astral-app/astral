use super::{
    ANCHOR, AstralWireProperties, Batch, Change, Op, Out, Span, State, batch_of, clone_creation,
    find_string, generational, properties, put_children, put_list_with_astral, untinted_icon,
};

const FIRST_ASTRAL_ID: i32 = 0x7a00_0000;
const MAX_CATEGORY_NODES: usize = 128;
const ASTRAL_ROW_PREFIX: &[u8] = b"settings.row.astral";
const SETTINGS_ROW_PREFIX: &[u8] = b"settings.row.";

pub(super) fn corner(property: u16, rounded: bool) -> Change {
    if rounded {
        Change::number(property, 12.0)
    } else {
        Change::drop(property)
    }
}

pub(super) fn category_node(
    out: &mut Out,
    state: &mut State,
    batch: &Batch,
    source: i32,
    changes: &[Change],
) -> i32 {
    let Some(span) = batch
        .creation(source)
        .filter(|_| state.category_ids.len() < MAX_CATEGORY_NODES)
    else {
        out.failed = 1;
        return 0;
    };

    let id = FIRST_ASTRAL_ID + state.category_ids.len() as i32;
    state.category_ids.push(id);
    clone_creation(out, batch_of(batch.bytes, span), span, id, changes);
    id
}

pub(super) fn category_row(
    out: &mut Out,
    state: &mut State,
    batch: &Batch,
    source: &[i32; 6],
    index: usize,
    properties: &AstralWireProperties,
) -> i32 {
    let row = &state.category_rows[index];

    let identifier = if row.key.is_empty() {
        b"settings.row.astral".to_vec()
    } else {
        [b"settings.row.astral.".as_slice(), &row.key].concat()
    };

    let (title, icon) = (row.title.clone(), row.icon.clone());
    let (first, last) = (index == 0, index + 1 == state.category_rows.len());
    let row_changes = [
        Change::text(properties.accessibility_id, &identifier),
        Change::text(properties.accessibility_label, &title),
        corner(properties.radius_bottom_left, last),
        corner(properties.radius_bottom_right, last),
        corner(properties.radius_top_left, first),
        corner(properties.radius_top_right, first),
    ];
    let row_id = category_node(out, state, batch, source[0], &row_changes);
    let content = category_node(out, state, batch, source[1], &[]);
    let mut icon_changes = vec![Change::text(properties.uri, &generational(&icon))];

    if untinted_icon(&icon) {
        icon_changes.push(Change::drop(properties.tint));
    }

    let icon_id = category_node(out, state, batch, source[2], &icon_changes);
    let title_id = category_node(
        out,
        state,
        batch,
        source[3],
        &[
            Change::text(properties.text, &title),
            Change::number(properties.flex, 1.0),
        ],
    );
    let trailing = category_node(out, state, batch, source[4], &[]);
    let chevron = category_node(out, state, batch, source[5], &[]);
    put_children(out, row_id, &[content]);
    put_children(out, content, &[icon_id, title_id, trailing]);
    put_children(out, trailing, &[chevron]);
    row_id
}

pub(super) fn create_category(out: &mut Out, state: &mut State, batch: &Batch, row: i32) -> bool {
    if state.category_rows.is_empty() {
        state.template_failure = "settings category has no configured rows".into();
        return false;
    }

    let properties = properties::current();
    let card = batch.parent(row);
    let group = batch.parent(card);
    let list = batch.parent(group);
    let group_children = batch.children(group);
    let card_children = batch.children(card);
    let row_children = batch.children(row);

    if list == 0 || group_children.len() < 2 || row_children.is_empty() || card_children.is_empty()
    {
        return false;
    }

    let header = group_children[0];
    let content = row_children[0];
    let content_children = batch.children(content);

    if content_children.len() < 3 {
        return false;
    }

    let trailing = content_children[2];

    let Some(chevron) = batch.children(trailing).first().copied() else {
        return false;
    };

    let source = [
        row,
        content,
        content_children[0],
        batch.first_text(content_children[1]),
        trailing,
        chevron,
    ];
    let separator = card_children.get(1).copied().unwrap_or(0);
    let separator_line = batch.child_at(separator, 0);

    if state.category_rows.len() > 1 && (separator == 0 || separator_line == 0) {
        return false;
    }

    state.category_ids.clear();
    let title = state.category_title.clone();
    let new_group = category_node(out, state, batch, group, &[]);
    let new_header = category_node(
        out,
        state,
        batch,
        header,
        &[Change::text(properties.text, &title)],
    );
    let new_card = category_node(out, state, batch, card, &[]);
    let mut children = Vec::new();

    for index in 0..state.category_rows.len() {
        if index > 0 {
            let new_separator = category_node(out, state, batch, separator, &[]);
            let new_line = category_node(out, state, batch, separator_line, &[]);
            put_children(out, new_separator, &[new_line]);
            children.push(new_separator);
        }

        children.push(category_row(out, state, batch, &source, index, &properties));
    }

    if out.failed != 0 {
        return false;
    }

    put_children(out, new_group, &[new_header, new_card]);
    put_children(out, new_card, &children);
    state.category_list = list;
    state.leads_list = batch.children(list).first() == Some(&group);
    state.category_active = true;
    put_list_with_astral(out, state, batch, list);
    true
}

pub(super) fn is_settings_row_identifier(identifier: &[u8]) -> bool {
    let Some(suffix) = identifier.strip_prefix(SETTINGS_ROW_PREFIX) else {
        return false;
    };

    !suffix.is_empty() && !identifier.starts_with(ASTRAL_ROW_PREFIX)
}

pub(super) fn settings_category_anchors(batch: &Batch<'_>, accessibility: u16) -> Vec<i32> {
    let candidate = |span: &&Span| {
        span.op == Op::Create
            && find_string(batch_of(batch.bytes, span), span, accessibility)
                .is_some_and(is_settings_row_identifier)
    };

    let mut anchors: Vec<_> = batch.spans.iter().filter(candidate).collect();
    anchors.sort_by_key(|span| {
        find_string(batch_of(batch.bytes, span), span, accessibility) != Some(ANCHOR)
    });
    anchors.into_iter().map(|span| span.id).collect()
}

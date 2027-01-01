use crate::children::{discord_children, node_record};

use super::{
    Batch, Navigator, Ordering, ROLE_COUNT, Role, Span, State, TEMPLATE_SOURCE, Tag, batch_of,
    type_is,
};

const SETTINGS_ANCESTOR_LIMIT: usize = 8;

pub(super) fn store_template(state: &mut State, batch: &Batch, role: Role, id: i32) -> bool {
    let Some(span) = batch.creation(id) else {
        return false;
    };

    let source = TEMPLATE_SOURCE.load(Ordering::Relaxed).cast_const();

    let bytes = if source.is_null() {
        batch.bytes
    } else {
        source
    };

    let data = batch_of(bytes, span);
    state.templates[role as usize] = Some(data[span.start..span.end].to_vec());
    true
}

/// The scroll view that holds the settings list and its content, the view with the page's padding.
///
/// Discord may put more views between the two, and then the list itself has no padding.
fn scroll_and_content(batch: &Batch, list: i32) -> (i32, i32) {
    let mut content = list;
    let mut ancestor = batch.parent(list);

    for _ in 0..SETTINGS_ANCESTOR_LIMIT {
        let is_scroll = batch
            .creation(ancestor)
            .is_some_and(|span| type_is(batch_of(batch.bytes, span), span, b"scroll"));

        if ancestor == 0 || is_scroll {
            return (ancestor, content);
        }

        content = ancestor;
        ancestor = batch.parent(ancestor);
    }

    (0, list)
}

/// Whether Discord made a view before astral watched, so that nothing is known of it but its children.
fn was_made_unseen(id: i32) -> bool {
    node_record(id).is_none_or(|record| record.kind.is_empty())
}

/// Takes the unseen view that holds the settings screen for the navigator, which Discord makes first of all.
fn adopt_navigator(state: &mut State, id: i32, shown: i32) {
    let children = discord_children(id);
    let index = children.iter().position(|child| *child == shown);

    state.navigators.push(Navigator {
        id,
        index: index.map_or(0, |index| index as i32),
        children,
    });
}

pub(super) fn capture_templates(state: &mut State, batch: &Batch, row: i32) {
    let mut ids = [0i32; ROLE_COUNT];
    let set = |ids: &mut [i32; ROLE_COUNT], role: Role, id: i32| ids[role as usize] = id;
    let get = |ids: &[i32; ROLE_COUNT], role: Role| ids[role as usize];
    set(&mut ids, Role::Row, row);

    for (role, from) in [
        (Role::Card, Role::Row),
        (Role::Group, Role::Card),
        (Role::List, Role::Group),
    ] {
        let parent = batch.parent(get(&ids, from));
        set(&mut ids, role, parent);
    }

    let list = get(&ids, Role::List);
    let (scroll, content) = scroll_and_content(batch, list);
    set(&mut ids, Role::Scroll, scroll);
    set(&mut ids, Role::List, content);

    for (role, from) in [
        (Role::Container, Role::Scroll),
        (Role::Column, Role::Container),
        (Role::Phone, Role::Column),
        (Role::Root, Role::Phone),
    ] {
        let parent = batch.parent(get(&ids, from));
        set(&mut ids, role, parent);
    }

    let container = get(&ids, Role::Container);
    set(&mut ids, Role::Spacer, batch.child_at(container, 0));
    set(&mut ids, Role::Hairline, batch.child_at(container, 1));

    if batch.child_at(container, 2) != get(&ids, Role::Scroll) || get(&ids, Role::Scroll) == 0 {
        state.template_failure = if get(&ids, Role::Scroll) != 0 {
            "the scroll view is not the container's third child"
        } else {
            "the row's ancestors do not reach a scroll view"
        }
        .into();
        return;
    }

    let first = |ids: &[i32; ROLE_COUNT], role: Role| batch.child_at(ids[role as usize], 0);
    set(&mut ids, Role::HeaderBar, batch.child_at(container, 3));
    let value = first(&ids, Role::HeaderBar);
    set(&mut ids, Role::HeaderLeft, value);
    let value = first(&ids, Role::HeaderLeft);
    set(&mut ids, Role::HeaderLeftInner, value);
    let value = first(&ids, Role::HeaderLeftInner);
    set(&mut ids, Role::HeaderLeftPad, value);
    let value = first(&ids, Role::HeaderLeftPad);
    set(&mut ids, Role::Back, value);
    let value = first(&ids, Role::Back);
    set(&mut ids, Role::BackStack, value);
    let value = first(&ids, Role::BackStack);
    set(&mut ids, Role::BackStackInner, value);
    let value = first(&ids, Role::BackStackInner);
    set(&mut ids, Role::BackIcon, value);
    let has_pad = get(&ids, Role::BackIcon) != 0;

    if !has_pad {
        let value = get(&ids, Role::HeaderLeftPad);
        set(&mut ids, Role::Back, value);
        set(&mut ids, Role::HeaderLeftPad, 0);
        let value = first(&ids, Role::Back);
        set(&mut ids, Role::BackStack, value);
        let value = first(&ids, Role::BackStack);
        set(&mut ids, Role::BackStackInner, value);
        let value = first(&ids, Role::BackStackInner);
        set(&mut ids, Role::BackIcon, value);
    }

    let value = batch.child_at(get(&ids, Role::HeaderBar), 1);
    set(&mut ids, Role::TitleWrap, value);
    let title = batch.first_text(get(&ids, Role::TitleWrap));
    set(&mut ids, Role::Title, title);
    let holder = batch.parent(title);
    let has_inner = holder != get(&ids, Role::TitleWrap);
    set(&mut ids, Role::TitleInner, holder);

    let value = first(&ids, Role::Group);
    set(&mut ids, Role::GroupHeader, value);
    let value = batch.child_at(get(&ids, Role::Card), 1);
    set(&mut ids, Role::Separator, value);
    let value = first(&ids, Role::Separator);
    set(&mut ids, Role::SeparatorLine, value);
    set(&mut ids, Role::RowContent, batch.child_at(row, 0));
    let value = first(&ids, Role::RowContent);
    set(&mut ids, Role::RowIcon, value);
    let value = batch.first_text(batch.child_at(get(&ids, Role::RowContent), 1));
    set(&mut ids, Role::RowTitle, value);
    let value = batch.child_at(get(&ids, Role::RowContent), 2);
    set(&mut ids, Role::RowTrailing, value);
    let value = first(&ids, Role::RowTrailing);
    set(&mut ids, Role::RowChevron, value);
    let mut ancestor = get(&ids, Role::Root);
    let mut screen = 0;
    let mut navigator = None;
    let mut unseen = None;

    for _ in 0..SETTINGS_ANCESTOR_LIMIT {
        screen = ancestor;
        let parent = batch.parent(ancestor);

        ancestor = if parent == 0 {
            crate::children::wire_discord_parent(ancestor)
        } else {
            parent
        };

        if ancestor == 0 {
            break;
        }

        if state
            .navigators
            .iter()
            .any(|navigator| navigator.id == ancestor)
        {
            navigator = Some(ancestor);
            break;
        }

        if unseen.is_none() && was_made_unseen(ancestor) {
            unseen = Some((ancestor, screen));
        }
    }

    if navigator.is_none()
        && let Some((id, shown)) = unseen
    {
        adopt_navigator(state, id, shown);
        navigator = Some(id);
        screen = shown;
    }

    let Some(navigator) = navigator else {
        state.template_failure = "the settings root has no known navigator ancestor".into();
        return;
    };

    for (index, id) in ids.iter().enumerate() {
        if (index == Role::HeaderLeftPad as usize && !has_pad)
            || (index == Role::TitleInner as usize && !has_inner)
        {
            continue;
        }

        let role = ROLES[index];

        if !store_template(state, batch, role, *id) {
            state.template_failure = format!("settings template role {index} was missing");
            return;
        }
    }

    state.template_failure.clear();
    state.settings_navigator = navigator;
    state.settings_screen = screen;
    state.header_has_pad = has_pad;
    state.title_has_inner = has_inner;
    state.templates_ready = true;
}

pub(super) const ROLES: [Role; ROLE_COUNT] = [
    Role::Root,
    Role::Phone,
    Role::Column,
    Role::Container,
    Role::Spacer,
    Role::Hairline,
    Role::Scroll,
    Role::List,
    Role::HeaderBar,
    Role::HeaderLeft,
    Role::HeaderLeftInner,
    Role::HeaderLeftPad,
    Role::Back,
    Role::BackStack,
    Role::BackStackInner,
    Role::BackIcon,
    Role::TitleWrap,
    Role::TitleInner,
    Role::Title,
    Role::Group,
    Role::GroupHeader,
    Role::Card,
    Role::Row,
    Role::RowContent,
    Role::RowIcon,
    Role::RowTitle,
    Role::RowTrailing,
    Role::RowChevron,
    Role::Separator,
    Role::SeparatorLine,
];

pub(super) fn integer_property(bytes: &[u8], span: &Span, wanted: u16) -> Option<i32> {
    let mut cursor = crate::cursor::Cursor::new(bytes, span.start + 5);
    let count = cursor.read16();

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && tag == Tag::Int {
            return Some(cursor.read32() as i32);
        }

        cursor.skip_value(tag, 0);
    }

    None
}

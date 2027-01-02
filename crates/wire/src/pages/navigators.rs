use super::{
    Batch, MAX_NAVIGATOR_CHILDREN, Navigator, Op, Out, State, batch_of, c_int, child,
    integer_property, properties, put_children, put_index, put_removal, type_is,
};

const MAX_NAVIGATORS: usize = 32;

pub(super) fn remove_all_pages(out: &mut Out, state: &mut State) {
    while let Some(page) = state.pages.pop() {
        put_removal(out, &page.ids);
    }
}

pub(super) fn removed_in(batch: &Batch) -> std::collections::HashSet<i32> {
    let mut removed: std::collections::HashSet<i32> = crate::children::removed_descendants()
        .iter()
        .copied()
        .collect();

    for span in batch.spans.iter().filter(|span| span.op == Op::Remove) {
        let data = batch_of(batch.bytes, span);
        removed.extend((0..span.child_count).map(|position| child(data, span, position)));
    }

    removed
}

pub(super) fn forget_removed_navigators(state: &mut State, batch: &Batch) {
    let removed = removed_in(batch);

    if removed.is_empty() {
        return;
    }

    state
        .navigators
        .retain(|navigator| !removed.contains(&navigator.id));

    if removed.contains(&state.settings_navigator) {
        state.settings_navigator = 0;
        state.templates_ready = false;

        for page in &state.pages {
            crate::shader::forget_all(&page.ids);
        }

        state.pages.clear();
    }
}

pub(super) fn track_navigators(
    state: &mut State,
    batch: &Batch,
    out: &mut Out,
    changed: &mut c_int,
    original: &[u8],
) {
    let index_key = properties::current().index;
    let mut restored_settings_stack = false;
    forget_removed_navigators(state, batch);

    for span in batch.spans {
        let data = batch_of(batch.bytes, span);

        if span.op == Op::Create
            && type_is(data, span, b"navigator")
            && state.navigator(span.id).is_none()
            && state.navigators.len() < MAX_NAVIGATORS
        {
            state.navigators.push(Navigator {
                id: span.id,
                ..Navigator::default()
            });
        }

        if span.op != Op::Update && span.op != Op::SetChildren {
            continue;
        }

        let settings = state.settings_navigator;

        if span.op == Op::SetChildren && span.child_count as usize <= MAX_NAVIGATOR_CHILDREN {
            let children: Vec<_> = (0..span.child_count)
                .map(|position| child(data, span, position))
                .collect();

            if span.id == settings
                && let Some(base) = state.pages.first()
            {
                let unchanged = children == base.previous_children
                    && batch
                        .spans
                        .iter()
                        .filter(|update| update.id == settings && update.op == Op::Update)
                        .all(|update| {
                            integer_property(batch_of(batch.bytes, update), update, index_key)
                                .is_none_or(|index| index == base.previous_index)
                        });

                if *changed == 0 {
                    out.put(original);
                }

                *changed = 1;

                if unchanged && let Some(navigator) = state.navigator(settings) {
                    put_children(out, settings, &navigator.children);
                    put_index(out, settings, navigator.children.len() as i32 - 1);
                    restored_settings_stack = true;
                    continue;
                }

                restored_settings_stack = false;
                remove_all_pages(out, state);
            }

            if let Some(navigator) = state.navigator(span.id)
                && navigator.children != children
            {
                navigator.children = children;
                state.navigations += 1;
            }
        }

        if span.op == Op::Update
            && !(restored_settings_stack && span.id == settings)
            && let Some(value) = integer_property(data, span, index_key)
            && let Some(navigator) = state.navigator(span.id)
            && navigator.index != value
        {
            navigator.index = value;
            state.navigations += 1;
        }
    }
}

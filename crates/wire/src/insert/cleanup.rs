use super::{
    Op, Out, PathBase, Span, State, Writer, batch_avatar_user, batch_of, child, list_children,
    path_steps, put_target_children, remember_children, remove_inserted, stop_players, unpublish,
};

const PATH_BASES: usize = 256;

pub(super) fn clear_abandoned(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    writer: &mut Writer,
) {
    let gone = crate::children::removed_descendants();

    for (id, mut target) in core::mem::take(&mut state.abandoned) {
        if gone.contains(&id) || removed_in(bytes, spans, id) {
            state.orphaned_players.append(&mut target.players);
            continue;
        }

        if !spans.is_empty()
            && let Some(children) = list_children(bytes, spans, id)
        {
            remember_children(&mut target, children.into_iter());
        }

        let mut staged = Out::default();
        remove_inserted(&mut staged, &mut target);

        if !state.targets.contains_key(&id) {
            put_target_children(&mut staged, id, &target);
            unpublish(id);
        }

        writer.append(&staged);
        staged.discard();
    }
}

pub(super) fn removed_in(bytes: *const u8, spans: &[Span], id: i32) -> bool {
    spans
        .iter()
        .filter(|span| span.op == Op::Remove)
        .any(|span| {
            let data = batch_of(bytes, span);
            (0..span.child_count).any(|position| child(data, span, position) == id)
        })
}

pub(super) fn remove_orphans(state: &mut State, writer: &mut Writer) {
    if state.orphans.is_empty() {
        return;
    }

    let mut staged = Out::default();
    stop_players(&mut staged, &mut state.orphaned_players);
    staged.put_op(Op::Remove);
    staged.put32(state.orphans.len() as u32);

    for id in state.orphans.drain(..) {
        staged.put(&id.to_le_bytes());
    }

    writer.append(&staged);
    staged.discard();
}

fn forget_bases(state: &mut State, removed: &[i32]) {
    let targets = &mut state.targets;

    state.bases.retain(|base| {
        let gone = removed.contains(&base.node);

        if gone
            && let Some(target) = targets.get_mut(&base.resolved)
            && target.identifier == base.identifier
        {
            target.left_behind = true;
        }

        !gone
    });
}

pub(super) fn note_bases(state: &mut State, bytes: *const u8, spans: &[Span]) {
    forget_bases(state, &crate::children::removed_descendants());

    for span in spans {
        let data = batch_of(bytes, span);

        if span.op == Op::Remove {
            let removed: Vec<i32> = (0..span.child_count)
                .map(|position| child(data, span, position))
                .collect();
            forget_bases(state, &removed);
            continue;
        }

        if span.op != Op::Create && span.op != Op::Update {
            continue;
        }

        let Some(identifier) = crate::identifiers::accessibility_id(data, span) else {
            continue;
        };

        if !state
            .prefixes
            .iter()
            .any(|prefix| path_steps(prefix, identifier).is_some())
        {
            continue;
        }

        note_base(state, span.id, identifier, batch_avatar_user(spans));
    }
}

pub(super) fn note_base(state: &mut State, node: i32, identifier: &[u8], user: u64) {
    if let Some(existing) = state.bases.iter().find(|base| base.node == node)
        && existing.identifier == identifier
    {
        return;
    }

    if let Some(stale) = state
        .bases
        .iter()
        .find(|base| base.node == node)
        .map(|base| base.resolved)
        && stale > 0
    {
        if let Some(target) = state
            .targets
            .get(&stale)
            .filter(|target| target.players.is_empty())
        {
            state.orphans.extend(target.inserted.iter().copied());
        }

        state.discard(stale);
    }

    let base = PathBase {
        node,
        identifier: identifier.to_vec(),
        resolved: 0,
        searched: Vec::new(),
        user,
    };

    match state
        .bases
        .iter()
        .position(|existing| existing.node == node)
    {
        Some(index) => state.bases[index] = base,
        None if state.bases.len() < PATH_BASES => state.bases.push(base),
        None => state.bases[node.unsigned_abs() as usize % PATH_BASES] = base,
    }
}

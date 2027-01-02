use super::{
    Arc, HashSet, MOST_OTHER_WAYS, Op, Out, PathBase, Span, State, TARGET_CHILDREN, Target,
    batch_avatar_user, batch_of, c_int, evaluate, find_flag, find_string, follow_path,
    known_children, list_children, path_steps, properties, remember_children, split_path,
    wire_creation,
};

pub(super) struct Writer<'a> {
    pub(super) out: &'a mut Out,
    pub(super) changed: &'a mut c_int,
    pub(super) original: &'a [u8],
}

impl Writer<'_> {
    pub(super) fn append(&mut self, staged: &Out) {
        if *self.changed == 0 {
            self.out.put(self.original);
        }

        *self.changed = 1;
        self.out
            .put(unsafe { core::slice::from_raw_parts(staged.bytes, staged.length) });
    }
}

pub(super) fn insert_at_paths(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    (node, base): (i32, &mut PathBase),
    writer: &mut Writer,
) {
    let prefixes = Arc::clone(&state.prefixes);

    for prefix in &prefixes.paths {
        let Some(steps) = path_steps(prefix, &base.identifier) else {
            continue;
        };

        let resolved = follow_path(bytes, spans, node, steps, &mut base.searched);

        if resolved <= 0 {
            continue;
        }

        base.resolved = resolved;

        let wildcard = split_path(prefix).is_some();
        let (identifier, kind) = if wildcard {
            (base.identifier.as_slice(), steps)
        } else {
            (prefix.as_slice(), b"view".as_slice())
        };

        if let Some(target) = state.targets.get_mut(&resolved) {
            if !target.left_behind || target.identifier == base.identifier {
                target.left_behind = false;

                if target.is_reached_by(identifier, kind)
                    || target.other_ways.len() >= MOST_OTHER_WAYS
                {
                    continue;
                }

                target.other_ways.push((identifier.to_vec(), kind.to_vec()));
                let mut staged = Out::default();

                if evaluate(&mut staged, &prefixes, resolved, target, true) {
                    writer.append(&staged);
                }

                staged.discard();
                continue;
            }

            state.abandon(resolved);
        }

        if !state.has_room_for(resolved) {
            continue;
        }

        let mut target = Target {
            identifier: identifier.to_vec(),
            kind: kind.to_vec(),
            user: if base.user != 0 {
                base.user
            } else {
                batch_avatar_user(spans)
            },
            ..Target::default()
        };

        if let Some(creation) =
            unsafe { wire_creation(spans.as_ptr(), spans.len(), resolved).as_ref() }
        {
            remember_state(&mut target, batch_of(bytes, creation), creation);
        }

        match list_children(bytes, spans, resolved) {
            Some(children) => remember_children(&mut target, children.into_iter()),
            None => {
                target.children = known_children(resolved)
                    .into_iter()
                    .take(TARGET_CHILDREN)
                    .collect()
            }
        }

        let mut staged = Out::default();

        if evaluate(&mut staged, &prefixes, resolved, &mut target, false) {
            writer.append(&staged);
        }

        staged.discard();
        state.track(resolved, target);
    }
}

pub(super) fn resolve_paths(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    writer: &mut Writer,
) {
    let mut bases = core::mem::take(&mut state.bases);
    let relisted: HashSet<i32> = spans
        .iter()
        .filter(|span| span.op != Op::Remove && span.op != Op::SetRoot)
        .map(|span| span.id)
        .collect();

    for (node, base) in &mut bases {
        let is_settled = match state.targets.get(&base.resolved) {
            Some(target) => !target.left_behind,
            None => !base.may_resolve(&relisted),
        };

        if is_settled && !core::mem::take(&mut base.has_new_paths) {
            continue;
        }

        base.has_new_paths = false;

        base.searched.clear();
        insert_at_paths(state, bytes, spans, (*node, base), writer);
    }

    state.bases = bases;
}

pub(super) fn remember_state(target: &mut Target, data: &[u8], span: &Span) {
    let properties = properties::current();
    target.checked = find_flag(data, span, properties.accessibility_checked);
    target.label = find_string(data, span, properties.accessibility_label)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
}

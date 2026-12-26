use super::{
    IMAGE_SELECTOR, Out, PICKER_ANCESTORS, PICKER_IMAGE_SELECTOR, Span, State, TARGET_CHILDREN,
    Target, Writer, batch_of, evaluate, find_string, in_picker_preview, known_children,
    list_children, prefix_length, properties, read_identifier, remember_children, type_is,
    wire_creation, wire_discord_parent, wire_parent_of,
};

pub(super) fn image_selector(prefixes: &[Vec<u8>], namespace: &[u8], uri: &[u8]) -> bool {
    prefixes
        .iter()
        .filter_map(|prefix| prefix.strip_prefix(namespace))
        .any(|selector| !selector.is_empty() && uri.starts_with(selector))
}

pub(super) fn image_parent(bytes: *const u8, spans: &[Span], node: i32) -> i32 {
    let parent = unsafe { wire_parent_of(bytes, spans.as_ptr(), spans.len(), node) };

    if parent > 0 {
        parent
    } else {
        wire_discord_parent(node)
    }
}

pub(super) fn containing_sheet(bytes: *const u8, spans: &[Span], mut node: i32) -> Option<i32> {
    for _ in 0..PICKER_ANCESTORS {
        if node <= 0 {
            break;
        }

        if let Some(creation) = unsafe { wire_creation(spans.as_ptr(), spans.len(), node).as_ref() }
            && type_is(batch_of(bytes, creation), creation, b"sheet")
        {
            return Some(node);
        }

        node = image_parent(bytes, spans, node);
    }

    None
}

pub(super) fn insert_at_image(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    span: &Span,
    writer: &mut Writer,
) {
    let data = batch_of(bytes, span);
    let properties = properties::current();

    let Some(uri) = find_string(data, span, properties.uri) else {
        return;
    };

    let namespace = if image_selector(&state.prefixes, PICKER_IMAGE_SELECTOR, uri)
        && in_picker_preview(bytes, spans, span.id)
    {
        PICKER_IMAGE_SELECTOR
    } else if image_selector(&state.prefixes, IMAGE_SELECTOR, uri) {
        IMAGE_SELECTOR
    } else {
        return;
    };

    let parent = image_parent(bytes, spans, span.id);

    if parent <= 0 || state.targets.contains_key(&parent) || !state.has_room_for(parent) {
        return;
    }

    let creation = unsafe { wire_creation(spans.as_ptr(), spans.len(), parent).as_ref() };
    let parent_identifier = creation
        .and_then(|creation| read_identifier(batch_of(bytes, creation), creation))
        .map(|(identifier, _)| identifier.to_vec())
        .unwrap_or_default();
    let mut identifier = namespace.to_vec();
    identifier.extend_from_slice(uri);

    let mut target = Target {
        image: span.id,
        identifier,
        parent: parent_identifier,
        kind: b"image".to_vec(),
        ..Target::default()
    };

    if let Some(children) = list_children(bytes, spans, parent) {
        remember_children(&mut target, children.into_iter());
    }

    let prefixes = state.prefixes.clone();
    let mut staged = Out::default();

    if evaluate(&mut staged, &prefixes, parent, &mut target, false) {
        writer.append(&staged);
    }

    staged.discard();
    state.track(parent, target);
}

pub(super) fn follow_image(
    state: &mut State,
    prefixes: &[Vec<u8>],
    data: &[u8],
    span: &Span,
    writer: &mut Writer,
) {
    let Some((parent, target)) = state
        .targets
        .iter_mut()
        .find(|(_, target)| target.image == span.id)
    else {
        return;
    };

    let Some(uri) = find_string(data, span, properties::current().uri) else {
        return;
    };

    let namespace = if target.identifier.starts_with(PICKER_IMAGE_SELECTOR) {
        PICKER_IMAGE_SELECTOR
    } else {
        IMAGE_SELECTOR
    };

    let identifier = [namespace, uri].concat();

    if target.identifier == identifier {
        return;
    }

    target.identifier = identifier;
    let mut staged = Out::default();

    if evaluate(&mut staged, prefixes, *parent, target, false) {
        writer.append(&staged);
    }

    staged.discard();
}

pub(super) fn retarget(
    state: &mut State,
    prefixes: &[Vec<u8>],
    data: &[u8],
    span: &Span,
    writer: &mut Writer,
) {
    let Some(identifier) = crate::identifiers::accessibility_id(data, span) else {
        return;
    };

    let tracked = state
        .targets
        .get(&span.id)
        .map(|target| target.identifier.clone());

    if tracked.as_deref() == Some(identifier) {
        return;
    }

    if prefix_length(prefixes, identifier) == 0 {
        if tracked.is_some() {
            state.abandon(span.id);
        }

        return;
    }

    if !state.has_room_for(span.id) {
        return;
    }

    let mut target = state.targets.remove(&span.id).unwrap_or_else(|| Target {
        children: known_children(span.id)
            .into_iter()
            .take(TARGET_CHILDREN)
            .collect(),
        ..Target::default()
    });
    target.identifier = identifier.to_vec();
    let mut staged = Out::default();

    if evaluate(&mut staged, prefixes, span.id, &mut target, false) {
        writer.append(&staged);
    }

    staged.discard();
    state.track(span.id, target);
}

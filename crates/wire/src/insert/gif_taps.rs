use super::{
    HashMap, Mutex, Op, Out, PICKER_ANCESTORS, Span, State, VecDeque, Writer, batch_of, child,
    containing_sheet, find_string, image_parent, list_children, properties, type_is, wire_creation,
};

const GIF_PICK_IDENTIFIER: &str = "expression.gif:";
const GIF_TARGET_CAPACITY: usize = 256;
const GIF_CACHE_CAPACITY: usize = 512;

#[derive(Default)]
pub(super) struct GifPicker {
    pub(super) sources: VecDeque<(String, String)>,
    pub(super) targets: HashMap<i32, (i32, String)>,
}

pub(super) static GIF_PICKER: Mutex<Option<GifPicker>> = Mutex::new(None);

pub fn remember_gif_results(body: &[u8]) {
    let Ok(serde_json::Value::Array(results)) = serde_json::from_slice(body) else {
        return;
    };

    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let picker = picker.get_or_insert_with(GifPicker::default);

    for result in results.iter().take(GIF_CACHE_CAPACITY) {
        let Some(url) = result["url"].as_str().filter(|url| valid_gif_url(url)) else {
            continue;
        };

        for source in ["preview", "src", "gif_src"]
            .into_iter()
            .filter_map(|key| result[key].as_str())
        {
            if !valid_gif_url(source) {
                continue;
            }

            picker.sources.retain(|(previous, _)| previous != source);

            if picker.sources.len() == GIF_CACHE_CAPACITY {
                picker.sources.pop_front();
            }

            picker
                .sources
                .push_back((source.to_owned(), url.to_owned()));
        }
    }
}

pub(super) fn valid_gif_url(url: &str) -> bool {
    url.len() <= 2048
        && url.starts_with("https://")
        && !url.bytes().any(|byte| byte.is_ascii_whitespace())
}

pub fn gif_pick_url(identifier: &str) -> Option<String> {
    let node = identifier
        .strip_prefix(GIF_PICK_IDENTIFIER)?
        .parse::<i32>()
        .ok()?;

    GIF_PICKER
        .lock()
        .ok()?
        .as_ref()?
        .targets
        .get(&node)
        .map(|(_, url)| url.clone())
}

pub(super) fn in_picker_preview(bytes: *const u8, spans: &[Span], node: i32) -> bool {
    let Some(sheet) = containing_sheet(bytes, spans, node) else {
        return false;
    };

    spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .any(|span| {
            crate::identifiers::accessibility_id(batch_of(bytes, span), span)
                .is_some_and(|name| name.starts_with(b"draft-sheet-"))
                && containing_sheet(bytes, spans, span.id) == Some(sheet)
        })
}

pub(super) fn gif_tile_image(bytes: *const u8, spans: &[Span], span: &Span) -> Option<(i32, i32)> {
    let data = batch_of(bytes, span);

    if span.op == Op::Create && type_is(data, span, b"image") {
        let parent = image_parent(bytes, spans, span.id);
        return (parent > 0).then_some((parent, span.id));
    }

    (span.op == Op::SetChildren && span.child_count == 1).then(|| (span.id, child(data, span, 0)))
}

pub(super) fn image_uri(bytes: *const u8, spans: &[Span], image: i32) -> Option<String> {
    let Some(creation) = (unsafe { wire_creation(spans.as_ptr(), spans.len(), image).as_ref() })
    else {
        return crate::media::media_of(image);
    };

    let data = batch_of(bytes, creation);

    if !type_is(data, creation, b"image") {
        return None;
    }

    find_string(data, creation, properties::current().uri)
        .and_then(|uri| core::str::from_utf8(uri).ok())
        .map(str::to_owned)
}

pub(super) fn single_child_stack(
    bytes: *const u8,
    spans: &[Span],
    parent: i32,
    image: i32,
) -> bool {
    let typed = unsafe { wire_creation(spans.as_ptr(), spans.len(), parent).as_ref() }
        .is_none_or(|creation| type_is(batch_of(bytes, creation), creation, b"stack"));
    let children = list_children(bytes, spans, parent)
        .unwrap_or_else(|| crate::children::discord_children(parent));

    typed && children == [image]
}

pub(super) fn inside_expression_picker(
    state: &State,
    bytes: *const u8,
    spans: &[Span],
    parent: i32,
) -> bool {
    let mut ancestor = image_parent(bytes, spans, parent);

    for _ in 0..PICKER_ANCESTORS {
        if ancestor <= 0 {
            return false;
        }

        if state
            .seen
            .get(&ancestor)
            .is_some_and(|id| id == b"xp-sheet")
        {
            return true;
        }

        ancestor = image_parent(bytes, spans, ancestor);
    }

    false
}

pub(super) fn remember_gif_tap(
    state: &State,
    bytes: *const u8,
    spans: &[Span],
    span: &Span,
    writer: &mut Writer,
) {
    let Some((parent, image)) = gif_tile_image(bytes, spans, span) else {
        return;
    };

    if state.seen.contains_key(&parent) {
        return;
    }

    let Some(uri) = image_uri(bytes, spans, image).filter(|uri| valid_gif_url(uri)) else {
        return;
    };

    if !single_child_stack(bytes, spans, parent, image)
        || !inside_expression_picker(state, bytes, spans, parent)
    {
        return;
    }

    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let picker = picker.get_or_insert_with(GifPicker::default);

    if picker
        .targets
        .get(&parent)
        .is_some_and(|(known, _)| *known == image)
    {
        return;
    }

    let url = picker
        .sources
        .iter()
        .rev()
        .find(|(source, _)| *source == uri)
        .map_or(uri, |(_, url)| url.clone());

    if picker.targets.len() >= GIF_TARGET_CAPACITY
        && let Some(oldest) = picker.targets.keys().min().copied()
    {
        picker.targets.remove(&oldest);
    }

    picker.targets.insert(parent, (image, url));
    let mut staged = Out::default();
    staged.update(parent, 1);
    staged.prop_string(
        properties::current().accessibility_id,
        format!("{GIF_PICK_IDENTIFIER}{parent}").as_bytes(),
    );
    writer.append(&staged);
    staged.discard();
}

pub(super) fn forget_gif_taps(bytes: *const u8, spans: &[Span]) {
    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let Some(picker) = picker.as_mut() else {
        return;
    };

    for span in spans {
        if span.op == Op::Create {
            picker.targets.remove(&span.id);
            picker.targets.retain(|_, (image, _)| *image != span.id);
        } else if span.op == Op::Update
            && find_string(batch_of(bytes, span), span, properties::current().uri).is_some()
        {
            picker.targets.retain(|_, (image, _)| *image != span.id);
        } else if span.op == Op::Remove {
            let data = batch_of(bytes, span);

            for position in 0..span.child_count {
                let removed = child(data, span, position);
                picker.targets.remove(&removed);
                picker.targets.retain(|_, (image, _)| *image != removed);
            }
        }
    }
}

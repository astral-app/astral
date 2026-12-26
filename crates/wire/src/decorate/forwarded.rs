use super::{
    Batch, CONTENT_PREFIX, EMBEDDED_MEDIA_DEPTH, FORWARDED_MESSAGE, HashMap, HashSet, Mutex, Op,
    Span, find_string, known_parent_of, properties, string_is,
};

static FORWARDED: Mutex<Option<HashSet<i32>>> = Mutex::new(None);
const FORWARDED_WRAPPER_DEPTH: usize = 2;
const FORWARDED_CAPACITY: usize = 256;

pub(super) fn is_forwarded_message(batch: &Batch, id: i32) -> bool {
    let properties = properties::current();
    let created = batch.creation(id).is_some_and(|creation| {
        string_is(
            batch.bytes,
            creation,
            properties.accessibility_id,
            FORWARDED_MESSAGE,
        )
    });

    if created {
        remember_forwarded(id);
        return true;
    }

    remembered_forwarded(id)
}

pub(super) fn remembered_forwarded(id: i32) -> bool {
    FORWARDED
        .lock()
        .is_ok_and(|forwarded| forwarded.as_ref().is_some_and(|ids| ids.contains(&id)))
}

pub(super) fn remember_forwarded(id: i32) {
    if let Ok(mut forwarded) = FORWARDED.lock() {
        let ids = forwarded.get_or_insert_with(HashSet::default);

        if ids.len() >= FORWARDED_CAPACITY {
            ids.clear();
        }

        ids.insert(id);
    }
}

pub(super) fn forwarded_ancestor(batch: &Batch, links: &HashMap<i32, i32>, id: i32) -> Option<i32> {
    let mut node = id;

    for _ in 0..EMBEDDED_MEDIA_DEPTH {
        let parent = known_parent_of(links, node);

        if parent == 0 {
            return None;
        }

        if is_forwarded_message(batch, parent) {
            return Some(parent);
        }

        node = parent;
    }

    None
}

pub(super) fn is_content_block(batch: &Batch, span: &Span) -> bool {
    let identifier = properties::current().accessibility_id;
    let content = (span.op == Op::Create || span.op == Op::Update)
        && find_string(batch.bytes, span, identifier)
            .is_some_and(|text| text.starts_with(CONTENT_PREFIX));
    content
        || (span.op == Op::Create && string_is(batch.bytes, span, identifier, FORWARDED_MESSAGE))
}

pub(super) fn forwarded_wrapper(batch: &Batch, links: &HashMap<i32, i32>, forward: i32) -> i32 {
    let identifier = properties::current().accessibility_id;
    let mut block = forward;

    for _ in 0..FORWARDED_WRAPPER_DEPTH {
        let parent = known_parent_of(links, block);
        let only_child = batch.list(parent).is_some_and(|list| list.child_count == 1);
        let plain = batch
            .creation(parent)
            .is_some_and(|creation| find_string(batch.bytes, creation, identifier).is_none());

        if parent == 0 || !only_child || !plain {
            break;
        }

        block = parent;
    }

    block
}

pub(super) fn lift_forwarded_blocks(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    contents: &mut [i32],
) {
    for content in contents.iter_mut() {
        if is_forwarded_message(batch, *content) {
            *content = forwarded_wrapper(batch, links, *content);
            remember_forwarded(*content);
        }
    }
}

pub(super) fn drop_forwarded_parts(
    batch: &Batch,
    links: &HashMap<i32, i32>,
    blocks: &mut Vec<i32>,
) {
    blocks.retain(|block| forwarded_ancestor(batch, links, *block).is_none());
}

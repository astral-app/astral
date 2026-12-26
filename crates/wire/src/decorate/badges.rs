use super::{
    AstralTag, HashMap, Mutex, Span, c_char, field, find_string, lock, number_property, properties,
    string_is, type_is,
};

static BADGES: Mutex<Option<HashMap<i32, Vec<u8>>>> = Mutex::new(None);
const BADGE_JOINER: &[u8] = " · ".as_bytes();
const BADGE_RADIUS: f64 = 8.0;
const BADGE_HEIGHT: f64 = 16.0;
const MAX_BADGE_LABEL: usize = 12;
const MAX_BADGES: usize = 1024;

pub(super) fn with_badges<T>(work: impl FnOnce(&mut HashMap<i32, Vec<u8>>) -> T) -> T {
    let mut guard = lock(&BADGES);
    work(guard.get_or_insert_with(HashMap::default))
}

pub(super) fn badge_label<'a>(bytes: &'a [u8], span: &Span) -> Option<&'a [u8]> {
    let properties = properties::current();
    let shaped = type_is(bytes, span, b"view")
        && number_property(bytes, span, properties.height) == Some(BADGE_HEIGHT)
        && number_property(bytes, span, properties.radius) == Some(BADGE_RADIUS)
        && string_is(bytes, span, properties.role, b"image");
    shaped
        .then(|| find_string(bytes, span, properties.accessibility_label))
        .flatten()
        .filter(|label| !label.is_empty() && label.len() <= MAX_BADGE_LABEL)
}

pub(super) fn observe_badge(bytes: &[u8], span: &Span) {
    match badge_label(bytes, span) {
        Some(label) => with_badges(|badges| {
            if badges.len() < MAX_BADGES || badges.contains_key(&span.id) {
                badges.insert(span.id, label.to_vec());
            }
        }),
        None => with_badges(|badges| {
            badges.remove(&span.id);
        }),
    }
}

pub(super) fn joined_text(label: &[u8], text: &[c_char]) -> Vec<u8> {
    let joined = String::from_utf8_lossy(&[label, BADGE_JOINER, field(text)].concat()).into_owned();
    let mut end = joined.len().min(text.len() - 1);

    while !joined.is_char_boundary(end) {
        end -= 1;
    }

    joined.as_bytes()[..end].to_vec()
}

pub(super) fn absorb_badge(children: &[i32], tags: &mut [AstralTag]) -> i32 {
    let Some(tag) = tags.iter_mut().find(|tag| tag.joins_badge != 0) else {
        return 0;
    };

    let Some((badge, label)) = with_badges(|badges| {
        children
            .iter()
            .find_map(|child| badges.get(child).map(|label| (*child, label.clone())))
    }) else {
        return 0;
    };

    let text = joined_text(&label, &tag.text);
    tag.text = [0; 32];

    for (slot, byte) in tag.text.iter_mut().zip(&text) {
        *slot = *byte as c_char;
    }

    badge
}

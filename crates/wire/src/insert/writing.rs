use super::{
    ABSOLUTE, ALIGN, ANIMATED, Align, AstralInsertNode, BACKGROUND, BOLD, BTreeMap, COLOR, COVER,
    FILL, FILL_HEIGHT, FIXED, FOLLOWED, FONT_SIZE, HEIGHT, INSERT_HSCROLL, INSERT_IMAGE,
    INSERT_INPUT, INSERT_LOTTIE, INSERT_MOTION, INSERT_NATIVE, INSERT_PLAYER, INSERT_SLIDER,
    INSERT_TEXT, INSERT_VIEW, JUSTIFY, MARGIN, MUTED, Op, Out, PADDING, PULSE, RADIUS, ROW, TINT,
    Tag, WIDTH, properties, text_of,
};

const DEFAULT_SLIDER_STEPS: i32 = 100;
const MAX_NATIVE_DEPTH: u32 = 4;
pub(crate) const INPUT_PLACEHOLDER_COLOR: u32 = 0xFF94_9BA4;
pub(crate) const INPUT_EVENTS: [&[u8]; 2] = [b"changeText", b"submit"];

pub(super) fn property_count(node: &AstralInsertNode) -> u16 {
    let mut count = (node.fields & !(PULSE | FOLLOWED | INSERT_MOTION)).count_ones() as u16;
    count += u16::from(node.fields & ROW != 0);
    count -= u16::from(node.fields & ROW != 0 && node.fields & ALIGN != 0);
    count += u16::from(node.kind == INSERT_TEXT && !text_of(&node.text).is_empty());
    count += u16::from(node.kind == INSERT_IMAGE && !text_of(&node.uri).is_empty());
    count += 6 * u16::from(node.kind == INSERT_PLAYER && !text_of(&node.uri).is_empty());
    count += 2 * u16::from(node.kind == INSERT_LOTTIE && !text_of(&node.uri).is_empty());
    count += 2 * u16::from(node.kind == INSERT_SLIDER);
    count += input_property_count(node);
    count += native_props(node).len() as u16;
    let labelled = !text_of(&node.label).is_empty();
    count += u16::from(labelled);

    if !text_of(&node.tap).is_empty() {
        count += 2;
        let button = node.kind == INSERT_VIEW && !text_of(&node.text).is_empty();
        count += u16::from(button) + u16::from(button && !labelled);
    }

    count
}

pub(super) struct TextPiece<'a> {
    pub(super) text: &'a [u8],
    pub(super) emoji: Option<(u64, bool)>,
}

pub(super) fn emoji_token(text: &[u8]) -> Option<(usize, &[u8], u64, bool)> {
    let animated = text.starts_with(b"<a:");

    let name_start = if animated {
        3
    } else if text.starts_with(b"<:") {
        2
    } else {
        return None;
    };

    let close = text.iter().take(80).position(|byte| *byte == b'>')?;
    let inner = &text[name_start..close];
    let colon = inner.iter().position(|byte| *byte == b':')?;
    let (name, id) = (&inner[..colon], &inner[colon + 1..]);
    let named = (2..=32).contains(&name.len())
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let digits = id.len() <= 20 && id.iter().all(u8::is_ascii_digit);
    let id = crate::ids::parse_id(id);

    (named && digits && id != 0).then_some((close + 1, name, id, animated))
}

pub(super) fn text_pieces(text: &[u8]) -> Vec<TextPiece<'_>> {
    let mut pieces = Vec::new();
    let (mut start, mut cursor) = (0, 0);

    while cursor < text.len() && pieces.len() < 64 {
        let Some((length, name, id, animated)) = (text[cursor] == b'<')
            .then(|| emoji_token(&text[cursor..]))
            .flatten()
        else {
            cursor += 1;
            continue;
        };

        if cursor > start {
            pieces.push(TextPiece {
                text: &text[start..cursor],
                emoji: None,
            });
        }

        pieces.push(TextPiece {
            text: name,
            emoji: Some((id, animated)),
        });
        cursor += length;
        start = cursor;
    }

    if pieces.iter().all(|piece| piece.emoji.is_none()) {
        return Vec::new();
    }

    if start < text.len() {
        pieces.push(TextPiece {
            text: &text[start..],
            emoji: None,
        });
    }

    pieces
}

pub(super) fn put_text(out: &mut Out, node: &AstralInsertNode, text: &[u8]) {
    let properties = properties::current();
    let pieces = text_pieces(text);

    if pieces.is_empty() {
        out.prop_string(properties.text, text);
        return;
    }

    let colored = node.fields & COLOR != 0;

    let side = if node.fields & FONT_SIZE != 0 {
        node.font_size * 1.25
    } else {
        20.0
    };

    out.put16(properties.spans);
    out.put_tag(Tag::Array);
    out.put32(pieces.len() as u32);

    for piece in &pieces {
        out.put_tag(Tag::Map);
        out.put32(1 + u32::from(colored) + u32::from(piece.emoji.is_some()));
        out.prop_string(properties.text, piece.text);

        if colored {
            out.prop_long(properties.color, i64::from(node.color));
        }

        if let Some((id, animated)) = piece.emoji {
            let uri = format!(
                "https://cdn.discordapp.com/emojis/{id}.webp?size=48{}",
                if animated { "&animated=true" } else { "" }
            );
            out.put16(properties.image);
            out.put_tag(Tag::Map);
            out.put32(2);
            out.prop_string(properties.uri, uri.as_bytes());
            out.prop_number(properties.size, side);
        }
    }
}

pub(super) fn put_long(out: &mut Out, property: u16, value: u32) {
    out.put16(property);
    out.put_tag(Tag::Long);
    out.put(&i64::from(value).to_le_bytes());
}

pub(crate) fn put_node(out: &mut Out, id: i32, node: &AstralInsertNode) {
    let properties = properties::current();

    let kind: &[u8] = match node.kind {
        INSERT_TEXT => b"text",
        INSERT_IMAGE => b"image",
        INSERT_PLAYER => b"player",
        INSERT_LOTTIE => b"lottie",
        INSERT_HSCROLL => b"hscroll",
        INSERT_SLIDER => b"slider",
        INSERT_INPUT => b"input",
        INSERT_NATIVE => text_of(&node.native_kind),
        _ => b"view",
    };

    out.put_op(Op::Create);
    out.put(&id.to_le_bytes());
    out.put16(kind.len() as u16);
    out.put(kind);
    out.prop_count(property_count(node));
    let (text, uri, tap) = (text_of(&node.text), text_of(&node.uri), text_of(&node.tap));

    if node.kind == INSERT_TEXT && !text.is_empty() {
        put_text(out, node, text);
    }

    if node.kind == INSERT_IMAGE && !uri.is_empty() {
        let resolved = crate::decorate::icon_uri(uri).unwrap_or_default();
        out.prop_string(properties.uri, &resolved);
    }

    if node.kind == INSERT_LOTTIE && !uri.is_empty() {
        out.prop_string(properties.src, uri);
        out.prop_bool(properties.r#loop, true);
    }

    if node.kind == INSERT_INPUT {
        put_input(out, node, text);
    }

    if node.kind == INSERT_PLAYER && !uri.is_empty() {
        out.prop_string(properties.uri, uri);
        out.prop_bool(properties.playing, true);
        out.prop_bool(properties.looping, false);
        out.prop_bool(properties.keep_awake, false);
        out.prop_bool(properties.start_after_scroll, false);
        out.prop_number(properties.visible_fraction, 0.0);
    }

    let has = |field: u32| node.fields & field != 0;

    if has(PULSE) && node.pulse_ms > 0.0 {
        crate::tween::wire_tween_pulse(id, node.pulse_ms, node.pulse_delay_ms);
    } else {
        crate::tween::forget_pulse(id);
    }

    for (property, value) in native_props(node) {
        out.put16(property);
        put_native_value(out, value);
    }

    if node.kind == INSERT_SLIDER {
        put_slider(out, id, node);
    } else if has(COLOR) {
        put_long(out, properties.color, node.color);
    }

    if has(TINT) {
        put_long(out, properties.tint, node.color);
    }

    if has(BACKGROUND) && node.kind != INSERT_SLIDER {
        put_long(out, properties.background, node.background);
    }

    if has(RADIUS) {
        out.prop_number(properties.radius, node.radius);
    }

    if has(PADDING) {
        out.prop_quad(properties.padding, node.padding);
    }

    if has(MARGIN) {
        out.prop_quad(properties.margin, node.margin);
    }

    if has(FONT_SIZE) {
        out.prop_number(properties.font_size, node.font_size);
    }

    if has(WIDTH) {
        out.prop_number(properties.width, node.width);
    }

    if has(HEIGHT) {
        out.prop_number(properties.height, node.height);
    }

    if has(BOLD) {
        out.prop_int(
            properties.font_weight,
            if node.font_weight > 0.0 {
                node.font_weight as i32
            } else {
                600
            },
        );
    }

    if has(JUSTIFY) {
        out.prop_string(properties.justify, node.justify.value().as_bytes());
    }

    if has(FILL) {
        out.prop_string(properties.width, b"fill");
    }

    if has(FILL_HEIGHT) {
        out.prop_string(properties.height, b"fill");
    }

    if has(MUTED) {
        out.prop_bool(properties.muted, true);
    }

    if has(COVER) {
        out.prop_string(properties.scale, b"fill");
    }

    if has(ANIMATED) {
        out.prop_bool(properties.animated, true);
    }

    if has(ABSOLUTE) {
        out.prop_bool(properties.absolute, true);
    }

    if has(FIXED) {
        out.prop_number(properties.shrink, 0.0);
    }

    if has(ROW) {
        out.prop_string(properties.direction, b"row");

        if !has(ALIGN) {
            out.prop_string(properties.align, Align::Center.value().as_bytes());
        }
    }

    if has(ALIGN) {
        out.prop_string(properties.align, node.align.value().as_bytes());
    }

    let label = text_of(&node.label);

    if !label.is_empty() {
        out.prop_string(properties.accessibility_label, label);
    }

    if !tap.is_empty() {
        out.prop_string(properties.accessibility_id, tap);

        if node.kind == INSERT_VIEW && !text.is_empty() {
            if label.is_empty() {
                out.prop_string(properties.accessibility_label, text);
            }

            out.prop_string(properties.role, b"button");
        }

        let events: &[&[u8]] = if node.kind == INSERT_SLIDER {
            &[b"change"]
        } else if node.kind == INSERT_INPUT {
            &INPUT_EVENTS
        } else if holds_long_action(tap) {
            &[b"press", b"longPress"]
        } else {
            &[b"press"]
        };

        out.put16(properties.on);
        out.put_tag(Tag::Array);
        out.put32(events.len() as u32);

        for event in events {
            out.put_tag(Tag::String);
            out.put_string(event);
        }
    }
}

pub(crate) fn input_placeholder_properties() -> Option<(u16, u16)> {
    Some((
        properties::property_named("placeholder")?,
        properties::property_named("placeholderColor")?,
    ))
}

pub(super) fn input_property_count(node: &AstralInsertNode) -> u16 {
    if node.kind != INSERT_INPUT {
        return 0;
    }

    let placeholder =
        !text_of(&node.placeholder).is_empty() && input_placeholder_properties().is_some();

    1 + 2 * u16::from(placeholder)
}

pub(super) fn put_input(out: &mut Out, node: &AstralInsertNode, value: &[u8]) {
    out.prop_string(properties::current().value, value);
    let placeholder = text_of(&node.placeholder);

    if placeholder.is_empty() {
        return;
    }

    if let Some((text, color)) = input_placeholder_properties() {
        out.prop_string(text, placeholder);
        put_long(out, color, INPUT_PLACEHOLDER_COLOR);
    }
}

pub(crate) fn holds_long_action(tap: &[u8]) -> bool {
    tap.iter()
        .position(|byte| *byte == b'|')
        .is_some_and(|at| tap.get(at + 1).is_some_and(|next| *next != b':'))
}

pub(crate) fn encodable(value: &serde_json::Value, depth: u32) -> bool {
    match value {
        serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => true,
        serde_json::Value::Array(items) => {
            depth < MAX_NATIVE_DEPTH && items.iter().all(|item| encodable(item, depth + 1))
        }
        serde_json::Value::Object(fields) => {
            depth < MAX_NATIVE_DEPTH && fields.values().all(|item| encodable(item, depth + 1))
        }
        serde_json::Value::Null => false,
    }
}

/// Whether a name can be one of Phoenix's own view types.
pub fn is_native_kind(kind: &str) -> bool {
    (1..32).contains(&kind.len())
        && kind.starts_with(|first: char| first.is_ascii_alphabetic())
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || byte == b'_')
}

pub(crate) fn property_key(name: &str) -> Option<u16> {
    crate::properties::property_named(name)
}

pub(super) fn native_props(node: &AstralInsertNode) -> Vec<(u16, &serde_json::Value)> {
    let Some(props) = node
        .native_props
        .as_ref()
        .filter(|_| node.kind == INSERT_NATIVE)
    else {
        return Vec::new();
    };

    let properties = properties::current();
    let reserved = [properties.accessibility_id, properties.on];
    let styled = |property: u16| styled_property(node, property);

    props
        .fields
        .iter()
        .filter_map(|(name, value)| Some((property_key(name)?, value)))
        .filter(|(property, _)| !reserved.contains(property) && !styled(*property))
        .collect()
}

pub(super) fn styled_property(node: &AstralInsertNode, property: u16) -> bool {
    let properties = properties::current();
    let has = |field: u32| node.fields & field != 0;

    (has(COLOR) && property == properties.color)
        || (has(TINT) && property == properties.tint)
        || (has(BACKGROUND) && property == properties.background)
        || (has(RADIUS) && property == properties.radius)
        || (has(PADDING) && property == properties.padding)
        || (has(MARGIN) && property == properties.margin)
        || (has(WIDTH | FILL) && property == properties.width)
        || (has(HEIGHT | FILL_HEIGHT) && property == properties.height)
        || (has(FONT_SIZE) && property == properties.font_size)
}

pub(crate) fn put_native_value(out: &mut Out, value: &serde_json::Value) {
    match value {
        serde_json::Value::Bool(flag) => out.put_tag(Tag::flag(*flag)),
        serde_json::Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(integer), _) if i32::try_from(integer).is_ok() => {
                out.put_tag(Tag::Int);
                out.put32(integer as i32 as u32);
            }
            (Some(integer), _) => {
                out.put_tag(Tag::Long);
                out.put(&integer.to_le_bytes());
            }
            (None, Some(float)) => {
                out.put_tag(Tag::Double);
                out.put(&float.to_le_bytes());
            }
            (None, None) => {
                out.put_tag(Tag::Int);
                out.put32(0);
            }
        },
        serde_json::Value::String(text) => {
            out.put_tag(Tag::String);
            out.put_string(text.as_bytes());
        }
        serde_json::Value::Array(items) => {
            out.put_tag(Tag::Array);
            out.put32(items.len() as u32);

            for item in items {
                put_native_value(out, item);
            }
        }
        serde_json::Value::Object(fields) => {
            out.put_tag(Tag::Object);
            out.put32(fields.len() as u32);

            for (key, item) in fields {
                out.put_string(key.as_bytes());
                put_native_value(out, item);
            }
        }
        serde_json::Value::Null => out.put_tag(Tag::Null),
    }
}

pub(super) static SLIDER_STEPS: std::sync::Mutex<BTreeMap<i32, i32>> =
    std::sync::Mutex::new(BTreeMap::new());

pub(super) const MAX_TRACKED_SLIDERS: usize = 256;

pub(super) fn slider_steps_of(node: &AstralInsertNode) -> i32 {
    if node.steps > 0 {
        node.steps
    } else {
        DEFAULT_SLIDER_STEPS
    }
}

pub(super) fn put_slider(out: &mut Out, id: i32, node: &AstralInsertNode) {
    let properties = properties::current();
    let steps = slider_steps_of(node);
    let position = (node.value.clamp(0.0, 1.0) * f64::from(steps)).round() as i32;
    out.prop_int(properties.value, position);
    out.prop_int(properties.steps, steps);

    if node.fields & COLOR != 0 {
        put_long(out, properties.min_track_tint, node.color);
    }

    if node.fields & BACKGROUND != 0 {
        put_long(out, properties.max_track_tint, node.background);
    }

    let mut tracked = SLIDER_STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if tracked.len() >= MAX_TRACKED_SLIDERS && !tracked.contains_key(&id) {
        tracked.pop_first();
    }

    tracked.insert(id, steps);
}

pub fn slider_fraction(node: i32, position: f64) -> Option<f64> {
    let steps = *SLIDER_STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&node)?;

    position
        .is_finite()
        .then(|| (position / f64::from(steps)).clamp(0.0, 1.0))
}

pub(super) fn put_children(out: &mut Out, parent: i32, children: &[i32]) {
    out.put_children(parent, children);
}

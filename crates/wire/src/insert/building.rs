use super::{
    AstralInsertNode, AstralPatchTarget, CString, FOLLOWED, INSERT_CAPACITY, INSERT_FOLLOW_SURFACE,
    INSERT_FOLLOW_SURFACE_RADIUS, INSERT_FOLLOW_TEXT, INSERT_MOTION, INSERT_PLAYER, INSERTER,
    InsertMotion, InsertPrefixes, LEADING_OFFSET, NodeInserter, Out, Surface, Target, c_char,
    c_int, current_channel, discord_surface, followed, insert_capacity, message_of_identifier,
    properties, put_children, put_node, put_target_children, remove_inserted, target_text_color,
    text_of, wire_allocate_node, wire_mark_refresh_busy, wire_message_author, wire_row_message,
};

const ENTER_FADE_MS: f64 = 180.0;

pub(super) fn build_nodes(
    out: &mut Out,
    target: &mut Target,
    nodes: &[AstralInsertNode],
) -> Vec<(i32, InsertMotion)> {
    let ids: Vec<i32> = nodes.iter().map(|_| wire_allocate_node()).collect();
    let mut motions = Vec::new();

    for (id, node) in ids.iter().zip(nodes) {
        put_node(out, *id, node);
        crate::provenance::claim_made(*id, node.owner, "astral.ui.insert");

        if node.fields & INSERT_MOTION != 0 {
            motions.push((*id, node.motion));
        }

        if node.kind == INSERT_PLAYER {
            target.players.push(*id);
        }
    }

    let top: Vec<i32> = nodes
        .iter()
        .zip(&ids)
        .enumerate()
        .filter(|(index, (node, _))| !(node.parent >= 0 && (node.parent as usize) < *index))
        .map(|(_, (_, id))| *id)
        .collect();

    for parent in 0..nodes.len() {
        let children: Vec<i32> = ((parent + 1)..nodes.len())
            .filter(|index| nodes[*index].parent == parent as c_int)
            .map(|index| ids[index])
            .collect();

        if !children.is_empty() {
            put_children(out, ids[parent], &children);
        }
    }

    target.top_level = top.len();
    target.inserted = top;

    for id in ids {
        if !target.inserted.contains(&id) && target.inserted.len() < INSERT_CAPACITY {
            target.inserted.push(id);
        }
    }

    motions
}

pub(super) fn enter_with_springs(out: &mut Out, host: i32, entering: &[i32]) {
    let names = (
        properties::property_named("fade"),
        properties::property_named("fadeMs"),
        properties::property_named("animateLayout"),
    );

    let (Some(fade), Some(fade_ms), Some(animate_layout)) = names else {
        return;
    };

    if crate::motion::enabled(crate::motion::Motion::Layout) {
        out.update(host, 1);
        out.prop_bool(animate_layout, true);
    }

    if !crate::motion::enabled(crate::motion::Motion::Fade) {
        return;
    }

    for node in entering {
        out.update(*node, 2);
        out.prop_bool(fade, true);
        out.prop_number(fade_ms, ENTER_FADE_MS);
    }
}

pub(super) struct Fnv(u64);

impl Fnv {
    pub(super) fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    pub(super) fn text(&mut self, field: &[c_char]) {
        let text = text_of(field);
        self.bytes(&text.len().to_le_bytes());
        self.bytes(text);
    }

    pub(super) fn numbers(&mut self, values: &[f64]) {
        for value in values {
            self.bytes(&value.to_bits().to_le_bytes());
        }
    }

    pub(super) fn node(&mut self, node: &AstralInsertNode) {
        self.bytes(&node.owner.to_le_bytes());
        self.bytes(&node.kind.to_le_bytes());
        self.bytes(&node.parent.to_le_bytes());
        self.bytes(&node.fields.to_le_bytes());

        for field in [
            &node.text[..],
            &node.uri,
            &node.tap,
            &node.native_kind,
            &node.label,
            &node.placeholder,
        ] {
            self.text(field);
        }

        if let Some(props) = &node.native_props {
            self.bytes(props.text.as_bytes());
        }

        self.bytes(&node.color.to_le_bytes());
        self.bytes(&node.background.to_le_bytes());
        self.numbers(&[
            node.radius,
            node.font_size,
            node.font_weight,
            node.width,
            node.height,
            node.pulse_ms,
            node.pulse_delay_ms,
            node.motion.opacity,
            node.motion.x,
            node.motion.y,
            node.motion.scale,
            node.motion.duration_ms,
            node.motion.delay_ms,
            node.value,
        ]);
        self.bytes(&[u8::from(node.motion.spring), u8::from(node.motion.looping)]);

        for inset in node.padding.iter().chain(&node.margin) {
            self.bytes(&inset.to_bits().to_le_bytes());
        }

        self.bytes(&[node.justify as u8, node.align as u8]);
        self.bytes(&node.steps.to_le_bytes());
    }
}

pub(super) fn built_signature(nodes: &[AstralInsertNode], at_start: c_int) -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);

    for node in nodes {
        hash.node(node);
    }

    hash.bytes(&at_start.to_le_bytes());

    hash.0
}

/// What the addons that reach an element by one name and way put into it, or nothing when astral
/// is busy.
fn nodes_by_way(
    inserter: NodeInserter,
    prefixes: &InsertPrefixes,
    id: i32,
    target: &Target,
    way: (&[u8], &[u8]),
) -> Option<(Vec<AstralInsertNode>, c_int)> {
    let none = || Some((Vec::new(), 0));

    let (Ok(identifier), Ok(kind), Ok(parent), Ok(label)) = (
        CString::new(way.0),
        CString::new(way.1),
        CString::new(target.parent.clone()),
        CString::new(target.label.clone()),
    ) else {
        return none();
    };

    let mut message = message_of_identifier(way.0);

    if message == 0 && way.0 == b"message-row" {
        message = wire_row_message(id);
    }

    let context = AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: kind.as_ptr(),
        key: prefixes.length_in(way.0),
        message_id: message,
        author_id: if message != 0 {
            wire_message_author(message)
        } else {
            target.user
        },
        channel_id: current_channel(),
        parent: if target.parent.is_empty() {
            core::ptr::null()
        } else {
            parent.as_ptr()
        },
        node: id,
        checked: target.checked.map_or(-1, c_int::from),
        label: if target.label.is_empty() {
            core::ptr::null()
        } else {
            label.as_ptr()
        },
    };

    let capacity = insert_capacity(way.0);
    let mut nodes = vec![AstralInsertNode::empty(); capacity];
    let mut at_start = 0;
    let count = unsafe { inserter(&context, nodes.as_mut_ptr(), capacity, &mut at_start) };

    if count < 0 {
        return None;
    }

    nodes.truncate(count as usize);

    Some((nodes, at_start))
}

/// Moves nodes behind others, keeping each one under its own parent.
fn add_moved(
    into: &mut Vec<AstralInsertNode>,
    nodes: &[AstralInsertNode],
    is_moved: impl Fn(usize) -> bool,
) {
    let mut places = vec![-1; nodes.len()];

    for (index, node) in nodes.iter().enumerate() {
        if !is_moved(index) {
            continue;
        }

        places[index] = into.len() as c_int;
        let mut moved = node.clone();

        if node.parent >= 0 {
            moved.parent = places.get(node.parent as usize).copied().unwrap_or(-1);
        }

        into.push(moved);
    }
}

/// Puts together what was built by each way, those before Discord's own children first.
fn joined(ways: Vec<(Vec<AstralInsertNode>, c_int)>) -> (Vec<AstralInsertNode>, c_int) {
    let mut drawing: Vec<_> = ways
        .into_iter()
        .filter(|(nodes, _)| !nodes.is_empty())
        .collect();

    if drawing.len() < 2 {
        return drawing.pop().unwrap_or_default();
    }

    let mut first = Vec::new();
    let mut last = Vec::new();

    for (nodes, at_start) in &drawing {
        let leading = match *at_start {
            1 => usize::MAX,
            other => usize::try_from(other.saturating_sub(LEADING_OFFSET)).unwrap_or(0),
        };

        let mut roots = 0;
        let mut leads = Vec::with_capacity(nodes.len());

        for (index, node) in nodes.iter().enumerate() {
            let parent = usize::try_from(node.parent)
                .ok()
                .filter(|parent| *parent < index);

            leads.push(match parent {
                Some(parent) => leads[parent],
                None => {
                    roots += 1;
                    roots <= leading
                }
            });
        }

        add_moved(&mut first, nodes, |index| leads[index]);
        add_moved(&mut last, nodes, |index| !leads[index]);
    }

    let leading = first.iter().filter(|node| node.parent < 0).count();
    let all = first.len();
    add_moved(&mut first, &last, |_| true);
    debug_assert_eq!(first.len(), all + last.len());

    (first, LEADING_OFFSET + leading as c_int)
}

pub(super) fn evaluate(
    out: &mut Out,
    prefixes: &InsertPrefixes,
    id: i32,
    target: &mut Target,
    keep_unchanged: bool,
) -> bool {
    let Some(inserter) = INSERTER.get::<NodeInserter>() else {
        return false;
    };

    let ways = core::iter::once((target.identifier.as_slice(), target.kind.as_slice())).chain(
        target
            .other_ways
            .iter()
            .map(|(identifier, kind)| (identifier.as_slice(), kind.as_slice())),
    );

    let built: Option<Vec<_>> = ways
        .map(|way| nodes_by_way(inserter, prefixes, id, target, way))
        .collect();

    let Some(built) = built else {
        wire_mark_refresh_busy();
        return false;
    };

    let (nodes, at_start) = joined(built);
    let count = nodes.len();

    if count == 0 && target.inserted.is_empty() {
        return false;
    }

    let built = &nodes[..];
    let signature = built_signature(built, at_start);

    if keep_unchanged && count > 0 && !target.inserted.is_empty() && signature == target.built {
        return false;
    }

    let appearing = target.built != 0 && target.inserted.is_empty();
    target.built = signature;
    remove_inserted(out, target);
    target.at_start = at_start == 1;
    target.leading = usize::try_from(at_start.saturating_sub(LEADING_OFFSET)).unwrap_or(0);
    let mut motions = Vec::new();

    if count > 0 {
        let followed_nodes;

        let built = if built.iter().any(|node| node.fields & FOLLOWED != 0) {
            let wants = |flag: u32| built.iter().any(|node| node.fields & flag != 0);

            let text = if wants(INSERT_FOLLOW_TEXT) {
                target_text_color(id, target)
            } else {
                None
            };

            let surface = if wants(INSERT_FOLLOW_SURFACE | INSERT_FOLLOW_SURFACE_RADIUS) {
                discord_surface(id)
            } else {
                Surface::default()
            };

            followed_nodes = followed(built, text, surface);
            &followed_nodes[..]
        } else {
            built
        };

        motions = build_nodes(out, target, built);

        if appearing {
            enter_with_springs(out, id, &target.inserted[..target.top_level]);
        }
    }

    put_target_children(out, id, target);

    for (node, motion) in motions {
        crate::tween::wire_tween_motion(out, node, motion);
    }

    true
}

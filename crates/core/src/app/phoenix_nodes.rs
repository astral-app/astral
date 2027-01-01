use std::collections::HashMap;

use crate::wire::cursor::Cursor;
use crate::wire::out::{Out, PropertyOut};
use crate::wire::tag::{Op, Tag};

pub enum Prop {
    Text(Vec<u8>),
    Number(f64),
    Int(i32),
    Long(u32),
    Flag(bool),
    Quad([f32; 4]),
    Events(&'static [&'static str]),
    Spans(Vec<SpanRun>),
    Gradient(f64, Vec<u32>),
}

#[derive(Default)]
pub struct SpanRun {
    pub text: String,
    pub color: Option<u32>,
    pub bold: bool,
    pub monospace: bool,
    pub background: Option<u32>,
    pub image: Option<String>,
}

const SPAN_BACKGROUND_RADIUS: i32 = 4;
const SPAN_IMAGE_SIZE: f64 = 20.0;

fn put_span(out: &mut Out, run: &SpanRun) {
    let properties = crate::wire::properties::current();
    let fields = 1
        + u32::from(run.color.is_some())
        + u32::from(run.bold)
        + u32::from(run.monospace)
        + 2 * u32::from(run.background.is_some());
    out.put_tag(Tag::Map);
    out.put32(fields);
    out.prop_string(properties.text, run.text.as_bytes());

    if let Some(color) = run.color {
        out.prop_long(properties.color, i64::from(color));
    }

    if run.bold {
        out.prop_bool(properties.bold, true);
    }

    if run.monospace {
        out.prop_string(properties.font_family, b"monospace");
    }

    if let Some(background) = run.background {
        out.prop_long(properties.bg, i64::from(background));
        out.prop_int(properties.bg_radius, SPAN_BACKGROUND_RADIUS);
    }

    if let Some(image) = &run.image {
        out.put16(properties.image);
        out.put_tag(Tag::Map);
        out.put32(2);
        out.prop_string(properties.uri, image.as_bytes());
        out.prop_number(properties.size, SPAN_IMAGE_SIZE);
    }
}

pub struct Node {
    kind: &'static [u8],
    props: Vec<(u16, Prop)>,
    children: Vec<Node>,
}

impl Node {
    pub fn new(kind: &'static [u8]) -> Node {
        Node {
            kind,
            props: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn with(mut self, property: u16, value: Prop) -> Node {
        self.props.push((property, value));

        self
    }

    pub fn with_named(self, property: &str, value: Prop) -> Node {
        match crate::wire::properties::property_named(property) {
            Some(id) => self.with(id, value),
            None => self,
        }
    }

    pub fn child(mut self, node: Node) -> Node {
        self.children.push(node);

        self
    }

    pub fn kind(&self) -> &'static [u8] {
        self.kind
    }

    pub fn props(&self) -> &[(u16, Prop)] {
        &self.props
    }

    pub fn children(&self) -> &[Node] {
        &self.children
    }
}

fn put_prop(out: &mut Out, property: u16, value: &Prop) {
    match value {
        Prop::Text(text) => out.prop_string(property, text),
        Prop::Number(number) => out.prop_number(property, *number),
        Prop::Int(number) => out.prop_int(property, *number),
        Prop::Long(color) => out.prop_long(property, i64::from(*color)),
        Prop::Flag(flag) => out.prop_bool(property, *flag),
        Prop::Quad(quad) => out.prop_quad(property, *quad),
        Prop::Gradient(angle, colors) => out.prop_gradient(property, *angle, colors),
        Prop::Spans(runs) => {
            out.put16(property);
            out.put_tag(Tag::Array);
            out.put32(runs.len() as u32);

            for run in runs {
                put_span(out, run);
            }
        }
        Prop::Events(events) => {
            out.put16(property);
            out.put_tag(Tag::Array);
            out.put32(events.len() as u32);

            for event in *events {
                out.put_tag(Tag::String);
                out.put_string(event.as_bytes());
            }
        }
    }
}

pub fn emit(out: &mut Out, node: &Node, created: &mut Vec<i32>) -> i32 {
    let id = crate::wire::decorate::wire_allocate_node();
    created.push(id);
    out.create(id, node.kind, node.props.len() as u16);

    for (property, value) in &node.props {
        put_prop(out, *property, value);
    }

    let children: Vec<i32> = node
        .children
        .iter()
        .map(|child| emit(out, child, created))
        .collect();

    if !children.is_empty() {
        out.put_children(id, &children);
    }

    id
}

pub fn edit_children(out: &mut Out, parent: i32, keep: usize, drop: u32, added: &[i32]) {
    out.put_op(Op::EditChildren);
    out.put(&parent.to_le_bytes());
    out.put32(1);
    out.put32(keep as u32);
    out.put32(drop);
    out.put32(added.len() as u32);

    for id in added {
        out.put(&id.to_le_bytes());
    }
}

pub fn deliver(out: Out) {
    let mut buffer = crate::app::ffi::WireBuffer::new();

    if !out.finish(unsafe { &mut *buffer.pointer() }) {
        return;
    }

    if crate::wire::rewrite::astral_wire_unsupported_version() == 0 {
        unsafe { crate::wire::rewrite::astral_wire_theme_page(buffer.pointer()) };
    }

    super::host::deliver(buffer.bytes());
}

pub const DECODED_KINDS: [&[u8]; 9] = [
    b"view", b"text", b"image", b"player", b"lottie", b"hscroll", b"slider", b"ring", b"scroll",
];

const PRESS_EVENTS: &[&str] = &["press"];

fn decoded_kind(kind: &[u8]) -> &'static [u8] {
    DECODED_KINDS
        .iter()
        .copied()
        .find(|known| *known == kind)
        .unwrap_or(b"view")
}

fn read_f64(cursor: &mut Cursor) -> f64 {
    cursor.take(8).map_or(0.0, |bytes| {
        f64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]))
    })
}

fn read_i64(cursor: &mut Cursor) -> i64 {
    cursor.take(8).map_or(0, |bytes| {
        i64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]))
    })
}

fn read_text(cursor: &mut Cursor) -> Vec<u8> {
    let length = cursor.read32() as usize;

    cursor.take(length).map(<[u8]>::to_vec).unwrap_or_default()
}

fn read_map(cursor: &mut Cursor) -> Vec<(u16, u8, usize)> {
    let count = cursor.read32();
    let mut entries = Vec::new();

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();
        entries.push((property, tag, cursor.offset()));
        cursor.skip_value(tag, 1);
    }

    entries
}

fn read_gradient(cursor: &mut Cursor) -> Option<Prop> {
    let properties = crate::wire::properties::current();
    let bytes = cursor.bytes();
    let mut angle = 0.0;
    let mut colors = Vec::new();

    for (property, tag, offset) in read_map(cursor) {
        let mut value = Cursor::new(bytes, offset);

        if property == properties.angle && tag == Tag::Double {
            angle = read_f64(&mut value);
        } else if property == properties.colors && tag == Tag::Array {
            for _ in 0..value.read32() {
                if value.read8() != Tag::Long {
                    return None;
                }

                colors.push(read_i64(&mut value) as u32);
            }
        }
    }

    Some(Prop::Gradient(angle, colors))
}

fn read_span(cursor: &mut Cursor) -> SpanRun {
    let properties = crate::wire::properties::current();
    let bytes = cursor.bytes();
    let mut run = SpanRun::default();

    for (property, tag, offset) in read_map(cursor) {
        let mut value = Cursor::new(bytes, offset);

        if property == properties.text && tag == Tag::String {
            run.text = String::from_utf8_lossy(&read_text(&mut value)).into_owned();
        } else if property == properties.color && tag == Tag::Long {
            run.color = Some(read_i64(&mut value) as u32);
        } else if property == properties.bold {
            run.bold = tag == Tag::True;
        } else if property == properties.font_family && tag == Tag::String {
            run.monospace = read_text(&mut value) == b"monospace";
        } else if property == properties.bg && tag == Tag::Long {
            run.background = Some(read_i64(&mut value) as u32);
        } else if property == properties.image && tag == Tag::Map {
            run.image = read_map(&mut value)
                .into_iter()
                .find(|(inner, inner_tag, _)| *inner == properties.uri && *inner_tag == Tag::String)
                .map(|(_, _, at)| {
                    String::from_utf8_lossy(&read_text(&mut Cursor::new(bytes, at))).into_owned()
                });
        }
    }

    run
}

fn read_spans(cursor: &mut Cursor) -> Prop {
    let count = cursor.read32();
    let mut runs = Vec::new();

    for _ in 0..count {
        if cursor.failed() || cursor.read8() != Tag::Map {
            break;
        }

        runs.push(read_span(cursor));
    }

    Prop::Spans(runs)
}

fn read_prop(cursor: &mut Cursor, property: u16) -> Option<Prop> {
    let properties = crate::wire::properties::current();
    let tag = cursor.read8();
    let start = cursor.offset();

    let prop = match Tag::parse(tag)? {
        Tag::Double => Some(Prop::Number(read_f64(cursor))),
        Tag::Int => Some(Prop::Int(cursor.take(4).map_or(0, |bytes| {
            i32::from_le_bytes(bytes.try_into().unwrap_or([0; 4]))
        }))),
        Tag::Long => Some(Prop::Long(read_i64(cursor) as u32)),
        Tag::String => Some(Prop::Text(read_text(cursor))),
        Tag::True | Tag::False => Some(Prop::Flag(tag == Tag::True)),
        Tag::Quad => {
            let mut quad = [0f32; 4];

            for slot in &mut quad {
                *slot = cursor.take(4).map_or(0.0, |bytes| {
                    f32::from_le_bytes(bytes.try_into().unwrap_or([0; 4]))
                });
            }

            Some(Prop::Quad(quad))
        }
        Tag::Map if property == properties.background_gradient => read_gradient(cursor),
        Tag::Array if property == properties.spans => Some(read_spans(cursor)),
        Tag::Array if property == properties.on => Some(Prop::Events(PRESS_EVENTS)),
        _ => None,
    };

    let mut skipped = Cursor::new(cursor.bytes(), start);
    skipped.skip_value(tag, 0);
    *cursor = Cursor::new(cursor.bytes(), skipped.offset());

    prop
}

fn assemble(
    id: i32,
    created: &mut HashMap<i32, Node>,
    children: &HashMap<i32, Vec<i32>>,
    depth: u32,
) -> Option<Node> {
    let mut node = created.remove(&id)?;

    if depth < MAX_DECODE_DEPTH {
        for child in children.get(&id).into_iter().flatten() {
            if let Some(built) = assemble(*child, created, children, depth + 1) {
                node.children.push(built);
            }
        }
    }

    Some(node)
}

const MAX_DECODE_DEPTH: u32 = 64;

pub fn decode(bytes: &[u8]) -> Option<Node> {
    let mut cursor = Cursor::new(bytes, 0);
    let mut created = HashMap::new();
    let mut order = Vec::new();
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();

    while !cursor.at_end() && !cursor.failed() {
        match Op::parse(cursor.read8()) {
            Some(Op::Create) => {
                let id = cursor.read32() as i32;
                let length = usize::from(cursor.read16());
                let kind = decoded_kind(cursor.take(length)?);
                let mut node = Node::new(kind);

                for _ in 0..cursor.read16() {
                    let property = cursor.read16();

                    if let Some(prop) = read_prop(&mut cursor, property) {
                        node.props.push((property, prop));
                    }
                }

                order.push(id);
                created.insert(id, node);
            }
            Some(Op::SetChildren) => {
                let parent = cursor.read32() as i32;
                let count = cursor.read32();
                let list = (0..count).map(|_| cursor.read32() as i32).collect();
                children.insert(parent, list);
            }
            _ => break,
        }
    }

    let nested: std::collections::HashSet<i32> = children.values().flatten().copied().collect();
    let root = order.into_iter().find(|id| !nested.contains(id))?;

    assemble(root, &mut created, &children, 0)
}

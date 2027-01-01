use astral_base::out::Out;
use astral_base::tag::{Op, Tag};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Unset,
    Text(String),
    Number(f64),
    Int(i32),
    Color(u32),
    Flag(bool),
    Quad([f32; 4]),
    List(Vec<Prop>),
    Map(Vec<(&'static str, Prop)>),
}

impl From<&str> for Prop {
    fn from(value: &str) -> Self {
        Prop::Text(value.to_owned())
    }
}

impl From<String> for Prop {
    fn from(value: String) -> Self {
        Prop::Text(value)
    }
}

impl From<f64> for Prop {
    fn from(value: f64) -> Self {
        Prop::Number(value)
    }
}

impl From<i32> for Prop {
    fn from(value: i32) -> Self {
        Prop::Int(value)
    }
}

impl From<u32> for Prop {
    fn from(value: u32) -> Self {
        Prop::Color(value)
    }
}

impl From<bool> for Prop {
    fn from(value: bool) -> Self {
        Prop::Flag(value)
    }
}

impl From<[f32; 4]> for Prop {
    fn from(value: [f32; 4]) -> Self {
        Prop::Quad(value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: &'static str,
    pub props: Vec<(&'static str, Prop)>,
    pub children: Vec<Node>,
}

pub fn node(kind: &'static str) -> Node {
    Node {
        kind,
        props: Vec::new(),
        children: Vec::new(),
    }
}

impl Node {
    pub fn set(mut self, name: &'static str, value: impl Into<Prop>) -> Self {
        self.props.retain(|(known, _)| *known != name);
        self.props.push((name, value.into()));
        self
    }

    pub fn with(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    pub fn maybe(mut self, child: Option<Node>) -> Self {
        self.children.extend(child);
        self
    }

    pub fn all(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn on(self, events: &[&str]) -> Self {
        self.set(
            "on",
            Prop::List(events.iter().map(|event| (*event).into()).collect()),
        )
    }
}

pub struct Writer<'a> {
    out: Out,
    ids: HashMap<&'a str, u16>,
    next: i32,
}

impl<'a> Writer<'a> {
    pub fn new(names: &'a [Option<String>], first_node: i32) -> Self {
        let ids = names
            .iter()
            .enumerate()
            .filter_map(|(id, name)| Some((name.as_deref()?, u16::try_from(id).ok()?)))
            .collect();

        Self {
            out: Out::batch(),
            ids,
            next: first_node,
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.put_op(Op::Commit);
        let bytes = if self.out.failed == 0 {
            self.out.written().to_vec()
        } else {
            Vec::new()
        };
        self.out.discard();
        bytes
    }

    fn known<'b>(&self, props: &'b [(&str, Prop)]) -> Vec<(u16, &'b Prop)> {
        props
            .iter()
            .filter_map(|(name, value)| Some((*self.ids.get(name)?, value)))
            .collect()
    }

    fn value(&mut self, value: &Prop) {
        match value {
            Prop::Unset => self.out.put_tag(Tag::Null),
            Prop::Text(text) => {
                self.out.put_tag(Tag::String);
                self.out.put_string(text.as_bytes());
            }
            Prop::Number(number) => {
                self.out.put_tag(Tag::Double);
                self.out.put(&number.to_le_bytes());
            }
            Prop::Int(number) => {
                self.out.put_tag(Tag::Int);
                self.out.put(&number.to_le_bytes());
            }
            Prop::Color(argb) => {
                self.out.put_tag(Tag::Long);
                self.out.put(&i64::from(*argb).to_le_bytes());
            }
            Prop::Flag(flag) => self.out.put_tag(Tag::flag(*flag)),
            Prop::Quad(quad) => {
                self.out.put_tag(Tag::Quad);

                for edge in quad {
                    self.out.put(&edge.to_le_bytes());
                }
            }
            Prop::List(items) => {
                self.out.put_tag(Tag::Array);
                self.out
                    .put32(u32::try_from(items.len()).unwrap_or_default());

                for item in items {
                    self.value(item);
                }
            }
            Prop::Map(entries) => {
                let known = self.known(entries);
                self.out.put_tag(Tag::Map);
                self.out
                    .put32(u32::try_from(known.len()).unwrap_or_default());

                for (id, entry) in known {
                    self.out.put16(id);
                    self.value(entry);
                }
            }
        }
    }

    fn props(&mut self, props: &[(u16, &Prop)]) {
        for (id, value) in props {
            self.out.put16(*id);
            self.value(value);
        }
    }

    pub fn create(&mut self, node: &Node) -> i32 {
        let id = self.next;
        self.next += 1;
        let props = self.known(&node.props);
        self.out.create(
            id,
            node.kind.as_bytes(),
            u16::try_from(props.len()).unwrap_or_default(),
        );
        self.props(&props);

        let children: Vec<i32> = node
            .children
            .iter()
            .map(|child| self.create(child))
            .collect();

        if !children.is_empty() {
            self.out.put_children(id, &children);
        }

        id
    }

    pub fn update(&mut self, id: i32, props: &[(&str, Prop)]) {
        let known = self.known(props);
        self.out
            .update(id, u16::try_from(known.len()).unwrap_or_default());
        self.props(&known);
    }

    pub fn children(&mut self, parent: i32, children: &[i32]) {
        self.out.put_children(parent, children);
    }
}

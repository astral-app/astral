use std::collections::{BTreeMap, HashMap};

use astral_wire::cursor::Cursor;
use astral_wire::out::WIRE_VERSION;
use astral_wire::tag::{Op, Tag};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub kind: Vec<u8>,
    pub props: BTreeMap<u16, Vec<u8>>,
    pub children: Vec<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    views: HashMap<i32, View>,
    root: Option<i32>,
}

fn signed(cursor: &mut Cursor) -> i32 {
    cursor.read32() as i32
}

fn ids(cursor: &mut Cursor) -> Vec<i32> {
    let count = cursor.read32();
    let mut ids = Vec::new();

    for _ in 0..count {
        let id = signed(cursor);

        if cursor.failed() {
            break;
        }

        ids.push(id);
    }

    ids
}

fn read_props(cursor: &mut Cursor, props: &mut BTreeMap<u16, Vec<u8>>) {
    let count = cursor.read16();

    for _ in 0..count {
        let property = cursor.read16();
        let start = cursor.offset();
        cursor.skip_tagged(0);

        if cursor.failed() {
            return;
        }

        let value = &cursor.bytes()[start..cursor.offset()];

        if value.first() == Some(&(Tag::Null as u8)) {
            props.remove(&property);
        } else {
            props.insert(property, value.to_vec());
        }
    }
}

impl Tree {
    pub fn root(&self) -> Option<i32> {
        self.root
    }

    pub fn view(&self, id: i32) -> Option<&View> {
        self.views.get(&id)
    }

    pub fn len(&self) -> usize {
        self.views.len()
    }

    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    pub fn keep(&mut self, kept: impl Fn(i32) -> bool) {
        self.views.retain(|id, _| kept(*id));

        for view in self.views.values_mut() {
            view.children.retain(|child| kept(*child));
        }
    }

    pub(crate) fn map_props(&self, map: impl Fn(u16, &[u8]) -> (u16, Vec<u8>)) -> Tree {
        Tree {
            views: self
                .views
                .iter()
                .map(|(id, view)| {
                    let props = view
                        .props
                        .iter()
                        .map(|(property, value)| map(*property, value))
                        .collect();

                    (
                        *id,
                        View {
                            props,
                            ..view.clone()
                        },
                    )
                })
                .collect(),
            root: self.root,
        }
    }

    pub(crate) fn set_root(&mut self, root: i32) {
        self.root = Some(root);
    }

    pub(crate) fn insert(&mut self, id: i32, view: View) {
        self.views.insert(id, view);
    }

    pub(crate) fn remove(&mut self, id: i32) -> Option<View> {
        self.views.remove(&id)
    }

    pub(crate) fn view_mut(&mut self, id: i32) -> Option<&mut View> {
        self.views.get_mut(&id)
    }

    fn create(&mut self, cursor: &mut Cursor) {
        let id = signed(cursor);
        let length = usize::from(cursor.read16());
        let mut view = View {
            kind: cursor.take(length).unwrap_or_default().to_vec(),
            ..View::default()
        };
        read_props(cursor, &mut view.props);
        self.views.insert(id, view);
    }

    fn update(&mut self, cursor: &mut Cursor) {
        let id = signed(cursor);
        let mut discarded = BTreeMap::new();
        let props = self
            .views
            .get_mut(&id)
            .map_or(&mut discarded, |view| &mut view.props);
        read_props(cursor, props);
    }

    fn set_children(&mut self, cursor: &mut Cursor) {
        let parent = signed(cursor);
        let children = ids(cursor);

        if let Some(view) = self.views.get_mut(&parent) {
            view.children = children;
        }
    }

    fn edit_children(&mut self, cursor: &mut Cursor) {
        let parent = signed(cursor);
        let count = cursor.read32();
        let before = self
            .views
            .get(&parent)
            .map(|view| view.children.clone())
            .unwrap_or_default();
        let mut children = Vec::with_capacity(before.len());
        let mut position = 0usize;

        for _ in 0..count {
            let keep = cursor.read32() as usize;
            let drop = cursor.read32() as usize;
            let added = ids(cursor);

            if cursor.failed() {
                return;
            }

            let end = position.saturating_add(keep).min(before.len());
            children.extend_from_slice(&before[position..end]);
            position = end.saturating_add(drop).min(before.len());
            children.extend(added);
        }

        children.extend_from_slice(&before[position..]);

        if let Some(view) = self.views.get_mut(&parent) {
            view.children = children;
        }
    }

    fn apply_op(&mut self, op: Op, cursor: &mut Cursor) {
        match op {
            Op::Create => self.create(cursor),
            Op::Update => self.update(cursor),
            Op::SetChildren => self.set_children(cursor),
            Op::EditChildren => self.edit_children(cursor),
            Op::Remove => {
                for id in ids(cursor) {
                    self.views.remove(&id);
                }
            }
            Op::SetRoot => self.root = Some(signed(cursor)),
            Op::SetFocus => {
                if cursor.read8() != 0 {
                    cursor.skip(4);
                }
            }
            Op::Command => {
                cursor.skip(4);
                cursor.skip_tagged(0);
            }
            Op::ChildSubset => {
                cursor.skip(4);
                ids(cursor);
            }
            Op::SharedValues => {
                ids(cursor);
            }
            Op::Commit => {}
            Op::ViewSignal => cursor.skip(4),
            Op::BackPlan => cursor.skip_back_plan(),
        }
    }

    pub fn apply(&mut self, batch: &[u8]) -> bool {
        let mut cursor = Cursor::new(batch, 0);

        if cursor.read8() != WIRE_VERSION {
            return false;
        }

        while !cursor.at_end() {
            let Some(op) = Op::parse(cursor.read8()) else {
                return false;
            };

            self.apply_op(op, &mut cursor);
        }

        !cursor.failed()
    }
}

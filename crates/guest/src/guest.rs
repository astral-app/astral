use std::collections::HashMap;

use astral_wire::out::{Out, PropertyOut};
use astral_wire::tag::{Op, Tag};

use crate::child_change::put_child_change;
use crate::tree::{Tree, View};

const FIRST_VIEW: i32 = 1;
const KEY_DEPTH: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct Guest {
    shown: Tree,
    sources: HashMap<i32, i32>,
    identifier: Option<u16>,
    key: Option<u16>,
    created: i32,
    whole_lists: bool,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    kind: Vec<u8>,
    identifier: Option<Vec<u8>>,
    ordinal: usize,
}

struct Change<'a> {
    wanted: &'a Tree,
    out: Out,
}

fn identifier_in(tree: &Tree, id: i32, property: u16, depth: usize) -> Option<Vec<u8>> {
    let view = tree.view(id)?;

    if let Some(identifier) = view.props.get(&property) {
        return Some(identifier.clone());
    }

    if depth == 0 {
        return None;
    }

    view.children
        .iter()
        .find_map(|child| identifier_in(tree, *child, property, depth - 1))
}

fn changed_props<'a>(before: &'a View, after: &'a View) -> Vec<(u16, Option<&'a [u8]>)> {
    let changed = after
        .props
        .iter()
        .filter(|(property, value)| before.props.get(property) != Some(value))
        .map(|(property, value)| (*property, Some(value.as_slice())));
    let gone = before
        .props
        .keys()
        .filter(|property| !after.props.contains_key(property))
        .map(|property| (*property, None));

    changed.chain(gone).collect()
}

fn count(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

impl Guest {
    pub fn new(identifier: Option<u16>) -> Guest {
        Guest {
            identifier,
            created: FIRST_VIEW,
            ..Guest::default()
        }
    }

    /// Names the property that tells one row of a list from another, such as a message's number.
    pub fn tell_apart_by(&mut self, key: Option<u16>) {
        self.key = key;
    }

    /// Sends every changed list whole, where Discord would send only what changed in it.
    pub fn send_whole_lists(&mut self, whole: bool) {
        self.whole_lists = whole;
    }

    /// Takes the whole screen away and draws it again from nothing.
    pub fn redraw(&mut self) -> [Option<Vec<u8>>; 2] {
        let screen = self.shown.clone();
        let sources = self.sources.clone();
        let cleared = self.clear();
        let drawn = self.show(&screen);

        for source in self.sources.values_mut() {
            if let Some(original) = sources.get(source) {
                *source = *original;
            }
        }

        [cleared, drawn]
    }

    fn clear(&mut self) -> Option<Vec<u8>> {
        let root = self.shown.root()?;
        let wanted = Tree::default();
        let mut change = Change {
            wanted: &wanted,
            out: Out::batch(),
        };
        self.discard(&mut change, root);
        let batch = change.out.to_vec();
        change.out.discard();
        self.shown = Tree::default();

        Some(batch)
    }

    pub fn shown(&self) -> &Tree {
        &self.shown
    }

    pub fn source_of(&self, shown: i32) -> Option<i32> {
        self.sources.get(&shown).copied()
    }

    pub fn show(&mut self, wanted: &Tree) -> Option<Vec<u8>> {
        let root = wanted.root()?;
        let wanted_root = wanted.view(root)?;
        let mut change = Change {
            wanted,
            out: Out::batch(),
        };
        let before = change.out.length;
        let reused = self.shown.root().filter(|shown| {
            self.shown
                .view(*shown)
                .is_some_and(|view| view.kind == wanted_root.kind)
        });

        match reused {
            Some(shown) => self.reconcile(&mut change, shown, root),
            None => {
                if let Some(previous) = self.shown.root() {
                    self.discard(&mut change, previous);
                }

                let created = self.create(&mut change, root);
                change.out.put_op(Op::SetRoot);
                change.out.put(&created.to_le_bytes());
                self.shown.set_root(created);
            }
        }

        self.focus(&mut change);
        self.animate(&mut change);

        if change.out.length == before {
            change.out.discard();
            return None;
        }

        let batch = change.out.to_vec();
        change.out.discard();

        Some(batch)
    }

    fn command(&mut self, change: &mut Change, id: i32, source: i32) {
        let Some(command) = change.wanted.command(source) else {
            return;
        };

        if self.shown.command(id) == Some(command) {
            return;
        }

        change.out.put_op(Op::Command);
        change.out.put(&id.to_le_bytes());
        change.out.put(command);
        self.shown.set_command(id, command.to_vec());
    }

    fn focus(&mut self, change: &mut Change) {
        let wanted = change
            .wanted
            .focus()
            .and_then(|source| self.sources.iter().find(|(_, known)| **known == source))
            .map(|(id, _)| *id);

        if self.shown.focus() == wanted {
            return;
        }

        change.out.put_op(Op::SetFocus);
        change.out.put8(u8::from(wanted.is_some()));

        if let Some(id) = wanted {
            change.out.put(&id.to_le_bytes());
        }

        self.shown.set_focus(wanted);
    }

    fn animate(&mut self, change: &mut Change) {
        let words = self.shown.motion().toward(change.wanted.motion());

        if words.is_empty() {
            return;
        }

        change.out.put_op(Op::SharedValues);
        change
            .out
            .put32(u32::try_from(words.len()).unwrap_or(u32::MAX));

        for word in words {
            change.out.put32(word);
        }

        self.shown.set_motion(change.wanted.motion().clone());
    }

    pub fn drawn(&self, id: i32) -> Option<Vec<u8>> {
        let view = self.shown.view(id)?;
        let mut out = Out::batch();
        out.create(id, &view.kind, count(view.props.len()));

        for (property, value) in &view.props {
            out.put16(*property);
            out.put(value);
        }

        out.put_op(Op::SetRoot);
        out.put(&id.to_le_bytes());
        out.put_op(Op::Commit);
        let batch = out.to_vec();
        out.discard();

        Some(batch)
    }

    pub fn repaint(&self) -> Vec<u8> {
        let mut out = Out::batch();
        let mut waiting: Vec<i32> = self.shown.root().into_iter().collect();

        while let Some(id) = waiting.pop() {
            let Some(view) = self.shown.view(id) else {
                continue;
            };
            out.update(id, count(view.props.len()));

            for (property, value) in &view.props {
                out.put16(*property);
                out.put(value);
            }

            waiting.extend(&view.children);
        }

        out.put_op(Op::Commit);
        let batch = out.to_vec();
        out.discard();

        batch
    }

    fn keys(&self, tree: &Tree, children: &[i32]) -> Vec<Key> {
        let mut seen: HashMap<(Vec<u8>, Option<Vec<u8>>), usize> = HashMap::new();

        children
            .iter()
            .map(|child| {
                let kind = tree
                    .view(*child)
                    .map(|view| view.kind.clone())
                    .unwrap_or_default();
                let identifier = self
                    .key
                    .and_then(|property| tree.view(*child)?.props.get(&property).cloned())
                    .or_else(|| identifier_in(tree, *child, self.identifier?, KEY_DEPTH));
                let ordinal = seen.entry((kind.clone(), identifier.clone())).or_default();
                let key = Key {
                    kind,
                    identifier,
                    ordinal: *ordinal,
                };
                *ordinal += 1;
                key
            })
            .collect()
    }

    fn create(&mut self, change: &mut Change, source: i32) -> i32 {
        let id = self.created;
        self.created += 1;
        self.sources.insert(id, source);
        let source_view = change.wanted.view(source).cloned().unwrap_or_default();
        change
            .out
            .create(id, &source_view.kind, count(source_view.props.len()));

        for (property, value) in &source_view.props {
            change.out.put16(*property);
            change.out.put(value);
        }

        let children: Vec<i32> = source_view
            .children
            .iter()
            .filter(|child| change.wanted.view(**child).is_some())
            .copied()
            .collect();
        let children: Vec<i32> = children
            .into_iter()
            .map(|child| self.create(change, child))
            .collect();

        if !children.is_empty() {
            change.out.put_children(id, &children);
        }

        self.shown.insert(
            id,
            View {
                children,
                ..source_view
            },
        );
        self.command(change, id, source);

        id
    }

    fn discard(&mut self, change: &mut Change, id: i32) {
        let mut removed = Vec::new();
        self.forget(id, &mut removed);

        if !removed.is_empty() {
            change.out.remove(&removed);
        }
    }

    fn forget(&mut self, id: i32, removed: &mut Vec<i32>) {
        self.sources.remove(&id);

        let Some(view) = self.shown.remove(id) else {
            return;
        };

        removed.push(id);

        for child in view.children {
            self.forget(child, removed);
        }
    }

    fn reconcile(&mut self, change: &mut Change, id: i32, source: i32) {
        let (Some(before), Some(after)) = (
            self.shown.view(id).cloned(),
            change.wanted.view(source).cloned(),
        ) else {
            return;
        };

        self.sources.insert(id, source);
        let props = changed_props(&before, &after);

        if !props.is_empty() {
            change.out.update(id, count(props.len()));

            for (property, value) in props {
                change.out.put16(property);

                match value {
                    Some(value) => change.out.put(value),
                    None => change.out.put_tag(Tag::Null),
                }
            }
        }

        let sources: Vec<i32> = after
            .children
            .iter()
            .filter(|child| change.wanted.view(**child).is_some())
            .copied()
            .collect();
        let mut reusable: HashMap<Key, i32> = self
            .keys(&self.shown, &before.children)
            .into_iter()
            .zip(before.children.iter().copied())
            .collect();
        let children: Vec<i32> = self
            .keys(change.wanted, &sources)
            .into_iter()
            .zip(sources)
            .map(|(key, child)| match reusable.remove(&key) {
                Some(shown) => {
                    self.reconcile(change, shown, child);
                    shown
                }
                None => self.create(change, child),
            })
            .collect();

        for gone in before
            .children
            .iter()
            .filter(|child| !children.contains(child))
        {
            self.discard(change, *gone);
        }

        if children != before.children {
            put_child_change(
                &mut change.out,
                id,
                &before.children,
                &children,
                self.whole_lists,
            );
        }

        if let Some(view) = self.shown.view_mut(id) {
            view.props = after.props;
            view.children = children;
        }

        self.command(change, id, source);
    }
}

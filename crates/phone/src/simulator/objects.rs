use std::collections::BTreeSet;

use astral_guest::View;
use astral_world::{FieldChange, Object, ObjectKind, ObjectPlace};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Simulator, locate};
use crate::journal::Cause;
use crate::laid_over::{is_laid_over, raised_id};
use crate::routes::id_of;
use crate::silence::Again;

const SHORTEST_ID: usize = 17;
const MAXIMUM_UNDO: usize = 100;

const UNSEEN: [&str; 4] = [
    "accessibilityHint",
    "accessibilityLabel",
    "accessibilityValue",
    "key",
];

/// A change of one field of an object on the simulated Discord.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ObjectChange {
    pub place: ObjectPlace,
    pub field: String,
    pub change: FieldChange,
}

fn ids_in(name: &str) -> impl Iterator<Item = &str> {
    name.split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|part| {
            *part == astral_mirror::ME
                || (part.len() >= SHORTEST_ID && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
}

fn names_of(node: &Value) -> [&str; 2] {
    [
        node["props"]["key"].as_str().unwrap_or_default(),
        id_of(node),
    ]
}

fn numbered(node: &Value) -> Option<i32> {
    i32::try_from(node["id"].as_i64()?).ok()
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn outermost_with(node: &Value, id: &str, found: &mut BTreeSet<i32>) {
    if names_of(node)
        .into_iter()
        .flat_map(ids_in)
        .any(|part| part == id)
    {
        found.extend(numbered(node));
        return;
    }

    for child in children(node) {
        outermost_with(child, id, found);
    }
}

fn all_ids(node: &Value, found: &mut Vec<i32>) {
    found.extend(numbered(node));

    for child in children(node) {
        all_ids(child, found);
    }
}

fn looks_different(plain: Option<&View>, marked: Option<&View>, unseen: &[u16]) -> bool {
    let (Some(plain), Some(marked)) = (plain, marked) else {
        return false;
    };

    plain
        .props
        .iter()
        .any(|(name, value)| !unseen.contains(name) && marked.props.get(name) != Some(value))
}

impl Simulator {
    /// The objects behind what a finger points at, given every node there from the front to the back.
    /// Empty layers often lie over the chat, so a message further back wins over them.
    pub fn objects_at(&self, nodes: &[i32]) -> Vec<Object> {
        let tree = self.phone.tree().unwrap_or_default();
        let found: Vec<Vec<ObjectPlace>> = nodes
            .iter()
            .filter_map(|node| self.objects_named(&tree, *node))
            .collect();

        let is_around = |places: &&Vec<ObjectPlace>| {
            places.first().is_none_or(|place| {
                place.kind == ObjectKind::Guild
                    || (place.kind == ObjectKind::Channel && place.id == self.channel)
            })
        };

        let places = found
            .iter()
            .find(|places| !is_around(places))
            .or_else(|| found.first())
            .cloned()
            .or_else(|| {
                let person = self.person.as_deref()?;
                Some(self.server.objects_of(person, &self.channel))
            })
            .unwrap_or_else(|| self.server.objects_of_channel(&self.channel));

        self.objects(&places)
    }

    fn objects_named(&self, tree: &Value, node: i32) -> Option<Vec<ObjectPlace>> {
        let mut above = Vec::new();
        let hit = locate(tree, i64::from(self.recorded(node)), &mut above);
        above.reverse();

        hit.into_iter()
            .chain(above)
            .flat_map(names_of)
            .flat_map(ids_in)
            .map(|id| self.server.objects_of(id, &self.channel))
            .find(|found| !found.is_empty())
    }

    pub fn objects(&self, places: &[ObjectPlace]) -> Vec<Object> {
        places
            .iter()
            .filter_map(|place| self.server.object(place))
            .collect()
    }

    /// Changes a field on the simulated Discord, which tells the phone as Discord would.
    ///
    /// # Errors
    ///
    /// Says why Discord could never send such an object.
    pub fn edit_object(&mut self, wanted: &ObjectChange) -> Result<(), String> {
        let ObjectChange {
            place,
            field,
            change,
        } = wanted;
        let edit = self.server.edit_object(place, field, change.clone())?;

        if edit.is_empty() {
            return Ok(());
        }

        self.note_deed(
            Again::Edit {
                change: wanted.clone(),
            },
            field,
        );

        if self.edits.len() == MAXIMUM_UNDO {
            self.edits.remove(0);
        }

        self.edits.push(edit);
        self.tell_edit(place);

        Ok(())
    }

    /// Takes back the last change of a field, and answers whether there was one.
    pub fn undo_object(&mut self) -> bool {
        while let Some(edit) = self.edits.pop() {
            if self.server.undo_edit(&edit) {
                self.note_deed(Again::UndoEdit, "undo");
                self.tell_edit(&edit.place);
                return true;
            }
        }

        false
    }

    pub fn can_undo_object(&self) -> bool {
        !self.edits.is_empty()
    }

    fn tell_edit(&mut self, place: &ObjectPlace) {
        for event in self.server.take_events() {
            self.note(Some(Cause::Gateway {
                event: event["t"].as_str().unwrap_or_default().to_owned(),
                data: event["d"].clone(),
            }));
            self.hold_or_arrive(event);
        }

        self.sync();

        if let Some(row) = self.client.forget_missing(place, &self.server) {
            self.store.write(&[row]);
            self.stale = true;
        }
    }

    /// Every node on the screen that shows an object.
    pub fn nodes_showing(&mut self, place: &ObjectPlace) -> BTreeSet<i32> {
        let tree = self.phone.tree().unwrap_or_default();
        let mut found = BTreeSet::new();

        if place.kind == ObjectKind::Message {
            outermost_with(&tree, &place.id, &mut found);
        } else {
            found = self.nodes_that_would_change(&tree, place);
        }

        if self.route().is_some_and(is_laid_over) {
            found = found.into_iter().map(raised_id).collect();
        }

        found
    }

    fn nodes_that_would_change(&mut self, tree: &Value, place: &ObjectPlace) -> BTreeSet<i32> {
        let Some((plain, names)) = self.composed() else {
            return BTreeSet::new();
        };

        let replaced = self.client.mark_object(place);
        let marked = self.composed();
        self.client.unmark(replaced);

        let Some((marked, _)) = marked else {
            return BTreeSet::new();
        };

        let unseen: Vec<u16> = names
            .iter()
            .enumerate()
            .filter(|(_, name)| name.as_deref().is_some_and(|name| UNSEEN.contains(&name)))
            .filter_map(|(id, _)| u16::try_from(id).ok())
            .collect();
        let mut shown = Vec::new();
        all_ids(tree, &mut shown);

        shown
            .into_iter()
            .filter(|id| {
                self.phone.source_of(*id).is_some_and(|source| {
                    looks_different(plain.view(source), marked.view(source), &unseen)
                })
            })
            .collect()
    }

    fn composed(&mut self) -> Option<(astral_guest::Tree, Vec<Option<String>>)> {
        let screen = self.stack.last()?.screen;
        let snapshot = self.snapshot();
        let view = self.view(&snapshot);
        let drawn = self
            .library
            .screen(screen.capture, screen.cut, Some((&snapshot, &view)))?;

        Some((drawn.tree, drawn.names.to_vec()))
    }
}

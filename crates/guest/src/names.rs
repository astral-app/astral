use std::collections::HashMap;

use astral_wire::cursor::Cursor;
use astral_wire::tag::Tag;

use crate::tree::Tree;

#[derive(Clone, Debug, Default)]
pub struct Names {
    table: Vec<Option<String>>,
    ids: HashMap<String, u16>,
}

pub struct Translation(Vec<Option<u16>>);

impl Names {
    pub fn table(&self) -> &[Option<String>] {
        &self.table
    }

    pub fn id(&self, name: &str) -> Option<u16> {
        self.ids.get(name).copied()
    }

    pub fn learn(&mut self, name: &str) -> Option<u16> {
        if let Some(id) = self.id(name) {
            return Some(id);
        }

        let id = u16::try_from(self.table.len()).ok()?;
        self.table.push(Some(name.to_owned()));
        self.ids.insert(name.to_owned(), id);

        Some(id)
    }

    pub fn adopt(&mut self, table: &[Option<String>]) -> Translation {
        if self.table.is_empty() {
            self.table = table.to_vec();
            self.ids = table
                .iter()
                .enumerate()
                .rev()
                .filter_map(|(index, name)| Some((name.clone()?, u16::try_from(index).ok()?)))
                .collect();
        }

        Translation(
            table
                .iter()
                .map(|name| name.as_deref().and_then(|name| self.learn(name)))
                .collect(),
        )
    }
}

impl Translation {
    pub fn changes_nothing(&self) -> bool {
        self.0
            .iter()
            .enumerate()
            .all(|(index, id)| id.is_none_or(|id| usize::from(id) == index))
    }

    fn id(&self, property: u16) -> u16 {
        self.0
            .get(usize::from(property))
            .copied()
            .flatten()
            .unwrap_or(property)
    }

    fn value(&self, cursor: &mut Cursor, out: &mut Vec<u8>) {
        let start = cursor.offset();
        let tag = cursor.read8();

        match Tag::parse(tag) {
            Some(Tag::Array) => {
                let count = cursor.read32();
                out.push(tag);
                out.extend_from_slice(&count.to_le_bytes());

                for _ in 0..count {
                    if cursor.failed() {
                        return;
                    }

                    self.value(cursor, out);
                }
            }
            Some(Tag::Map) => {
                let count = cursor.read32();
                out.push(tag);
                out.extend_from_slice(&count.to_le_bytes());

                for _ in 0..count {
                    if cursor.failed() {
                        return;
                    }

                    let property = self.id(cursor.read16());
                    out.extend_from_slice(&property.to_le_bytes());
                    self.value(cursor, out);
                }
            }
            _ => {
                cursor.skip_value(tag, 0);

                if !cursor.failed() {
                    out.extend_from_slice(&cursor.bytes()[start..cursor.offset()]);
                }
            }
        }
    }

    pub fn translate(&self, tree: &Tree) -> Tree {
        if self.changes_nothing() {
            return tree.clone();
        }

        tree.map_props(|property, value| {
            let mut translated = Vec::with_capacity(value.len());
            self.value(&mut Cursor::new(value, 0), &mut translated);

            (self.id(property), translated)
        })
    }
}

use astral_wire::cursor::Cursor;
use astral_wire::tag::Tag;

use crate::tree::{Tree, View};

type Recolor<'a> = dyn FnMut(u16, u32) -> u32 + 'a;

struct Found {
    offset: usize,
    property: u16,
}

fn find_colors(cursor: &mut Cursor, property: u16, found: &mut Vec<Found>) {
    let tag = cursor.read8();

    match Tag::parse(tag) {
        Some(Tag::Long | Tag::Int) => {
            found.push(Found {
                offset: cursor.offset(),
                property,
            });
            cursor.skip_value(tag, 0);
        }
        Some(Tag::Array) => {
            for _ in 0..cursor.read32() {
                if cursor.failed() {
                    return;
                }

                find_colors(cursor, property, found);
            }
        }
        Some(Tag::Map) => {
            for _ in 0..cursor.read32() {
                if cursor.failed() {
                    return;
                }

                let nested = cursor.read16();
                find_colors(cursor, nested, found);
            }
        }
        _ => cursor.skip_value(tag, 0),
    }
}

fn color_at(value: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = value.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

impl View {
    pub fn color(&self, property: u16) -> Option<u32> {
        let value = self.props.get(&property)?;
        matches!(Tag::parse(*value.first()?)?, Tag::Long | Tag::Int)
            .then(|| color_at(value, 1))
            .flatten()
    }

    pub fn set_int(&mut self, property: u16, number: i32) {
        let mut value = vec![Tag::Int as u8];
        value.extend_from_slice(&number.to_le_bytes());
        self.props.insert(property, value);
    }

    pub fn number(&self, property: u16) -> Option<f64> {
        let value = self.props.get(&property)?;
        let bytes = value.get(1..)?;

        match Tag::parse(*value.first()?)? {
            Tag::Double => Some(f64::from_le_bytes(bytes.try_into().ok()?)),
            Tag::Int => Some(f64::from(i32::from_le_bytes(bytes.try_into().ok()?))),
            _ => None,
        }
    }

    pub fn set_number(&mut self, property: u16, number: f64) {
        let mut value = vec![Tag::Double as u8];
        value.extend_from_slice(&number.to_le_bytes());
        self.props.insert(property, value);
    }

    pub fn map_numbers(&mut self, property: u16, change: impl Fn(f64) -> f64) {
        if let Some(number) = self.number(property) {
            let changed = change(number);

            if changed != number {
                self.set_number(property, changed);
            }

            return;
        }

        let Some(value) = self.props.get_mut(&property) else {
            return;
        };

        if value.first() != Some(&(Tag::Quad as u8)) {
            return;
        }

        for side in value[1..].as_chunks_mut::<4>().0 {
            let changed = change(f64::from(f32::from_le_bytes(*side))) as f32;
            *side = changed.to_le_bytes();
        }
    }

    pub fn set_flag(&mut self, property: u16, flag: bool) {
        self.props.insert(property, vec![Tag::flag(flag) as u8]);
    }

    pub fn text(&self, property: u16) -> Option<&str> {
        let value = self.props.get(&property)?;
        let mut cursor = Cursor::new(value, 0);

        if Tag::parse(cursor.read8()) != Some(Tag::String) {
            return None;
        }

        let length = cursor.read32() as usize;
        std::str::from_utf8(cursor.take(length)?).ok()
    }

    pub fn recolor(&mut self, change: &mut Recolor) {
        for (property, value) in &mut self.props {
            let mut found = Vec::new();
            find_colors(&mut Cursor::new(value, 0), *property, &mut found);

            for Found { offset, property } in found {
                if let Some(color) = color_at(value, offset) {
                    let changed = change(property, color);
                    value[offset..offset + 4].copy_from_slice(&changed.to_le_bytes());
                }
            }
        }
    }
}

impl Tree {
    pub fn edit<C: Clone>(&mut self, start: C, mut edit: impl FnMut(&mut View, &C) -> C) {
        let mut waiting: Vec<(i32, C)> =
            self.root().map(|root| (root, start)).into_iter().collect();

        while let Some((id, around)) = waiting.pop() {
            let Some(view) = self.view_mut(id) else {
                continue;
            };
            let inside = edit(view, &around);
            waiting.extend(view.children.iter().map(|child| (*child, inside.clone())));
        }
    }
}

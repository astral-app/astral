use super::tag::Tag;

const HEADER: usize = 5;
const MAX_VALUE: usize = 512;
const TOO_LARGE: u16 = u16::MAX;

/// The values Discord last gave a node, packed one after the other.
#[derive(Clone, Default)]
pub struct SavedProps(Vec<u8>);

pub enum Saved<'a> {
    Value(u8, &'a [u8]),
    Lost,
    Absent,
}

fn short(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

impl SavedProps {
    fn find(&self, property: u16) -> Option<(usize, usize)> {
        let mut start = 0;

        while let Some(header) = self.0.get(start..start + HEADER) {
            let length = match short(&header[3..]) {
                TOO_LARGE => 0,
                length => usize::from(length),
            };

            let end = start + HEADER + length;

            if short(header) == property {
                return Some((start, end));
            }

            start = end;
        }

        None
    }

    pub fn store(&mut self, property: u16, tag: u8, value: &[u8]) {
        if let Some((start, end)) = self.find(property) {
            self.0.drain(start..end);
        }

        let is_lost = value.len() > MAX_VALUE || tag == Tag::WordRef;

        let length = if is_lost {
            TOO_LARGE
        } else {
            value.len() as u16
        };

        self.0.extend(property.to_le_bytes());
        self.0.push(tag);
        self.0.extend(length.to_le_bytes());

        if !is_lost {
            self.0.extend(value);
        }
    }

    pub fn get(&self, property: u16) -> Saved<'_> {
        let Some((start, end)) = self.find(property) else {
            return Saved::Absent;
        };

        if short(&self.0[start + 3..]) == TOO_LARGE {
            return Saved::Lost;
        }

        Saved::Value(self.0[start + 2], &self.0[start + HEADER..end])
    }
}

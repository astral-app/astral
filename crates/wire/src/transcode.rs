use super::tag::{Op, Tag};

const MAX_DEPTH: usize = 6;
const MAX_ITEMS: u32 = 4096;
const WORD_EDIT_SIZE: usize = 6;

pub type Replace<'a> = dyn FnMut(&str, &[u8]) -> Option<Vec<u8>> + 'a;

struct Transcoder<'a, 'b> {
    bytes: &'a [u8],
    offset: usize,
    out: Vec<u8>,
    names: &'a [Option<String>],
    path: Vec<String>,
    replace: &'b mut Replace<'b>,
}

impl Transcoder<'_, '_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let end = self
            .offset
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len())?;
        let taken = &self.bytes[self.offset..end];
        self.offset = end;
        Some(taken)
    }

    fn copy(&mut self, count: usize) -> Option<()> {
        let start = self.offset;
        self.take(count)?;
        self.out.extend_from_slice(&self.bytes[start..self.offset]);
        Some(())
    }

    fn copy_u8(&mut self) -> Option<u8> {
        let value = *self.take(1)?.first()?;
        self.out.push(value);
        Some(value)
    }

    fn copy_u16(&mut self) -> Option<u16> {
        let value = u16::from_le_bytes(self.take(2)?.try_into().ok()?);
        self.out.extend_from_slice(&value.to_le_bytes());
        Some(value)
    }

    fn copy_u32(&mut self) -> Option<u32> {
        let value = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
        self.out.extend_from_slice(&value.to_le_bytes());
        Some(value)
    }

    fn copy_count(&mut self) -> Option<u32> {
        self.copy_u32().filter(|count| *count <= MAX_ITEMS)
    }

    fn string(&mut self, length: usize) -> Option<()> {
        let original = self.take(length)?.to_vec();
        let key = self.path.join(".");
        let text = (self.replace)(&key, &original).unwrap_or(original);
        let length = u32::try_from(text.len()).ok()?;
        self.out.extend_from_slice(&length.to_le_bytes());
        self.out.extend_from_slice(&text);
        Some(())
    }

    fn tagged(&mut self, depth: usize) -> Option<()> {
        let tag = self.copy_u8()?;
        self.value(tag, depth)
    }

    fn value(&mut self, tag: u8, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }

        match Tag::parse(tag)? {
            Tag::Null | Tag::False | Tag::True => Some(()),
            Tag::Int => self.copy(4),
            Tag::Long | Tag::Double => self.copy(8),
            Tag::Quad => self.copy(16),
            Tag::String => {
                let length = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
                self.string(length as usize)
            }
            Tag::Array => {
                for _ in 0..self.copy_count()? {
                    self.tagged(depth + 1)?;
                }

                Some(())
            }
            Tag::Map => {
                for _ in 0..self.copy_count()? {
                    let id = self.copy_u16()?;
                    self.keyed(self.name(id), depth)?;
                }

                Some(())
            }
            Tag::Object => {
                for _ in 0..self.copy_count()? {
                    let length = self.copy_u32()? as usize;
                    let start = self.offset;
                    self.copy(length)?;
                    let key = String::from_utf8_lossy(&self.bytes[start..self.offset]).into_owned();
                    self.keyed(key, depth)?;
                }

                Some(())
            }
            Tag::Words => {
                let count = self.copy_count()?;
                self.copy(count as usize * 4)
            }
            Tag::WordRef => {
                self.copy_u32()?;
                let edits = self.copy_u16()?;
                self.copy(usize::from(edits) * WORD_EDIT_SIZE)
            }
        }
    }

    fn name(&self, id: u16) -> String {
        self.names
            .get(usize::from(id))
            .and_then(Option::as_deref)
            .map_or_else(|| id.to_string(), str::to_owned)
    }

    fn keyed(&mut self, key: String, depth: usize) -> Option<()> {
        self.path.push(key);
        let result = self.tagged(depth + 1);
        self.path.pop();
        result
    }

    fn properties(&mut self) -> Option<()> {
        for _ in 0..self.copy_u16()? {
            let id = self.copy_u16()?;
            self.path.push(self.name(id));
            let tag = self.copy_u8()?;
            let result = self.value(tag, 0);
            self.path.pop();
            result?;
        }

        Some(())
    }

    fn ids(&mut self) -> Option<()> {
        let count = self.copy_u32()? as usize;
        self.copy(count.checked_mul(4)?)
    }

    fn op(&mut self, op: u8) -> Option<()> {
        match Op::parse(op)? {
            Op::Create => {
                self.copy(4)?;
                let length = self.copy_u16()?;
                self.copy(usize::from(length))?;
                self.properties()
            }
            Op::Update => {
                self.copy(4)?;
                self.properties()
            }
            Op::SetChildren | Op::ChildSubset => {
                self.copy(4)?;
                self.ids()
            }
            Op::Remove | Op::SharedValues => self.ids(),
            Op::SetRoot | Op::ViewSignal => self.copy(4),
            Op::SetFocus => {
                if self.copy_u8()? != 0 {
                    self.copy(4)?;
                }

                Some(())
            }
            Op::Command => {
                self.copy(4)?;
                let tag = self.copy_u8()?;
                self.value(tag, 0)
            }
            Op::Commit => Some(()),
            Op::BackPlan => {
                self.copy(4)?;

                for _ in 0..self.copy_count()? {
                    self.copy(9)?;
                    let length = self.copy_u16()?;
                    self.copy(usize::from(length))?;
                }

                Some(())
            }
            Op::EditChildren => {
                self.copy(4)?;

                for _ in 0..self.copy_count()? {
                    self.copy(8)?;
                    self.ids()?;
                }

                Some(())
            }
        }
    }
}

pub fn map_strings<'a>(
    bytes: &'a [u8],
    names: &'a [Option<String>],
    replace: &'a mut Replace<'a>,
) -> Option<Vec<u8>> {
    let mut transcoder = Transcoder {
        bytes,
        offset: 0,
        out: Vec::with_capacity(bytes.len()),
        names,
        path: Vec::new(),
        replace,
    };

    transcoder.copy_u8()?;

    while transcoder.offset < bytes.len() {
        let op = transcoder.copy_u8()?;
        transcoder.op(op)?;
    }

    Some(transcoder.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANY_IDS: u32 = 6000;

    #[test]
    fn a_batch_may_share_thousands_of_values() {
        let mut batch = vec![1, Op::SharedValues as u8];
        batch.extend_from_slice(&MANY_IDS.to_le_bytes());
        batch.extend((0..MANY_IDS).flat_map(u32::to_le_bytes));
        let mut keep = |_: &str, _: &[u8]| None;

        assert_eq!(map_strings(&batch, &[], &mut keep), Some(batch.clone()));
        assert!(crate::replay::read(&batch).is_some());
    }
}

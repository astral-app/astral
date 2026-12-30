use std::cell::RefCell;
use std::io::{Error, Read, Result, Seek, SeekFrom};
use std::rc::Rc;

const BLOCK: u64 = 4 * 1024 * 1024;

/// A part of the file that has to arrive before the check can go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Wanted {
    pub offset: u64,
    pub length: u64,
}

#[derive(Default)]
struct Held {
    length: u64,
    blocks: std::collections::BTreeMap<u64, Vec<u8>>,
    wanted: Option<Wanted>,
}

/// A file of which only some parts are here, so a browser never has to read all of it.
#[derive(Clone, Default)]
pub struct PartialFile(Rc<RefCell<Held>>);

pub struct Cursor {
    file: PartialFile,
    position: u64,
}

impl PartialFile {
    pub fn new(length: u64) -> Self {
        Self(Rc::new(RefCell::new(Held {
            length,
            ..Held::default()
        })))
    }

    pub fn supply(&self, offset: u64, bytes: Vec<u8>) {
        self.0.borrow_mut().blocks.insert(offset / BLOCK, bytes);
    }

    /// Drops the parts that end before `offset`, so a long read never holds the whole file.
    pub fn forget_before(&self, offset: u64) {
        self.0
            .borrow_mut()
            .blocks
            .retain(|index, _| (index + 1) * BLOCK > offset);
    }

    pub fn take_wanted(&self) -> Option<Wanted> {
        self.0.borrow_mut().wanted.take()
    }

    pub fn reader(&self) -> Cursor {
        Cursor {
            file: self.clone(),
            position: 0,
        }
    }
}

impl Read for Cursor {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        let mut held = self.file.0.borrow_mut();

        if self.position >= held.length || out.is_empty() {
            return Ok(0);
        }

        let index = self.position / BLOCK;
        let start = (self.position % BLOCK) as usize;

        let Some(rest) = held.blocks.get(&index).and_then(|block| block.get(start..)) else {
            let offset = index * BLOCK;
            held.wanted = Some(Wanted {
                offset,
                length: BLOCK.min(held.length - offset),
            });
            return Err(Error::other("this part of the file isn't here yet"));
        };

        let count = rest.len().min(out.len());
        out[..count].copy_from_slice(&rest[..count]);
        self.position += count as u64;

        Ok(count)
    }
}

impl Seek for Cursor {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        let length = self.file.0.borrow().length;

        let target = match to {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(offset) => length.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };

        self.position = target.ok_or_else(|| Error::other("before the start of the file"))?;

        Ok(self.position)
    }
}

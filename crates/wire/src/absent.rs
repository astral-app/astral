use super::cursor::Cursor;
use super::format::BATCH_VERSION;
use super::out::Out;
use super::properties::{ABSENT, current};
use super::tag::{Op, Part, Tag};

const MOST_NESTED_VALUES: u32 = 16;

struct Cleaned<'a> {
    source: &'a [u8],
    cursor: Cursor<'a>,
    out: Out,
    dropped: usize,
}

impl Cleaned<'_> {
    fn copy_from(&mut self, start: usize) {
        self.out
            .put(self.source.get(start..self.cursor.offset()).unwrap_or(&[]));
    }

    fn value(&mut self, depth: u32) {
        let start = self.cursor.offset();
        let tag = self.cursor.read8();

        match Tag::parse(tag) {
            _ if depth > MOST_NESTED_VALUES => {
                self.cursor.skip_value(tag, 0);
                self.copy_from(start);
            }
            Some(Tag::Array) => {
                let count = self.cursor.read32();
                self.copy_from(start);

                for _ in 0..count {
                    if self.cursor.failed() {
                        break;
                    }

                    self.value(depth + 1);
                }
            }
            Some(Tag::Map) => {
                let count = self.cursor.read32();
                self.out.put_tag(Tag::Map);
                let count_at = self.out.length;
                self.out.put32(count);
                let kept = self.entries(count, depth + 1);
                self.out.patch(count_at, &kept.to_le_bytes());
            }
            _ => {
                self.cursor.skip_value(tag, 0);
                self.copy_from(start);
            }
        }
    }

    fn entries(&mut self, count: u32, depth: u32) -> u32 {
        let gradient = current().background_gradient;
        let mut kept = 0;

        for _ in 0..count {
            if self.cursor.failed() {
                break;
            }

            let start = self.out.length;
            let dropped = self.dropped;
            let property = self.cursor.read16();
            self.out.put16(property);
            self.value(depth);
            let is_broken_gradient = property == gradient && self.dropped != dropped;

            if property == ABSENT || is_broken_gradient {
                self.out.length = start;
                self.dropped += 1;
            } else {
                kept += 1;
            }
        }

        kept
    }

    fn properties(&mut self, start: usize) {
        self.copy_from(start);
        let count = self.cursor.read16();
        let count_at = self.out.length;
        self.out.put16(count);
        let kept = u16::try_from(self.entries(u32::from(count), 0)).unwrap_or(count);
        self.out.patch(count_at, &kept.to_le_bytes());
    }

    fn operation(&mut self) -> bool {
        let start = self.cursor.offset();

        let Some(op) = Op::parse(self.cursor.read8()) else {
            self.out.put(&self.source[start..]);
            return false;
        };

        if op == Op::Create || op == Op::Update {
            self.cursor.skip_part(Part::View);

            if op == Op::Create {
                let kind = usize::from(self.cursor.read16());
                self.cursor.skip(kind);
            }

            self.properties(start);
            return true;
        }

        for part in op.layout() {
            self.cursor.skip_part(*part);
        }

        self.copy_from(start);
        true
    }
}

/// The batch without the properties this Discord build doesn't have, or nothing if it has none of them.
pub fn without_absent(batch: &[u8]) -> Option<Out> {
    if batch.first() != Some(&BATCH_VERSION) {
        return None;
    }

    let mut copy = Cleaned {
        source: batch,
        cursor: Cursor::new(batch, 1),
        out: Out::default(),
        dropped: 0,
    };

    copy.out.put8(BATCH_VERSION);

    while !copy.cursor.at_end() && !copy.cursor.failed() && copy.operation() {}

    if copy.dropped == 0 || copy.cursor.failed() || copy.out.failed != 0 {
        copy.out.discard();
        return None;
    }

    Some(copy.out)
}

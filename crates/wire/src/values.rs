//! Reads a batch into the value its summary with all texts would parse to, without writing that summary first.

use serde_json::{Map, Value};

use super::summary::{MAX_DEPTH, Reader, general};
use super::tag::{Op, Part, Tag};

/// The largest whole number a summary writes without an exponent.
const MAX_WHOLE: f64 = 999_999.0;

struct Values<'a> {
    reader: Reader<'a>,
}

fn named(name: &str, value: Value) -> Value {
    Value::Object(Map::from_iter([(name.to_owned(), value)]))
}

/// The number as the summary rounds it, or nothing when JSON has no such number.
fn number(value: f64, precision: i32) -> Option<Value> {
    if value.fract() == 0.0
        && value.abs() <= 10f64.powi(precision) - 1.0
        && value.abs() <= MAX_WHOLE
    {
        return Some(Value::from(value as i64));
    }

    serde_json::from_str(&general(value, precision)).ok()
}

impl Values<'_> {
    fn text(&mut self, length: u32) -> Option<Value> {
        let bytes = self.reader.take(length as usize)?;
        Some(Value::String(String::from_utf8_lossy(bytes).into_owned()))
    }

    /// Reads up to `count` items, and stops early where the batch ends.
    fn items(
        &mut self,
        count: u32,
        mut read: impl FnMut(&mut Self) -> Option<Value>,
    ) -> Option<Value> {
        let mut items = Vec::with_capacity(count.min(64) as usize);

        for _ in 0..count {
            if self.reader.failed {
                break;
            }

            items.push(read(self)?);
        }

        Some(Value::Array(items))
    }

    fn tagged(&mut self, depth: usize) -> Option<Value> {
        let tag = self.reader.u8();
        let value = self.value(tag, depth)?;
        Some(Value::Array(vec![Value::from(tag), value]))
    }

    fn value(&mut self, tag: u8, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }

        match Tag::parse(tag)? {
            Tag::Null => Some(Value::Null),
            Tag::False => Some(Value::Bool(false)),
            Tag::True => Some(Value::Bool(true)),
            Tag::Int => Some(Value::from(self.reader.i32())),
            Tag::Long => Some(Value::from(self.reader.u64() as i64)),
            Tag::Double => number(f64::from_bits(self.reader.u64()), 6),
            Tag::String => {
                let length = self.reader.u32();
                self.text(length)
            }
            Tag::Array => {
                let count = self.reader.count()?;
                self.items(count, |values| values.tagged(depth + 1))
            }
            Tag::Map => {
                let count = self.reader.count()?;
                let entries = self.items(count, |values| {
                    let key = values.reader.u16();
                    let value = values.tagged(depth + 1)?;
                    Some(Value::Array(vec![Value::from(key), value]))
                })?;
                Some(named("m", entries))
            }
            Tag::Quad => (0..4)
                .map(|_| number(f64::from(f32::from_bits(self.reader.u32())), 4))
                .collect::<Option<Vec<_>>>()
                .map(Value::Array),
            Tag::Object => {
                let count = self.reader.count()?;
                let entries = self.items(count, |values| {
                    let length = values.reader.u32();
                    let key = values.text(length)?;
                    let value = values.tagged(depth + 1)?;
                    Some(Value::Array(vec![key, value]))
                })?;
                Some(named("k", entries))
            }
            Tag::Words => {
                let count = self.reader.count()?;
                self.reader.take(count as usize * 4)?;
                Some(named("words", Value::from(count)))
            }
            Tag::WordRef => {
                let cached = self.reader.u32();
                let edits = self.reader.u16();
                self.reader.take(usize::from(edits) * 6)?;
                Some(Value::Object(Map::from_iter([
                    ("cached".to_owned(), Value::from(cached)),
                    ("edits".to_owned(), Value::from(edits)),
                ])))
            }
        }
    }

    fn properties(&mut self) -> Option<Value> {
        let count = self.reader.u16();

        self.items(u32::from(count), |values| {
            let property = values.reader.u16();
            let tag = values.reader.u8();
            let value = values.value(tag, 0)?;
            Some(Value::Array(vec![
                Value::from(property),
                Value::from(tag),
                value,
            ]))
        })
    }

    fn part(&mut self, part: Part) -> Option<Value> {
        match part {
            Part::View | Part::Other | Part::Optional => Some(Value::from(self.reader.i32())),
            Part::Kind => Some(Value::from(self.reader.u8())),
            Part::Count => Some(Value::from(self.reader.u32())),
            Part::Name => {
                let length = self.reader.u16();
                self.text(u32::from(length))
            }
            Part::Properties => self.properties(),
            Part::Value => self.tagged(0),
            Part::Ids => {
                let count = self.reader.id_count()?;
                self.items(count, |values| Some(Value::from(values.reader.i32())))
            }
            Part::Many(parts) => {
                let count = self.reader.count().unwrap_or(0);
                self.items(count, |values| {
                    parts
                        .iter()
                        .map(|part| values.part(*part))
                        .collect::<Option<Vec<_>>>()
                        .map(Value::Array)
                })
            }
        }
    }

    fn op(&mut self) -> Option<Value> {
        let code = self.reader.u8();
        let mut read = vec![Value::from(code)];

        let Some(op) = Op::parse(code) else {
            self.reader.failed = true;
            return Some(Value::Array(read));
        };

        for part in op.layout() {
            if *part == Part::Optional && self.reader.u8() == 0 {
                continue;
            }

            read.push(self.part(*part)?);
        }

        Some(Value::Array(read))
    }
}

pub fn read(bytes: &[u8]) -> Option<Value> {
    let mut values = Values {
        reader: Reader::new(bytes),
    };
    let version = values.reader.u8();
    let mut ops = Vec::new();

    while version == 1 && !values.reader.failed && values.reader.offset < bytes.len() {
        ops.push(values.op()?);
    }

    let complete = !values.reader.failed && values.reader.offset == bytes.len();

    Some(Value::Object(Map::from_iter([
        ("v".to_owned(), Value::from(version)),
        ("bytes".to_owned(), Value::from(bytes.len())),
        ("ops".to_owned(), Value::Array(ops)),
        ("complete".to_owned(), Value::Bool(complete)),
        ("overflow".to_owned(), Value::Bool(false)),
    ])))
}

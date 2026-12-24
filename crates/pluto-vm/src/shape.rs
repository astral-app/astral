use std::rc::Rc;

use hashbrown::HashMap;

use crate::value::{Kind, TableRef, Value};
use crate::vm::{Error, Vm};

const NOTHING: u16 = 1;
const NUMBER: u16 = 1 << 1;
const INTEGER: u16 = 1 << 2;
const FLOAT: u16 = 1 << 3;
const BOOLEAN: u16 = 1 << 4;
const TEXT: u16 = 1 << 5;
const FUNCTION: u16 = 1 << 6;
const USERDATA: u16 = 1 << 7;
const TABLE: u16 = 1 << 8;
const ANYTHING: u16 = 1 << 9;

struct Field {
    name: Value,
    kinds: u16,
    record: Option<usize>,
}

struct Record {
    fields: Vec<Field>,
}

struct Shape {
    records: Vec<Record>,
    can_repeat: bool,
}

/// Shapes that were read before, by the address of the constant that is kept beside them.
#[derive(Default)]
pub(crate) struct Known(HashMap<usize, (Value, Rc<Shape>)>);

fn kind_of(letter: u8) -> Option<u16> {
    Some(match letter {
        b'0' => NOTHING,
        b'n' => NUMBER,
        b'i' => INTEGER,
        b'f' => FLOAT,
        b'b' => BOOLEAN,
        b's' => TEXT,
        b'c' => FUNCTION,
        b'u' => USERDATA,
        b't' => TABLE,
        b'*' => ANYTHING,
        _ => return None,
    })
}

fn parse_field(vm: &mut Vm, text: &[u8], records: usize) -> Option<Field> {
    let colon = text.iter().position(|byte| *byte == b':')?;
    let (name, mut rest) = (&text[..colon], &text[colon + 1..]);

    let mut field = Field {
        name: vm.interned(std::str::from_utf8(name).ok()?),
        kinds: 0,
        record: None,
    };

    while let [letter, after @ ..] = rest {
        rest = after;
        field.kinds |= kind_of(*letter)?;

        if *letter != b't' {
            continue;
        }

        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();

        if digits > 0 {
            let index = std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()?;
            field.record = Some(index).filter(|index| *index < records);
            field.record?;
            rest = &rest[digits..];
        }
    }

    Some(field)
}

/// Reads the text the compiler writes for a record; see `shape` in the compiler's `record.rs`.
fn parse(vm: &mut Vm, text: &[u8]) -> Option<Shape> {
    let parts: Vec<&[u8]> = text.split(|byte| *byte == b';').collect();

    let records: Vec<Record> = parts
        .iter()
        .map(|part| {
            let fields = part
                .split(|byte| *byte == b',')
                .map(|field| parse_field(vm, field, parts.len()))
                .collect::<Option<Vec<_>>>()?;

            Some(Record { fields })
        })
        .collect::<Option<_>>()?;
    let can_repeat = records.iter().enumerate().any(|(index, record)| {
        record
            .fields
            .iter()
            .any(|field| field.record.is_some_and(|inner| inner <= index))
    });

    Some(Shape {
        records,
        can_repeat,
    })
}

fn kinds_of(value: &Value) -> u16 {
    match value.kind() {
        Kind::Nil => NOTHING,
        Kind::Bool(_) => BOOLEAN,
        Kind::Int(_) => NUMBER | INTEGER,
        Kind::Float(_) => NUMBER | FLOAT,
        Kind::Str(_) => TEXT,
        Kind::Table(_) => TABLE,
        Kind::Lua(_) | Kind::Native(_) => FUNCTION,
        Kind::Userdata(_) | Kind::LightUserdata(_) => USERDATA,
        Kind::Thread(_) => 0,
    }
}

fn malformed() -> Error {
    Error::message("malformed record in the bytecode")
}

impl Vm {
    fn shape(&mut self, text: &Value) -> Result<Rc<Shape>, Error> {
        let address = text.identity();

        if let Some((_, known)) = self.shapes.0.get(&address) {
            return Ok(known.clone());
        }

        let shape = text
            .str_bytes()
            .and_then(|bytes| parse(self, bytes))
            .ok_or_else(malformed)?;
        let shape = Rc::new(shape);
        self.shapes.0.insert(address, (text.clone(), shape.clone()));

        Ok(shape)
    }

    fn field_of(&mut self, table: &TableRef, name: &Value) -> Result<Value, Error> {
        let (value, has_meta) = {
            let table = table.borrow();
            (table.get(name), table.meta.is_some())
        };

        if value.is_nil() && has_meta {
            return self.index(&Value::Table(table.clone()), name);
        }

        Ok(value)
    }

    /// Whether `value` has every field that the record in `text` declares, each of its type.
    /// Reads no other field, so a lazy table stays lazy.
    pub(crate) fn fits(&mut self, value: Value, text: &Value) -> Result<bool, Error> {
        if let Some([b'=', letter]) = text.str_bytes() {
            let kind = kind_of(*letter).ok_or_else(malformed)?;
            return Ok(kind & kinds_of(&value) != 0);
        }

        let shape = self.shape(text)?;
        let mut open = vec![(value, 0)];
        let mut seen = HashMap::new();

        while let Some((value, record)) = open.pop() {
            let Kind::Table(table) = value.kind() else {
                return Ok(false);
            };

            for field in &shape.records[record].fields {
                if field.kinds & ANYTHING != 0 {
                    continue;
                }

                let found = self.field_of(&table, &field.name)?;

                if field.kinds & kinds_of(&found) == 0 {
                    return Ok(false);
                }

                let Some(record) = field.record.filter(|_| found.table().is_some()) else {
                    continue;
                };

                let is_new = !shape.can_repeat
                    || seen
                        .insert((found.identity(), record), found.clone())
                        .is_none();

                if is_new {
                    open.push((found, record));
                }
            }
        }

        Ok(true)
    }
}

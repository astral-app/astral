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

const KIND_WORDS: [(u16, &str); 9] = [
    (NUMBER, "a number"),
    (INTEGER, "an integer"),
    (FLOAT, "a float"),
    (BOOLEAN, "a boolean"),
    (TEXT, "a string"),
    (FUNCTION, "a function"),
    (USERDATA, "a userdata"),
    (TABLE, "a table"),
    (NOTHING, "nil"),
];

const DEEPEST: usize = 100;
const MOST_CHECKS: usize = 20_000_000;
const LONGEST_QUOTE: usize = 40;

/// What a value can be: one of some kinds, records, lists and texts.
#[derive(Default)]
struct Kinds {
    kinds: u16,
    records: Vec<usize>,
    lists: Vec<Kinds>,
    choices: Vec<Vec<u8>>,
}

struct Field {
    name: Value,
    kinds: Kinds,
}

struct Record {
    fields: Vec<Field>,
}

struct Shape {
    root: Kinds,
    records: Vec<Record>,
    can_repeat: bool,
}

/// What a table can be described as.
#[derive(Clone, Copy)]
enum Described<'s> {
    Record(usize),
    List(&'s Kinds),
}

/// Shapes that were read before, by the address of the constant that is kept beside them.
#[derive(Default)]
pub(crate) struct Known(HashMap<usize, (Value, Read)>);

#[derive(Clone)]
enum Read {
    Shape(Rc<Shape>),
    Reader(Value),
}

enum Step {
    Field(Value),
    Item(i64),
}

/// A value that doesn't fit: the way to it, and what is wrong with it.
struct Misfit {
    at: usize,
    problem: String,
}

/// What a check has seen so far. The way to a value is only kept when somebody asks for it.
#[derive(Default)]
struct Check {
    steps: Vec<(usize, Step)>,
    explains: bool,
    checked: usize,
    seen: HashMap<(usize, usize), Value>,
    order: Vec<(usize, usize)>,
}

impl Check {
    fn step(&mut self, from: usize, step: impl FnOnce() -> Step) -> usize {
        if !self.explains {
            return 0;
        }

        self.steps.push((from, step()));
        self.steps.len()
    }

    fn misfit(&self, at: usize, problem: impl FnOnce() -> String) -> Misfit {
        Misfit {
            at,
            problem: if self.explains {
                problem()
            } else {
                String::new()
            },
        }
    }

    fn forget_since(&mut self, length: usize) {
        for key in self.order.drain(length..) {
            self.seen.remove(&key);
        }
    }

    fn path(&self, mut at: usize) -> String {
        let mut parts = Vec::new();

        while let Some((from, step)) = at.checked_sub(1).map(|index| &self.steps[index]) {
            parts.push(match step {
                Step::Field(name) => format!(
                    ".{}",
                    String::from_utf8_lossy(name.str_bytes().unwrap_or_default())
                ),
                Step::Item(index) => format!("[{index}]"),
            });
            at = *from;
        }

        parts.reverse();
        let path = parts.concat();

        match path.strip_prefix('.') {
            Some(path) => path.to_owned(),
            None if path.is_empty() => "the value".to_owned(),
            None => format!("value{path}"),
        }
    }
}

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

/// Reads the text that the compiler writes for a type; see `shape` in its `record.rs`.
struct Reader<'t> {
    text: &'t [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn take(&mut self, wanted: u8) -> bool {
        let is_next = self.peek() == Some(wanted);
        self.at += usize::from(is_next);
        is_next
    }

    fn until(&mut self, end: u8) -> Option<&[u8]> {
        let length = self.text[self.at..].iter().position(|byte| *byte == end)?;
        let found = &self.text[self.at..self.at + length];
        self.at += length + 1;
        Some(found)
    }

    fn number(&mut self) -> Option<usize> {
        let rest = &self.text[self.at..];
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        self.at += digits;

        std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
    }

    fn kinds(&mut self, depth: usize) -> Option<Kinds> {
        let mut found = Kinds::default();

        while let Some(letter) = self.peek().filter(|byte| !b",;)".contains(byte)) {
            self.at += 1;

            match letter {
                b'l' => {
                    if depth == DEEPEST || !self.take(b'(') {
                        return None;
                    }

                    found.lists.push(self.kinds(depth + 1)?);

                    if !self.take(b')') {
                        return None;
                    }
                }
                b'"' => {
                    let length = self.number()?;

                    if !self.take(b':') {
                        return None;
                    }

                    let choice = self.text.get(self.at..self.at.checked_add(length)?)?;
                    found.choices.push(choice.to_vec());
                    self.at += length;
                }
                b't' if self.peek().is_some_and(|byte| byte.is_ascii_digit()) => {
                    found.records.push(self.number()?);
                }
                _ => found.kinds |= kind_of(letter)?,
            }
        }

        Some(found)
    }

    fn record(&mut self, vm: &mut Vm) -> Option<Record> {
        let mut fields = Vec::new();

        loop {
            let name = self.until(b':')?;
            let name = vm.interned(std::str::from_utf8(name).ok()?);
            let kinds = self.kinds(0)?;
            fields.push(Field { name, kinds });

            if !self.take(b',') {
                return Some(Record { fields });
            }
        }
    }

    fn shape(&mut self, vm: &mut Vm) -> Option<Shape> {
        let mut records = Vec::new();
        let has_root = self.take(b'=');

        let root = if has_root {
            records.push(Record { fields: Vec::new() });
            self.kinds(0)?
        } else {
            records.push(self.record(vm)?);

            Kinds {
                records: vec![0],
                ..Kinds::default()
            }
        };

        while self.take(b';') {
            records.push(self.record(vm)?);
        }

        let is_whole = self.at == self.text.len();
        let is_known = root.names_only(records.len())
            && records
                .iter()
                .flat_map(|record| &record.fields)
                .all(|field| field.kinds.names_only(records.len()));
        let can_repeat = records.iter().enumerate().any(|(index, record)| {
            record
                .fields
                .iter()
                .any(|field| field.kinds.leads_back_to(index))
        });

        (is_whole && is_known).then_some(Shape {
            root,
            records,
            can_repeat,
        })
    }
}

impl Kinds {
    fn names_only(&self, records: usize) -> bool {
        self.records.iter().all(|index| *index < records)
            && self.lists.iter().all(|item| item.names_only(records))
    }

    fn leads_back_to(&self, record: usize) -> bool {
        self.records.iter().any(|index| *index <= record)
            || self.lists.iter().any(|item| item.leads_back_to(record))
    }

    fn descriptions(&self) -> impl Iterator<Item = Described<'_>> {
        let records = self.records.iter().map(|index| Described::Record(*index));

        records.chain(self.lists.iter().map(Described::List))
    }

    /// Whether a value fits without a look at what is inside it.
    fn takes(&self, value: &Value) -> bool {
        self.kinds & (ANYTHING | kinds_of(value)) != 0
            || (self.kinds & NOTHING != 0 && is_null(value))
            || value
                .str_bytes()
                .is_some_and(|bytes| self.choices.iter().any(|choice| choice.as_slice() == bytes))
    }

    fn words(&self) -> String {
        let kinds = KIND_WORDS
            .iter()
            .filter(|(kind, _)| *kind != NOTHING && self.kinds & kind != 0)
            .map(|(_, word)| (*word).to_owned());
        let table =
            (!self.records.is_empty() && self.kinds & TABLE == 0).then(|| "a table".to_owned());
        let list = (!self.lists.is_empty()).then(|| "a list".to_owned());
        let choices = self.choices.iter().map(|choice| quoted(choice));
        let mut words: Vec<String> = kinds.chain(table).chain(list).chain(choices).collect();

        match words.pop() {
            Some(last) if words.is_empty() => last,
            Some(last) => format!("{} or {last}", words.join(", ")),
            None => "nil".to_owned(),
        }
    }

    fn problem(&self, value: &Value) -> String {
        if value.is_nil() {
            return "is missing".to_owned();
        }

        let found = match value.str_bytes() {
            Some(bytes) if !self.choices.is_empty() => quoted(bytes),
            _ => word_for(value).to_owned(),
        };

        format!("is {found}, not {}", self.words())
    }
}

fn quoted(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);

    if text.chars().count() <= LONGEST_QUOTE {
        return format!("\"{text}\"");
    }

    let start: String = text.chars().take(LONGEST_QUOTE).collect();
    format!("\"{start}...\"")
}

fn is_null(value: &Value) -> bool {
    matches!(value.kind(), Kind::LightUserdata(0))
}

fn word_for(value: &Value) -> &'static str {
    if is_null(value) {
        return "null";
    }

    let kinds = kinds_of(value);
    let is_exact = |kind: u16| kind != NUMBER && kinds & kind != 0;

    KIND_WORDS
        .iter()
        .find(|(kind, _)| is_exact(*kind))
        .map_or("a coroutine", |(_, word)| *word)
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

fn reader(shape: Rc<Shape>) -> Value {
    Value::native("read", move |vm, arguments| {
        let value = arguments.into_iter().next().unwrap_or(Value::Nil);

        Ok(match vm.explain(&value, &shape)? {
            Some(problem) => vec![Value::Nil, Value::str(&problem)],
            None => vec![value],
        })
    })
}

impl Vm {
    fn read_shape(&mut self, text: &Value) -> Result<Read, Error> {
        let address = text.identity();

        if let Some((_, known)) = self.shapes.0.get(&address) {
            return Ok(known.clone());
        }

        let bytes = text.str_bytes().ok_or_else(malformed)?;

        let (is_reader, bytes) = match bytes {
            [b'>', shape @ ..] => (true, shape),
            _ => (false, bytes),
        };

        let shape = Reader { text: bytes, at: 0 }
            .shape(self)
            .ok_or_else(malformed)?;
        let shape = Rc::new(shape);

        let read = if is_reader {
            Read::Reader(reader(shape))
        } else {
            Read::Shape(shape)
        };

        self.shapes.0.insert(address, (text.clone(), read.clone()));

        Ok(read)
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

    /// The number of items, or nothing for a table with other keys only.
    fn items_in(&mut self, table: &TableRef) -> Result<Option<i64>, Error> {
        let length = self.length(&Value::Table(table.clone()))?.int();
        let is_empty = || matches!(table.borrow().next(&Value::Nil), Ok(None));

        Ok(length.filter(|length| *length > 0 || is_empty()))
    }

    /// `value is Reply`: whether `value` has every field and item that the type in `text`
    /// describes. `Reply(value)`: the function that says what is wrong with it.
    pub(crate) fn fits(&mut self, value: Value, text: &Value) -> Result<Value, Error> {
        if let Some([b'=', letter]) = text.str_bytes() {
            let kind = kind_of(*letter).ok_or_else(malformed)?;
            return Ok(Value::Bool(kind & (ANYTHING | kinds_of(&value)) != 0));
        }

        match self.read_shape(text)? {
            Read::Reader(reader) => Ok(reader),
            Read::Shape(shape) => {
                let mut check = Check::default();
                let misfit = self.misfit(&mut check, &shape, value, &shape.root, 0, 0)?;
                Ok(Value::Bool(misfit.is_none()))
            }
        }
    }

    /// What is wrong with a value, such as `users[3].name is a number, not a string`.
    fn explain(&mut self, value: &Value, shape: &Shape) -> Result<Option<String>, Error> {
        let mut check = Check {
            explains: true,
            ..Check::default()
        };

        let misfit = self.misfit(&mut check, shape, value.clone(), &shape.root, 0, 0)?;

        Ok(misfit.map(|misfit| format!("{} {}", check.path(misfit.at), misfit.problem)))
    }

    /// The first part of `value` that doesn't fit. Reads no field that the shape doesn't name, so a
    /// lazy table stays lazy.
    fn misfit(
        &mut self,
        check: &mut Check,
        shape: &Shape,
        value: Value,
        kinds: &Kinds,
        at: usize,
        depth: usize,
    ) -> Result<Option<Misfit>, Error> {
        let mut open = vec![(value, kinds, at)];

        while let Some((value, kinds, at)) = open.pop() {
            if kinds.takes(&value) {
                continue;
            }

            let mut described = kinds.descriptions();

            let (Some(table), Some(first)) = (value.table(), described.next()) else {
                return Ok(Some(check.misfit(at, || kinds.problem(&value))));
            };

            if described.next().is_none() {
                let from = open.len();

                if let Some(found) = self.inside(check, shape, &table, first, at, &mut open)? {
                    return Ok(Some(found));
                }

                open[from..].reverse();
                continue;
            }

            if depth == DEEPEST {
                return Err(Error::message("this value goes too deep to be checked"));
            }

            let mut fits_one = false;

            for one in kinds.descriptions() {
                let seen = check.order.len();
                let mut inner = Vec::new();
                let mut found = self.inside(check, shape, &table, one, at, &mut inner)?;

                for (value, kinds, at) in inner {
                    if found.is_none() {
                        found = self.misfit(check, shape, value, kinds, at, depth + 1)?;
                    }
                }

                if found.is_none() {
                    fits_one = true;
                    break;
                }

                check.forget_since(seen);
            }

            if !fits_one {
                return Ok(Some(check.misfit(at, || {
                    "is a table that fits none of its types".to_owned()
                })));
            }
        }

        Ok(None)
    }

    /// Checks the fields or items of a table, and leaves the tables among them in `open`.
    fn inside<'s>(
        &mut self,
        check: &mut Check,
        shape: &'s Shape,
        table: &TableRef,
        described: Described<'s>,
        at: usize,
        open: &mut Vec<(Value, &'s Kinds, usize)>,
    ) -> Result<Option<Misfit>, Error> {
        if shape.can_repeat {
            let value = Value::Table(table.clone());

            let which = match described {
                Described::Record(index) => index,
                Described::List(item) => std::ptr::from_ref(item) as usize,
            };

            let key = (value.identity(), which);

            if check.seen.insert(key, value).is_some() {
                return Ok(None);
            }

            check.order.push(key);
        }

        match described {
            Described::Record(index) => {
                for field in &shape.records[index].fields {
                    if field.kinds.kinds & ANYTHING != 0 {
                        continue;
                    }

                    let found = self.field_of(table, &field.name)?;
                    let step = || Step::Field(field.name.clone());

                    if let Some(misfit) = part(check, found, &field.kinds, at, step, open)? {
                        return Ok(Some(misfit));
                    }
                }
            }
            Described::List(item) => {
                let Some(length) = self.items_in(table)? else {
                    return Ok(Some(
                        check.misfit(at, || "is a table, not a list".to_owned()),
                    ));
                };

                for index in 1..=length {
                    let found = self.field_of(table, &Value::Int(index))?;
                    let step = || Step::Item(index);

                    if let Some(misfit) = part(check, found, item, at, step, open)? {
                        return Ok(Some(misfit));
                    }
                }
            }
        }

        Ok(None)
    }
}

/// Checks one field or item, which waits in `open` when there is more to see inside it.
fn part<'s>(
    check: &mut Check,
    value: Value,
    kinds: &'s Kinds,
    from: usize,
    step: impl Fn() -> Step,
    open: &mut Vec<(Value, &'s Kinds, usize)>,
) -> Result<Option<Misfit>, Error> {
    check.checked += 1;

    if check.checked > MOST_CHECKS {
        return Err(Error::message("this value is too big to be checked"));
    }

    if kinds.takes(&value) {
        return Ok(None);
    }

    if value.table().is_none() || kinds.descriptions().next().is_none() {
        let at = check.step(from, step);
        return Ok(Some(check.misfit(at, || kinds.problem(&value))));
    }

    let at = check.step(from, step);
    open.push((value, kinds, at));

    Ok(None)
}

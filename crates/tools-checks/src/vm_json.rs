use astral_pluto_vm::{Error, Kind, TableRef, Value, Vm};

use crate::vm_runner::{argument, bytes_of, library};

const NULL: usize = 0xF01D;
const MAX_DEPTH: usize = 100;

fn escape(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'"');

    for byte in bytes {
        match byte {
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'"' => out.extend_from_slice(b"\\\""),
            0..=0x1F => out.extend_from_slice(format!("\\u{byte:04X}").as_bytes()),
            other => out.push(*other),
        }
    }

    out.push(b'"');
}

fn float_text(number: f64) -> String {
    if number.fract() == 0.0 {
        return format!("{}.0", number as i64);
    }

    let mut text = format!("{number:.6}");

    while text.ends_with('0') {
        text.pop();
    }

    if text.ends_with('.') {
        text.push('0');
    }

    text
}

fn sequence_end(table: &TableRef) -> Result<Option<i64>, Error> {
    let table = table.borrow();
    let mut key = Value::Nil;
    let mut end = 1;

    while let Some((next, _)) = table.next(&key).map_err(Error::message)? {
        if !matches!(next.kind(), Kind::Int(index) if index > 0) {
            return Ok(None);
        }

        end += 1;
        key = next;
    }

    Ok(Some(end))
}

fn sequence(table: &TableRef) -> Result<Option<Vec<Value>>, Error> {
    let Some(end) = sequence_end(table)? else {
        return Ok(None);
    };

    let mut items = Vec::new();

    for index in 1..end {
        let item = table.borrow().get(&Value::Int(index));

        if item.is_nil() {
            return Ok(None);
        }

        items.push(item);
    }

    Ok(Some(items))
}

fn pairs(table: &TableRef) -> Result<Vec<(Value, Value)>, Error> {
    let order = table.borrow().get_str("__order");
    let mut pairs = Vec::new();

    if let Some(order) = order.table() {
        let order = order.borrow();
        let mut key = Value::Nil;

        while let Some((next, name)) = order.next(&key).map_err(Error::message)? {
            let item = table.borrow().get(&name);

            if !item.is_nil() {
                pairs.push((name, item));
            }

            key = next;
        }

        return Ok(pairs);
    }

    let borrowed = table.borrow();
    let mut key = Value::Nil;

    while let Some((next, item)) = borrowed.next(&key).map_err(Error::message)? {
        pairs.push((next.clone(), item));
        key = next;
    }

    Ok(pairs)
}

fn encode_table(out: &mut Vec<u8>, table: &TableRef, depth: usize) -> Result<(), Error> {
    if let Some(items) = sequence(table)? {
        out.push(b'[');

        for (position, item) in items.iter().enumerate() {
            if position > 0 {
                out.push(b',');
            }

            encode_value(out, item, depth + 1)?;
        }

        out.push(b']');
        return Ok(());
    }

    out.push(b'{');

    for (position, (key, item)) in pairs(table)?.iter().enumerate() {
        if position > 0 {
            out.push(b',');
        }

        encode_value(out, key, depth + 1)?;
        out.push(b':');
        encode_value(out, item, depth + 1)?;
    }

    out.push(b'}');
    Ok(())
}

fn encode_value(out: &mut Vec<u8>, value: &Value, depth: usize) -> Result<(), Error> {
    if depth > MAX_DEPTH * 2 {
        return Err(Error::message("json: nesting too deep"));
    }

    match value.kind() {
        Kind::Bool(flag) => out.extend_from_slice(if flag { b"true" } else { b"false" }),
        Kind::Int(number) => out.extend_from_slice(number.to_string().as_bytes()),
        Kind::Float(number) if number.is_finite() => {
            out.extend_from_slice(float_text(number).as_bytes());
        }
        Kind::Float(number) => {
            return Err(Error::message(format!(
                "{number:.6} has no JSON representation"
            )));
        }
        Kind::Str(_) => escape(out, &bytes_of(value)),
        Kind::LightUserdata(NULL) => out.extend_from_slice(b"null"),
        Kind::Table(table) => encode_table(out, &table, depth)?,
        _ => {
            return Err(Error::message(format!(
                "bad argument #1 to 'encode' (JSON-castable type expected, got {})",
                value.type_name()
            )));
        }
    }

    Ok(())
}

struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
    with_null: bool,
    with_order: bool,
}

impl Reader<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self
            .bytes
            .get(self.position)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.position += 1;
        }

        self.bytes.get(self.position).copied()
    }

    fn literal(&mut self, word: &[u8]) -> Option<()> {
        self.bytes[self.position..]
            .starts_with(word)
            .then(|| self.position += word.len())
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.bytes.get(self.position..self.position + 4)?;
        self.position += 4;
        u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
    }

    fn escaped(&mut self, out: &mut Vec<u8>) -> Option<()> {
        let escape = *self.bytes.get(self.position)?;
        self.position += 1;

        match escape {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'u' => {
                let mut code = self.hex()?;

                if (0xD800..0xDC00).contains(&code)
                    && self.bytes[self.position..].starts_with(b"\\u")
                {
                    self.position += 2;
                    let low = self.hex()?;
                    code = 0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
                }

                let character = char::from_u32(code).unwrap_or('\u{FFFD}');
                let mut buffer = [0; 4];
                out.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            }
            other => out.push(other),
        }

        Some(())
    }

    fn string(&mut self) -> Option<Vec<u8>> {
        self.position += 1;
        let mut out = Vec::new();

        loop {
            let byte = *self.bytes.get(self.position)?;
            self.position += 1;

            match byte {
                b'"' => return Some(out),
                b'\\' => self.escaped(&mut out)?,
                other => out.push(other),
            }
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.position;

        while self
            .bytes
            .get(self.position)
            .is_some_and(|byte| b"+-0123456789.eE".contains(byte))
        {
            self.position += 1;
        }

        let text = std::str::from_utf8(&self.bytes[start..self.position]).ok()?;

        if !text.contains(['.', 'e', 'E'])
            && let Ok(number) = text.parse::<i64>()
        {
            return Some(Value::Int(number));
        }

        text.parse::<f64>().ok().map(Value::Float)
    }

    fn object(&mut self, vm: &mut Vm, depth: usize) -> Option<Value> {
        self.position += 1;
        let table = vm.new_table();
        let order = self.with_order.then(|| vm.new_table());

        if let Some(order) = &order {
            table
                .borrow_mut()
                .set_str("__order", Value::Table(order.clone()));
        }

        if self.peek()? == b'}' {
            self.position += 1;
            return Some(Value::Table(table));
        }

        let mut count = 0;

        loop {
            if self.peek()? != b'"' {
                return None;
            }

            let key = Value::bytes(&self.string()?);

            if self.peek()? != b':' {
                return None;
            }

            self.position += 1;
            let item = self.value(vm, depth + 1)?;

            if !item.is_nil() {
                table.borrow_mut().set(key.clone(), item).ok()?;
            }

            if let Some(order) = &order {
                count += 1;
                order.borrow_mut().set(Value::Int(count), key).ok()?;
            }

            match self.peek()? {
                b',' => self.position += 1,
                b'}' => {
                    self.position += 1;
                    return Some(Value::Table(table));
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self, vm: &mut Vm, depth: usize) -> Option<Value> {
        self.position += 1;
        let table = vm.new_table();

        if self.peek()? == b']' {
            self.position += 1;
            return Some(Value::Table(table));
        }

        let mut index = 0;

        loop {
            let item = self.value(vm, depth + 1)?;
            index += 1;

            if !item.is_nil() {
                table.borrow_mut().set(Value::Int(index), item).ok()?;
            }

            match self.peek()? {
                b',' => self.position += 1,
                b']' => {
                    self.position += 1;
                    return Some(Value::Table(table));
                }
                _ => return None,
            }
        }
    }

    fn value(&mut self, vm: &mut Vm, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }

        match self.peek()? {
            b'{' => self.object(vm, depth),
            b'[' => self.array(vm, depth),
            b'"' => self.string().map(|bytes| Value::bytes(&bytes)),
            b't' => self.literal(b"true").map(|()| Value::Bool(true)),
            b'f' => self.literal(b"false").map(|()| Value::Bool(false)),
            b'n' => self.literal(b"null").map(|()| {
                if self.with_null {
                    Value::LightUserdata(NULL)
                } else {
                    Value::Nil
                }
            }),
            _ => self.number(),
        }
    }
}

pub fn to_json(value: &Value) -> Result<serde_json::Value, Error> {
    if value.is_nil() {
        return Ok(serde_json::Value::Null);
    }

    let mut out = Vec::new();
    encode_value(&mut out, value, 0)?;
    serde_json::from_slice(&out).map_err(|error| Error::message(error.to_string()))
}

pub fn from_json(vm: &mut Vm, value: &serde_json::Value) -> Value {
    let text = value.to_string();

    let mut reader = Reader {
        bytes: text.as_bytes(),
        position: 0,
        with_null: false,
        with_order: false,
    };

    reader.value(vm, 0).unwrap_or(Value::Nil)
}

#[expect(clippy::needless_pass_by_value)]
fn encode(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let mut out = Vec::new();
    encode_value(&mut out, &argument(&arguments, 0), 0)?;
    Ok(vec![Value::bytes(&out)])
}

#[expect(clippy::needless_pass_by_value)]
fn decode(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let bytes = bytes_of(&argument(&arguments, 0));
    let flags = arguments.get(1).and_then(Value::to_integer).unwrap_or(0);

    let mut reader = Reader {
        bytes: &bytes,
        position: 0,
        with_null: flags & 1 != 0,
        with_order: flags & 2 != 0,
    };

    let value = reader.value(vm, 0);
    let finished = reader.peek().is_none();

    match value {
        Some(value) if finished => Ok(vec![value]),
        _ => Err(Error::message("json: invalid input")),
    }
}

pub fn library_value(vm: &mut Vm) -> Value {
    let table = library(
        vm,
        vec![
            ("encode", Value::native("encode", encode)),
            ("decode", Value::native("decode", decode)),
        ],
    );

    {
        let mut borrowed = table.borrow_mut();
        borrowed.set_str("null", Value::LightUserdata(NULL));
        borrowed.set_str("withnull", Value::Int(1));
        borrowed.set_str("withorder", Value::Int(2));
    }

    Value::Table(table)
}

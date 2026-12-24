use crate::base::{
    argument, bad_argument, check_bytes, check_integer, clamped_size, optional_integer,
};

use crate::stringlib::SCANNED_BYTES_PER_STEP;
use crate::value::Value;
use crate::vm::{Error, Vm};

const MAX_CODE_POINT: i64 = 0x7FFF_FFFF;
const CHAR_PATTERN: &[u8] = b"[\x00-\x7F\xC2-\xFD][\x80-\xBF]*";
const CONTINUATION_MASK: u8 = 0xC0;
const CONTINUATION: u8 = 0x80;

fn encode(code: u32, out: &mut Vec<u8>) {
    match char::from_u32(code) {
        Some(character) => {
            let mut buffer = [0; 4];
            out.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
        }
        None => encode_extended(code, out),
    }
}

fn encode_extended(code: u32, out: &mut Vec<u8>) {
    let mut tail = Vec::new();
    let mut rest = code;
    let mut limit = 0x3F;

    while rest > limit {
        tail.push(CONTINUATION | (rest & 0x3F) as u8);
        rest >>= 6;
        limit >>= 1;
    }

    let lead = ((!limit << 1) as u8) | rest as u8;
    out.push(lead);
    out.extend(tail.iter().rev());
}

fn decode(bytes: &[u8], at: usize, strict: bool) -> Option<(u32, usize)> {
    let first = *bytes.get(at)?;

    if first < CONTINUATION {
        return Some((u32::from(first), 1));
    }

    let length = match first {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        0xF8..=0xFB => 5,
        0xFC..=0xFD => 6,
        _ => return None,
    };

    let mut code = u32::from(first) & (0x7F >> length);

    for offset in 1..length {
        let byte = *bytes.get(at + offset)?;

        if byte & CONTINUATION_MASK != CONTINUATION {
            return None;
        }

        code = (code << 6) | u32::from(byte & 0x3F);
    }

    let overlong = match length {
        2 => code < 0x80,
        3 => code < 0x800,
        4 => code < 0x1_0000,
        _ => false,
    };

    let invalid = strict && (code > 0x10_FFFF || (0xD800..=0xDFFF).contains(&code));

    (!overlong && !invalid).then_some((code, length))
}

fn position(relative: i64, length: usize) -> i64 {
    if relative >= 0 {
        relative
    } else if relative.unsigned_abs() > length as u64 {
        0
    } else {
        length as i64 + relative + 1
    }
}

fn lax(arguments: &[Value], index: usize) -> bool {
    argument(arguments, index).truthy()
}

fn char(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    vm.charge(arguments.len())?;
    let mut out = Vec::new();

    for index in 0..arguments.len() {
        let code = check_integer(&arguments, index, "char")?;

        if !(0..=MAX_CODE_POINT).contains(&code) {
            return Err(bad_argument(index, "char", "value out of range"));
        }

        encode(code as u32, &mut out);
    }

    Ok(vec![Value::bytes(&out)])
}

fn len(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "len")?;
    let start = position(optional_integer(&arguments, 1, "len", 1)?, text.len());
    let end = position(optional_integer(&arguments, 2, "len", -1)?, text.len());
    let strict = !lax(&arguments, 3);

    if start < 1 || start > text.len() as i64 + 1 {
        return Err(bad_argument(1, "len", "initial position out of bounds"));
    }

    if end > text.len() as i64 {
        return Err(bad_argument(2, "len", "final position out of bounds"));
    }

    vm.charge(clamped_size(end - start) / SCANNED_BYTES_PER_STEP)?;
    let mut at = start as usize - 1;
    let mut count = 0;

    while (at as i64) < end {
        match decode(&text, at, strict) {
            Some((_, width)) => at += width,
            None => return Ok(vec![Value::Nil, Value::Int(at as i64 + 1)]),
        }

        count += 1;
    }

    Ok(vec![Value::Int(count)])
}

fn codepoint(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "codepoint")?;
    let start = position(optional_integer(&arguments, 1, "codepoint", 1)?, text.len());
    let end = position(
        optional_integer(&arguments, 2, "codepoint", start)?,
        text.len(),
    );
    let strict = !lax(&arguments, 3);

    if start < 1 {
        return Err(bad_argument(1, "codepoint", "out of bounds"));
    }

    if end > text.len() as i64 {
        return Err(bad_argument(2, "codepoint", "out of bounds"));
    }

    vm.charge(clamped_size(end - start))?;
    vm.reserve(clamped_size(end - start) * size_of::<Value>())?;
    let mut codes = Vec::new();
    let mut at = start as usize - 1;

    while (at as i64) < end {
        let Some((code, width)) = decode(&text, at, strict) else {
            return Err(Error::message("invalid UTF-8 code"));
        };

        codes.push(Value::Int(i64::from(code)));
        at += width;
    }

    Ok(codes)
}

fn continuation(text: &[u8], at: usize) -> bool {
    text.get(at)
        .is_some_and(|byte| byte & CONTINUATION_MASK == CONTINUATION)
}

/// Where the character at `at` starts and ends, counted from 1.
fn character_bounds(text: &[u8], at: usize) -> Result<Vec<Value>, Error> {
    if continuation(text, at) {
        return Err(Error::message("initial position is a continuation byte"));
    }

    let is_long = text.get(at).is_some_and(|byte| *byte >= CONTINUATION);
    let mut last = at;

    while is_long && continuation(text, last + 1) {
        last += 1;
    }

    Ok(vec![Value::Int(at as i64 + 1), Value::Int(last as i64 + 1)])
}

fn offset(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "offset")?;
    let mut wanted = check_integer(&arguments, 1, "offset")?;

    let default = if wanted >= 0 {
        1
    } else {
        text.len() as i64 + 1
    };

    let start = position(
        optional_integer(&arguments, 2, "offset", default)?,
        text.len(),
    );

    if start < 1 || start > text.len() as i64 + 1 {
        return Err(bad_argument(2, "offset", "position out of bounds"));
    }

    let mut at = start as usize - 1;

    if wanted == 0 {
        while at > 0 && continuation(&text, at) {
            at -= 1;
        }

        return character_bounds(&text, at);
    }

    if continuation(&text, at) {
        return Err(Error::message("initial position is a continuation byte"));
    }

    let skipped = clamped_size(wanted.saturating_abs()).min(text.len());
    vm.charge(skipped / SCANNED_BYTES_PER_STEP)?;

    if wanted < 0 {
        while wanted < 0 && at > 0 {
            at -= 1;

            while at > 0 && continuation(&text, at) {
                at -= 1;
            }

            wanted += 1;
        }
    } else {
        wanted -= 1;

        while wanted > 0 && at < text.len() {
            at += 1;

            while continuation(&text, at) {
                at += 1;
            }

            wanted -= 1;
        }
    }

    if wanted == 0 {
        character_bounds(&text, at)
    } else {
        Ok(vec![Value::Nil])
    }
}

fn codes_step(arguments: &[Value], strict: bool) -> Result<Vec<Value>, Error> {
    let text = check_bytes(arguments, 0, "codes")?;
    let mut at = clamped_size(check_integer(arguments, 1, "codes")?);

    if at > 0 {
        at -= 1;
        at += 1;

        while continuation(&text, at) {
            at += 1;
        }
    }

    if at >= text.len() {
        return Ok(vec![Value::Nil]);
    }

    match decode(&text, at, strict) {
        Some((code, width)) if !continuation(&text, at + width) => {
            Ok(vec![Value::Int(at as i64 + 1), Value::Int(i64::from(code))])
        }
        _ => Err(Error::message("invalid UTF-8 code")),
    }
}

fn codes(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "codes")?;
    let strict = !lax(&arguments, 1);

    if continuation(&text, 0) {
        return Err(bad_argument(0, "codes", "invalid UTF-8 code"));
    }

    let step = Value::native("codes iterator", move |_: &mut Vm, arguments| {
        codes_step(&arguments, strict)
    });

    Ok(vec![step, Value::Str(text), Value::Int(0)])
}

fn to16(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "to16")?;
    vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
    vm.reserve(text.len() * 2)?;
    let units: Vec<u8> = String::from_utf8_lossy(&text)
        .encode_utf16()
        .flat_map(u16::to_ne_bytes)
        .collect();
    Ok(vec![Value::bytes(&units)])
}

fn from16(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let bytes = check_bytes(&arguments, 0, "from16")?;
    vm.charge(bytes.len() / SCANNED_BYTES_PER_STEP)?;
    vm.reserve(bytes.len() * 2)?;
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair))
        .collect();
    Ok(vec![Value::str(&String::from_utf16_lossy(&units))])
}

pub fn install(vm: &mut Vm) {
    let library = vm.new_table();

    {
        let mut table = library.borrow_mut();
        table.set_str("char", Value::native("char", char));
        table.set_str("len", Value::native("len", len));
        table.set_str("codepoint", Value::native("codepoint", codepoint));
        table.set_str("offset", Value::native("offset", offset));
        table.set_str("codes", Value::native("codes", codes));
        table.set_str("to16", Value::native("to16", to16));
        table.set_str("from16", Value::native("from16", from16));
        table.set_str("charpattern", Value::bytes(CHAR_PATTERN));
    }

    vm.set_global("utf8", Value::Table(library));
}

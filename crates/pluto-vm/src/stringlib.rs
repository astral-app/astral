use crate::marks;
use crate::text::Str;
use crate::value::Kind;

use crate::base::{
    argument, bad_argument, check_bytes, check_integer, clamped_size, expected, optional_integer,
};

use crate::pattern::{Capture, Matcher, has_specials};
use crate::value::{FALLBACK, Value, format_float, format_g, number_text, quote};
use crate::vm::{Error, Vm};

/// How far a function that looks at every byte gets in one step.
pub(crate) const SCANNED_BYTES_PER_STEP: usize = 8;

const FORMAT_STEPS: usize = 8;

pub(crate) fn start_index(position: i64, length: usize) -> usize {
    let length = length as i64;

    if position > 0 {
        clamped_size(position)
    } else if position == 0 || position < -length {
        1
    } else {
        (length + position + 1) as usize
    }
}

fn end_index(position: i64, length: usize) -> usize {
    let length_signed = length as i64;

    if position > length_signed {
        length
    } else if position >= 0 {
        position as usize
    } else if position < -length_signed {
        0
    } else {
        (length_signed + position + 1) as usize
    }
}

fn sub(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "sub")?;
    let start = start_index(optional_integer(&arguments, 1, "sub", 1)?, text.len());
    let end = end_index(optional_integer(&arguments, 2, "sub", -1)?, text.len());
    vm.charge_bytes(end.saturating_sub(start))?;
    Ok(vec![if start > end {
        Value::str("")
    } else {
        Value::bytes(&text[start - 1..end])
    }])
}

fn quick_text(vm: &Vm, base: usize, count: usize, index: usize) -> Option<Str> {
    match (vm.quick_argument(base, count, index))
        .as_ref()
        .map(|value| value.kind())
    {
        Some(Kind::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

fn quick_integer(vm: &Vm, base: usize, count: usize, index: usize, default: i64) -> Option<i64> {
    match (vm.quick_argument(base, count, index))
        .as_ref()
        .map(|value| value.kind())
    {
        None | Some(Kind::Nil) => Some(default),
        Some(Kind::Int(int)) => Some(int),
        _ => None,
    }
}

fn sub_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let (Some(text), Some(first), Some(last)) = (
        quick_text(vm, base, count, 0),
        quick_integer(vm, base, count, 1, 1),
        quick_integer(vm, base, count, 2, -1),
    ) else {
        return Ok(FALLBACK);
    };

    let start = start_index(first, text.len());
    let end = end_index(last, text.len());
    vm.charge_bytes(end.saturating_sub(start))?;

    let piece = if start > end {
        Value::str("")
    } else if start == 1 && end == text.len() {
        Value::Str(text)
    } else {
        Value::bytes(&text[start - 1..end])
    };

    vm.quick_put(base, piece)?;
    Ok(1)
}

fn len_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let Some(Kind::Str(text)) = (vm.quick_argument(base, count, 0))
        .as_ref()
        .map(|value| value.kind())
    else {
        return Ok(FALLBACK);
    };

    let length = text.len() as i64;
    vm.quick_put(base, Value::Int(length))?;
    Ok(1)
}

fn rep_quick(vm: &mut Vm, base: usize, count: usize) -> Result<usize, Error> {
    let (Some(text), Some(times)) = (
        quick_text(vm, base, count, 0),
        vm.quick_argument(base, count, 1)
            .and_then(|value| match value.kind() {
                Kind::Int(int) => Some(int),
                _ => None,
            }),
    ) else {
        return Ok(FALLBACK);
    };

    if count > 2 || times < 0 || text.len() as u128 * times as u128 > 1 << 20 {
        return Ok(FALLBACK);
    }

    let piece = text.len();

    if vm.charge_result(piece * times as usize).is_err() {
        return Ok(FALLBACK);
    }

    let joined = Str::filled_with(piece * times as usize, |buffer| {
        for (slot, byte) in buffer.iter_mut().zip(text.iter().cycle()) {
            slot.write(*byte);
        }
    });
    vm.quick_put(base, Value::Str(joined))?;
    Ok(1)
}

fn byte(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "byte")?;
    let first = optional_integer(&arguments, 1, "byte", 1)?;
    let start = start_index(first, text.len());
    let end = end_index(optional_integer(&arguments, 2, "byte", first)?, text.len());

    if start > end {
        return Ok(Vec::new());
    }

    vm.charge(end - start)?;
    vm.reserve((end - start) * size_of::<Value>())?;
    Ok(text[start - 1..end]
        .iter()
        .map(|byte| Value::Int(i64::from(*byte)))
        .collect())
}

fn char(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let mut bytes = Vec::with_capacity(arguments.len());

    for index in 0..arguments.len() {
        let code = check_integer(&arguments, index, "char")?;

        if !(0..=255).contains(&code) {
            return Err(bad_argument(index, "char", "value out of range"));
        }

        bytes.push(code as u8);
    }

    Ok(vec![Value::bytes(&bytes)])
}

fn rep(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = check_bytes(&arguments, 0, "rep")?;
    let count = check_integer(&arguments, 1, "rep")?;

    let separator = match arguments.get(2).filter(|value| !value.is_nil()) {
        None => None,
        _ => Some(check_bytes(&arguments, 2, "rep")?),
    };

    let separator = separator.as_deref().unwrap_or_default();

    if count <= 0 || (text.is_empty() && separator.is_empty()) {
        return Ok(vec![Value::str("")]);
    }

    let total = (text.len() + separator.len()) as u128 * count as u128;

    if total >= 1 << 31 {
        return Err(Error::message("resulting string too large"));
    }

    vm.charge_result(total as usize)?;
    let mut out = Vec::with_capacity(total as usize);

    for index in 0..count {
        if index > 0 {
            out.extend_from_slice(separator);
        }

        out.extend_from_slice(&text);
    }

    Ok(vec![Value::bytes(&out)])
}

fn map_bytes(name: &'static str, operation: fn(&[u8]) -> Vec<u8>) -> Value {
    Value::native(name, move |vm, arguments| {
        let text = check_bytes(&arguments, 0, name)?;
        vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
        vm.reserve(text.len())?;
        Ok(vec![Value::bytes(&operation(&text))])
    })
}

pub(crate) fn find_plain(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from);
    }

    memchr::memmem::find(haystack.get(from..)?, needle).map(|at| at + from)
}

fn capture_value(source: &[u8], capture: Capture) -> Value {
    match capture {
        Capture::Span(start, end) => Value::bytes(&source[start..end]),
        Capture::Position(position) => Value::Int(position as i64),
    }
}

pub(crate) fn find_or_match(
    vm: &mut Vm,
    arguments: &[Value],
    find: bool,
) -> Result<Vec<Value>, Error> {
    let name = if find { "find" } else { "match" };
    let source = check_bytes(arguments, 0, name)?;
    let pattern = check_bytes(arguments, 1, name)?;
    let init = start_index(optional_integer(arguments, 2, name, 1)?, source.len());

    if init > source.len() + 1 {
        return Ok(vec![Value::Nil]);
    }

    let plain = arguments.get(3).is_some_and(Value::truthy);

    if find && (plain || !has_specials(&pattern)) {
        let found = find_plain(&source, &pattern, init - 1);
        vm.charge_bytes(found.unwrap_or(source.len()) + 1 - init)?;
        return Ok(match found {
            Some(at) => vec![
                Value::Int(at as i64 + 1),
                Value::Int((at + pattern.len()) as i64),
            ],
            None => vec![Value::Nil],
        });
    }

    let anchored = pattern.first() == Some(&b'^');

    let body = if anchored {
        &pattern[1..]
    } else {
        &pattern[..]
    };

    let mut matcher = Matcher::new(&source, body);
    let mut at = init - 1;

    loop {
        if !anchored {
            let Some(next) = matcher.candidate(vm, at)? else {
                return Ok(vec![Value::Nil]);
            };

            at = next;
        }

        matcher.reset();

        if let Some(end) = matcher.do_match(vm, at, 0)? {
            let captures = matcher.captures(at, end, !find)?;
            let mut results = Vec::new();

            if find {
                results.push(Value::Int(at as i64 + 1));
                results.push(Value::Int(end as i64));
            }

            results.extend(
                captures
                    .into_iter()
                    .map(|capture| capture_value(&source, capture)),
            );
            return Ok(results);
        }

        at += 1;

        if anchored || at > source.len() {
            return Ok(vec![Value::Nil]);
        }
    }
}

fn gmatch(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let source = check_bytes(&arguments, 0, "gmatch")?;
    let pattern = check_bytes(&arguments, 1, "gmatch")?;
    let init = start_index(optional_integer(&arguments, 2, "gmatch", 1)?, source.len());
    let state = std::rc::Rc::new(GmatchState {
        source,
        pattern,
        position: std::cell::Cell::new(init - 1),
        last_end: std::cell::Cell::new(usize::MAX),
    });
    let quick_state = state.clone();

    Ok(vec![Value::native_with_quick(
        "gmatch_step",
        move |vm, _| {
            let mut results = Vec::new();
            state.step(vm, |_, value| results.push(value))?;
            Ok(results)
        },
        move |vm, base, _| {
            let mut produced = 0;
            let mut failed: Option<Error> = None;
            quick_state.step(vm, |vm, value| {
                if failed.is_none()
                    && let Err(error) = vm.quick_put(base + produced, value)
                {
                    failed = Some(error);
                }
                produced += 1;
            })?;
            if let Some(error) = failed {
                return Err(error);
            }
            Ok(produced)
        },
    )])
}

struct GmatchState {
    source: Str,
    pattern: Str,
    position: std::cell::Cell<usize>,
    last_end: std::cell::Cell<usize>,
}

impl GmatchState {
    fn step(&self, vm: &mut Vm, mut emit: impl FnMut(&mut Vm, Value)) -> Result<(), Error> {
        let source = &self.source[..];
        let mut matcher = Matcher::new(source, &self.pattern[..]);
        let mut at = self.position.get();

        while at <= source.len() {
            let Some(next) = matcher.candidate(vm, at)? else {
                break;
            };

            at = next;
            matcher.reset();

            if let Some(end) = matcher.do_match(vm, at, 0)?
                && end != self.last_end.get()
            {
                let captures = matcher.captures(at, end, true)?;
                self.position.set(end);
                self.last_end.set(end);

                for capture in captures {
                    emit(vm, capture_value(source, capture));
                }

                return Ok(());
            }

            at += 1;
        }

        self.position.set(source.len() + 1);
        Ok(())
    }
}

fn add_replacement(
    vm: &mut Vm,
    out: &mut Vec<u8>,
    source: &[u8],
    start: usize,
    end: usize,
    captures: &[Capture],
    replacement: &Value,
) -> Result<(), Error> {
    let whole = &source[start..end];
    let first = captures.first().map_or_else(
        || Value::bytes(whole),
        |capture| capture_value(source, *capture),
    );

    let value = match replacement.kind() {
        Kind::Str(template) => {
            vm.charge(template.len() / SCANNED_BYTES_PER_STEP)?;
            let mut index = 0;

            while index < template.len() {
                let byte = template[index];

                if byte == b'%' {
                    index += 1;

                    match template.get(index) {
                        Some(b'0') => out.extend_from_slice(whole),
                        Some(digit @ b'1'..=b'9') => {
                            let capture = usize::from(digit - b'1');

                            if capture == 0 && captures.is_empty() {
                                out.extend_from_slice(whole);
                            } else {
                                let Some(capture) = captures.get(capture) else {
                                    return Err(Error::message(format!(
                                        "invalid capture index %{}",
                                        capture + 1
                                    )));
                                };

                                if let Some(bytes) = capture_value(source, *capture).as_bytes() {
                                    out.extend_from_slice(&bytes);
                                }
                            }
                        }
                        Some(b'%') => out.push(b'%'),
                        _ => {
                            return Err(Error::message("invalid use of '%' in replacement string"));
                        }
                    }
                } else {
                    out.push(byte);
                }

                index += 1;
            }

            return Ok(());
        }
        Kind::Int(_) | Kind::Float(_) => {
            out.extend_from_slice(number_text(replacement).as_bytes());
            return Ok(());
        }
        Kind::Table(_) => vm.index(replacement, &first)?,
        Kind::Lua(_) | Kind::Native(_) => {
            let arguments = if captures.is_empty() {
                vec![Value::bytes(whole)]
            } else {
                captures
                    .iter()
                    .map(|capture| capture_value(source, *capture))
                    .collect()
            };

            vm.call(replacement.clone(), arguments)?
                .into_iter()
                .next()
                .unwrap_or_default()
        }
        _ => {
            return Err(Error::message(
                "bad argument #3 to 'gsub' (string/function/table expected)",
            ));
        }
    };

    match value.kind() {
        Kind::Nil | Kind::Bool(false) => out.extend_from_slice(whole),
        _ => match value.as_bytes() {
            Some(bytes) => {
                marks::add(Str::marks(&bytes));
                crate::origins::add(&bytes);
                out.extend_from_slice(&bytes);
            }
            None => {
                return Err(Error::message(format!(
                    "invalid replacement value (a {})",
                    value.type_name()
                )));
            }
        },
    }

    Ok(())
}

fn gsub(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let source = check_bytes(&arguments, 0, "gsub")?;
    let pattern = check_bytes(&arguments, 1, "gsub")?;
    let replacement = argument(&arguments, 2);

    if !matches!(
        replacement.kind(),
        Kind::Str(_)
            | Kind::Int(_)
            | Kind::Float(_)
            | Kind::Table(_)
            | Kind::Lua(_)
            | Kind::Native(_)
    ) {
        return Err(expected(&arguments, 2, "gsub", "string/function/table"));
    }

    let limit = optional_integer(&arguments, 3, "gsub", i64::MAX)?;
    let anchored = pattern.first() == Some(&b'^');

    let body: &[u8] = if anchored {
        &pattern[1..]
    } else {
        &pattern[..]
    };

    let mut matcher = Matcher::new(&source, body);
    let mut out = Vec::new();
    let mut at = 0;
    let mut copied = 0;
    let mut last_end = None;
    let mut count = 0;

    while count < limit {
        if !anchored {
            let Some(next) = matcher.candidate(vm, at)? else {
                break;
            };

            at = next;
        }

        matcher.reset();
        let result = matcher.do_match(vm, at, 0)?;

        if let Some(end) = result.filter(|end| last_end != Some(*end)) {
            count += 1;

            if count == 1 {
                out.reserve(source.len());
            }

            out.extend_from_slice(&source[copied..at]);
            let captures = matcher.captures(at, end, false)?;
            add_replacement(vm, &mut out, &source, at, end, &captures, &replacement)?;
            vm.reserve(out.len())?;
            at = end;
            copied = end;
            last_end = Some(end);
        } else if at < source.len() {
            at += 1;
        } else {
            break;
        }

        if anchored {
            break;
        }
    }

    if count == 0 && marks::current().is_empty() {
        return Ok(vec![Value::Str(source.clone()), Value::Int(count)]);
    }

    out.extend_from_slice(&source[copied..]);

    Ok(vec![Value::bytes(&out), Value::Int(count)])
}

struct Spec {
    flags: String,
    width: Option<usize>,
    precision: Option<usize>,
}

/// Reads what follows a `%`, and gives the conversion and where it ends.
fn read_spec(template: &[u8], mut index: usize) -> Result<(Spec, u8, usize), Error> {
    let mut flags = String::new();

    while let Some(&flag) = template.get(index).filter(|flag| b"-+ #0".contains(flag)) {
        flags.push(flag as char);
        index += 1;
    }

    let number = |index: &mut usize| {
        let mut found = None;

        while let Some(&digit) = template.get(*index).filter(|digit| digit.is_ascii_digit()) {
            found = Some(found.unwrap_or(0usize) * 10 + usize::from(digit - b'0'));
            *index += 1;
        }

        found
    };

    let width = number(&mut index);
    let mut precision = None;

    if template.get(index) == Some(&b'.') {
        index += 1;
        precision = Some(number(&mut index).unwrap_or(0));
    }

    if width.is_some_and(|width| width > 99) || precision.is_some_and(|precision| precision > 99) {
        return Err(Error::message(
            "invalid conversion (width or precision too long)",
        ));
    }

    let Some(&conversion) = template.get(index) else {
        return Err(Error::message("invalid conversion '%' to 'format'"));
    };

    let spec = Spec {
        flags,
        width,
        precision,
    };

    Ok((spec, conversion, index + 1))
}

/// How many values `string.format` needs for a text, or the error that it raises.
pub fn values_in_format(template: &[u8]) -> Result<usize, String> {
    let mut index = 0;
    let mut values = 0;

    while let Some(offset) = memchr::memchr(b'%', &template[index..]) {
        index += offset + 1;

        if template.get(index) == Some(&b'%') {
            index += 1;
            continue;
        }

        let (_, conversion, end) =
            read_spec(template, index).map_err(|error| crate::vm::display(&error.value()))?;

        if !b"diucxXoaAeEfFgGqsp".contains(&conversion) {
            return Err(format!(
                "invalid conversion '%{}' to 'format'",
                conversion as char
            ));
        }

        values += 1;
        index = end;
    }

    Ok(values)
}

fn pad(text: String, spec: &Spec, numeric: bool) -> String {
    let Some(width) = spec.width else {
        return text;
    };

    let length = text.chars().count();

    if length >= width {
        return text;
    }

    let fill = width - length;

    if spec.flags.contains('-') {
        format!("{text}{}", " ".repeat(fill))
    } else if spec.flags.contains('0') && numeric {
        let (sign, digits) = match text.strip_prefix(['-', '+', ' ']) {
            Some(rest) => (&text[..1], rest),
            None => ("", text.as_str()),
        };

        let (prefix, digits) = match digits
            .strip_prefix("0x")
            .or_else(|| digits.strip_prefix("0X"))
        {
            Some(rest) => (&digits[..2], rest),
            None => ("", digits),
        };

        format!("{sign}{prefix}{}{digits}", "0".repeat(fill))
    } else {
        format!("{}{text}", " ".repeat(fill))
    }
}

fn signed(text: String, negative: bool, flags: &str) -> String {
    if negative {
        format!("-{text}")
    } else if flags.contains('+') {
        format!("+{text}")
    } else if flags.contains(' ') {
        format!(" {text}")
    } else {
        text
    }
}

fn format_exponent(value: f64, precision: usize, upper: bool) -> String {
    let text = format!("{:.*e}", precision, value);
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let sign = if exponent < 0 { '-' } else { '+' };
    let text = format!("{mantissa}e{sign}{:02}", exponent.abs());
    if upper { text.to_uppercase() } else { text }
}

fn format_hex_float(value: f64) -> String {
    if value == 0.0 {
        return "0x0p+0".to_owned();
    }

    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let mantissa = bits & ((1 << 52) - 1);

    let (lead, exponent) = if exponent == 0 {
        (0, -1022)
    } else {
        (1, exponent - 1023)
    };

    let mut digits = format!("{mantissa:013x}");

    while digits.ends_with('0') {
        digits.pop();
    }

    if digits.is_empty() {
        format!("0x{lead}p{exponent:+}")
    } else {
        format!("0x{lead}.{digits}p{exponent:+}")
    }
}

fn format_float_spec(value: f64, conversion: u8, spec: &Spec) -> String {
    if !value.is_finite() {
        let text = if value.is_nan() {
            "nan".to_owned()
        } else {
            "inf".to_owned()
        };

        let text = if conversion.is_ascii_uppercase() {
            text.to_uppercase()
        } else {
            text
        };

        return signed(
            text,
            value.is_sign_negative() && !value.is_nan(),
            &spec.flags,
        );
    }

    let precision = spec.precision.unwrap_or(6);
    let magnitude = value.abs();
    let alternate = spec.flags.contains('#');

    let body = match conversion {
        b'f' | b'F' => {
            let point = if alternate && precision == 0 { "." } else { "" };
            format!("{magnitude:.precision$}{point}")
        }
        b'e' | b'E' => format_exponent(magnitude, precision, conversion == b'E'),
        b'a' | b'A' => {
            let text = format_hex_float(magnitude);

            if conversion == b'A' {
                text.to_uppercase()
            } else {
                text
            }
        }
        _ => {
            let text = format_g(
                magnitude,
                if precision == 0 { 1 } else { precision },
                alternate,
            );

            if conversion == b'G' {
                text.to_uppercase()
            } else {
                text
            }
        }
    };

    signed(
        body,
        value.is_sign_negative() && value != 0.0 || (value == 0.0 && value.is_sign_negative()),
        &spec.flags,
    )
}

fn format(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let template = check_bytes(&arguments, 0, "format")?;
    vm.charge(template.len() / SCANNED_BYTES_PER_STEP)?;
    vm.reserve(template.len())?;
    let mut out: Vec<u8> = Vec::with_capacity(template.len());
    let mut index = 0;
    let mut next = 1;

    while index < template.len() {
        let byte = template[index];
        index += 1;

        if byte != b'%' {
            out.push(byte);
            continue;
        }

        if template.get(index) == Some(&b'%') {
            out.push(b'%');
            index += 1;
            continue;
        }

        let (spec, conversion, end) = read_spec(&template, index)?;
        index = end;

        vm.charge(FORMAT_STEPS)?;

        if next >= arguments.len() && conversion != b'%' {
            return Err(bad_argument(next, "format", "no value"));
        }

        let text = match conversion {
            b'd' | b'i' => {
                let value = check_integer(&arguments, next, "format")?;
                let mut digits = value.unsigned_abs().to_string();

                if let Some(precision) = spec.precision {
                    while digits.len() < precision {
                        digits.insert(0, '0');
                    }
                }

                pad(
                    signed(digits, value < 0, &spec.flags),
                    &spec,
                    spec.precision.is_none(),
                )
            }
            b'u' => pad(
                (check_integer(&arguments, next, "format")? as u64).to_string(),
                &spec,
                true,
            ),
            b'c' => {
                let code = check_integer(&arguments, next, "format")?;
                next += 1;
                let padding = spec.width.unwrap_or(0).saturating_sub(1);
                let before = if spec.flags.contains('-') { 0 } else { padding };
                out.resize(out.len() + before, b' ');
                out.push(code as u8);
                out.resize(out.len() + padding - before, b' ');
                continue;
            }
            b'x' | b'X' | b'o' => {
                let value = check_integer(&arguments, next, "format")? as u64;

                let mut digits = match conversion {
                    b'x' => format!("{value:x}"),
                    b'X' => format!("{value:X}"),
                    _ => format!("{value:o}"),
                };

                if let Some(precision) = spec.precision {
                    while digits.len() < precision {
                        digits.insert(0, '0');
                    }
                }

                if spec.flags.contains('#') && value != 0 {
                    digits = match conversion {
                        b'x' => format!("0x{digits}"),
                        b'X' => format!("0X{digits}"),
                        _ => format!("0{digits}"),
                    };
                }

                pad(digits, &spec, spec.precision.is_none())
            }
            b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => {
                let value = match arguments[next].to_float() {
                    Some(value) => value,
                    None => return Err(expected(&arguments, next, "format", "number")),
                };

                pad(format_float_spec(value, conversion, &spec), &spec, true)
            }
            b'q' => {
                let value = &arguments[next];

                match value.kind() {
                    Kind::Str(text) => {
                        vm.charge(text.len())?;
                        vm.reserve(out.len() + text.len())?;
                        out.extend(quote(&text));
                        next += 1;
                        continue;
                    }
                    Kind::Int(int) if int == i64::MIN => "0x8000000000000000".to_owned(),
                    Kind::Int(int) => int.to_string(),
                    Kind::Float(float) => {
                        if float.is_infinite() {
                            if float > 0.0 {
                                "1e9999".to_owned()
                            } else {
                                "-1e9999".to_owned()
                            }
                        } else if float.is_nan() {
                            "(0/0)".to_owned()
                        } else {
                            format_hex_float(float)
                        }
                    }
                    Kind::Nil | Kind::Bool(_) => crate::vm::display(value),
                    _ => return Err(bad_argument(next, "format", "value has no literal form")),
                }
            }
            b's' => {
                let value = vm.tostring(&arguments[next])?;
                let bytes = value.as_bytes().unwrap_or_else(|| Str::from(&b""[..]));
                marks::add(Str::marks(&bytes));
                let shown = &bytes[..spec.precision.unwrap_or(bytes.len()).min(bytes.len())];
                vm.charge_bytes(shown.len())?;
                vm.reserve(out.len() + shown.len())?;
                let padding = spec.width.unwrap_or(0).saturating_sub(shown.len());
                let before = if spec.flags.contains('-') { 0 } else { padding };
                out.resize(out.len() + before, b' ');
                out.extend_from_slice(shown);
                out.resize(out.len() + padding - before, b' ');
                next += 1;
                continue;
            }
            b'p' => {
                let value = &arguments[next];

                let address = match value.kind() {
                    Kind::Nil | Kind::Bool(_) | Kind::Int(_) | Kind::Float(_) => {
                        "(null)".to_owned()
                    }
                    _ => format!("0x{:x}", value.identity()),
                };

                pad(address, &spec, false)
            }
            other => {
                return Err(Error::message(format!(
                    "invalid conversion '%{}' to 'format'",
                    other as char
                )));
            }
        };

        out.extend_from_slice(text.as_bytes());
        next += 1;
    }

    let _ = format_float;
    Ok(vec![Value::bytes(&out)])
}

fn affix(name: &'static str, suffix: bool) -> Value {
    Value::native(name, move |_, arguments| {
        let text = check_bytes(&arguments, 0, name)?;
        let part = check_bytes(&arguments, 1, name)?;
        Ok(vec![Value::Bool(if suffix {
            text.ends_with(&part)
        } else {
            text.starts_with(&part)
        })])
    })
}

pub fn install(vm: &mut Vm) {
    let library = vm.new_table();
    let entries: Vec<(&'static str, Value)> = vec![
        (
            "len",
            Value::native_with_quick(
                "len",
                |_, arguments| {
                    Ok(vec![Value::Int(
                        check_bytes(&arguments, 0, "len")?.len() as i64
                    )])
                },
                len_quick,
            ),
        ),
        ("sub", Value::native_with_quick("sub", sub, sub_quick)),
        ("byte", Value::native("byte", byte)),
        ("char", Value::native("char", char)),
        ("rep", Value::native_with_quick("rep", rep, rep_quick)),
        (
            "upper",
            map_bytes("upper", |text| text.to_ascii_uppercase()),
        ),
        (
            "lower",
            map_bytes("lower", |text| text.to_ascii_lowercase()),
        ),
        (
            "reverse",
            map_bytes("reverse", |text| text.iter().rev().copied().collect()),
        ),
        (
            "find",
            Value::native("find", |vm, arguments| find_or_match(vm, &arguments, true)),
        ),
        (
            "match",
            Value::native("match", |vm, arguments| {
                find_or_match(vm, &arguments, false)
            }),
        ),
        ("gmatch", Value::native("gmatch", gmatch)),
        ("gsub", Value::native("gsub", gsub)),
        ("format", Value::native("format", format)),
        ("startswith", affix("startswith", false)),
        ("endswith", affix("endswith", true)),
        (
            "contains",
            Value::native("contains", |_, arguments| {
                let text = check_bytes(&arguments, 0, "contains")?;
                let part = check_bytes(&arguments, 1, "contains")?;
                Ok(vec![Value::Bool(find_plain(&text, &part, 0).is_some())])
            }),
        ),
    ];

    {
        let mut table = library.borrow_mut();

        for (name, value) in entries
            .into_iter()
            .chain(crate::packlib::entries())
            .chain(crate::stringextra::entries())
        {
            table.set_str(name, value);
        }
    }

    let meta = vm.new_table();
    meta.borrow_mut()
        .set_str("__index", Value::Table(library.clone()));
    vm.string_meta = Some(meta);
    vm.set_global("string", Value::Table(library));
}

use crate::base::{argument, check_bytes, check_integer, clamped_size, optional_integer};
use crate::stringlib::{SCANNED_BYTES_PER_STEP, find_or_match, find_plain, start_index};
use crate::value::{Kind, Value};
use crate::vm::{Error, Vm};

type Results = Result<Vec<Value>, Error>;

const WHITESPACE: &[u8] = b" \n\r\t\x0b\0";
const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";
const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

struct ByteSet([bool; 256]);

impl ByteSet {
    fn new(bytes: &[u8]) -> ByteSet {
        let mut set = [false; 256];

        for byte in bytes {
            set[usize::from(*byte)] = true;
        }

        ByteSet(set)
    }

    fn has(&self, byte: u8) -> bool {
        self.0[usize::from(byte)]
    }
}

fn every(name: &'static str, test: fn(&u8) -> bool) -> (&'static str, Value) {
    (
        name,
        Value::native(name, move |vm, arguments| {
            let text = check_bytes(&arguments, 0, name)?;
            vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
            Ok(vec![Value::Bool(text.iter().all(test))])
        }),
    )
}

fn strip(name: &'static str, front: bool, back: bool) -> (&'static str, Value) {
    (
        name,
        Value::native(name, move |vm, arguments| {
            let text = check_bytes(&arguments, 0, name)?;

            let unwanted = if argument(&arguments, 1).is_nil() {
                WHITESPACE.to_vec()
            } else {
                check_bytes(&arguments, 1, name)?.to_vec()
            };

            vm.charge((text.len() + unwanted.len()) / SCANNED_BYTES_PER_STEP)?;
            let unwanted = ByteSet::new(&unwanted);
            let wanted = |byte: &u8| !unwanted.has(*byte);
            let mut kept = &text[..];

            if front {
                kept = &kept[kept.iter().position(wanted).unwrap_or(kept.len())..];
            }

            if back {
                kept = &kept[..kept.iter().rposition(wanted).map_or(0, |at| at + 1)];
            }

            Ok(vec![Value::bytes(kept)])
        }),
    )
}

fn span(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "span")?;
    let from = start_index(check_integer(&arguments, 1, "span")?, text.len()) - 1;
    let rest = text.get(from..).unwrap_or_default();
    let wanted = optional_integer(&arguments, 2, "span", rest.len() as i64)?;
    let length = usize::try_from(wanted)
        .unwrap_or(usize::MAX)
        .min(rest.len());
    vm.charge_bytes(length)?;
    Ok(vec![Value::bytes(&rest[..length])])
}

fn partition(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "partition")?;
    let separator = check_bytes(&arguments, 1, "partition")?;
    vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;

    let found = if argument(&arguments, 2).truthy() {
        memchr::memmem::rfind(&text, &separator)
    } else {
        find_plain(&text, &separator, 0)
    };

    Ok(match found {
        Some(at) => vec![
            Value::bytes(&text[..at]),
            Value::bytes(&text[at + separator.len()..]),
        ],
        None => vec![Value::Nil, Value::Nil],
    })
}

fn split(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "split")?;
    let separator = check_bytes(&arguments, 1, "split")?;
    let limit = clamped_size(optional_integer(&arguments, 2, "split", i64::MAX)?.saturating_sub(1));
    vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
    let mut parts: Vec<&[u8]> = Vec::new();
    let mut start = 0;

    if separator.is_empty() {
        parts.extend(text.chunks(1).take(limit));
    } else {
        while parts.len() < limit
            && let Some(at) = find_plain(&text, &separator, start)
        {
            parts.push(&text[start..at]);
            start = at + separator.len();
        }

        parts.push(&text[start..]);
    }

    vm.charge(parts.len())?;
    vm.reserve(parts.len() * size_of::<Value>())?;
    let list = vm.fresh_table(parts.len(), 0);

    for (index, part) in (1..).zip(parts) {
        list.borrow_mut()
            .set(Value::Int(index), Value::bytes(part))
            .map_err(Error::message)?;
        vm.check_memory()?;
    }

    Ok(vec![Value::Table(list)])
}

fn casefold(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let left = check_bytes(&arguments, 0, "casefold")?;
    let right = check_bytes(&arguments, 1, "casefold")?;
    vm.charge(left.len().min(right.len()) / SCANNED_BYTES_PER_STEP)?;
    Ok(vec![Value::Bool(left.eq_ignore_ascii_case(&right))])
}

fn rfind(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "rfind")?;
    let pattern = Value::Str(check_bytes(&arguments, 1, "rfind")?);
    let from = optional_integer(&arguments, 2, "rfind", text.len() as i64 + 1)?;
    let from = start_index(from, text.len()) - 1;
    let subject = Value::Str(text.clone());
    let plain = Value::Bool(argument(&arguments, 3).truthy());

    if from > text.len() {
        return Ok(vec![Value::Nil]);
    }

    for at in (0..from).rev() {
        let position = Value::Int(at as i64 + 1);
        let found = find_or_match(
            vm,
            &[subject.clone(), pattern.clone(), position, plain.clone()],
            true,
        )?;

        if found
            .first()
            .and_then(Value::int)
            .is_some_and(|start| start <= from as i64)
        {
            return Ok(found.into_iter().take(2).collect());
        }
    }

    Ok(vec![Value::Nil])
}

fn truncate(_: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "truncate")?;
    let wanted = check_integer(&arguments, 1, "truncate")?;
    let length = usize::try_from(wanted).unwrap_or(usize::MAX);
    let mut kept = text[..length.min(text.len())].to_vec();

    if argument(&arguments, 2).truthy()
        && kept.len() < text.len()
        && let Some(dots) = kept.last_chunk_mut::<3>()
    {
        *dots = *b"...";
    }

    Ok(vec![Value::bytes(&kept)])
}

fn replace(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "replace")?;
    let original = check_bytes(&arguments, 1, "replace")?;
    let replacement = check_bytes(&arguments, 2, "replace")?;
    let limit = optional_integer(&arguments, 3, "replace", 0)?;

    if original.is_empty() {
        return Err(Error::message(
            "argument 'original' for string.replace cannot be empty",
        ));
    }

    if limit < 0 {
        return Err(Error::message(
            "argument 'max_replace' for string.replace cannot be negative",
        ));
    }

    let limit = if limit == 0 {
        usize::MAX
    } else {
        clamped_size(limit)
    };

    vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
    let mut out = Vec::with_capacity(text.len());
    let (mut start, mut replaced) = (0, 0);

    while replaced < limit
        && let Some(at) = find_plain(&text, &original, start)
    {
        out.extend_from_slice(&text[start..at]);
        out.extend_from_slice(&replacement);
        vm.charge(1)?;
        vm.reserve(out.len())?;
        start = at + original.len();
        replaced += 1;
    }

    out.extend_from_slice(&text[start..]);
    Ok(vec![Value::bytes(&out)])
}

fn formatint(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let number = argument(&arguments, 0);

    if !matches!(number.kind(), Kind::Int(_) | Kind::Float(_) | Kind::Str(_)) {
        return Err(Error::message(
            "argument 'integer' for string.formatint must be an integer or a string which represents an integer",
        ));
    }

    let digits = check_bytes(&arguments, 0, "formatint")?;
    let mut signs = 0;

    for byte in digits.iter().filter(|byte| !byte.is_ascii_digit()) {
        signs += 1;

        if !matches!(byte, b'-' | b'+') || signs > 1 {
            return Err(Error::message(format!(
                "argument 'integer' for string.formatint was a string, but does not represent a valid integer (bad character: '{}')",
                char::from(*byte)
            )));
        }
    }

    let separator = if argument(&arguments, 1).is_nil() {
        b",".to_vec()
    } else {
        check_bytes(&arguments, 1, "formatint")?.to_vec()
    };

    let group =
        usize::try_from(optional_integer(&arguments, 2, "formatint", 3)?).unwrap_or(usize::MAX);

    if group < 1 {
        return Err(Error::message(
            "argument 'group' for string.formatint must be larger than zero",
        ));
    }

    let [separator] = separator[..] else {
        return Err(Error::message(
            "argument 'sep' for string.formatint must have a length of 1",
        ));
    };

    vm.charge(digits.len())?;
    let mut out = Vec::with_capacity(digits.len() * 2);

    for (at, byte) in digits.iter().enumerate() {
        let starts_group = at > 0 && (digits.len() - at).is_multiple_of(group);

        if starts_group && !matches!(digits[at - 1], b'-' | b'+') {
            out.push(separator);
        }

        out.push(*byte);
    }

    Ok(vec![Value::bytes(&out)])
}

fn tohex(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let data = check_bytes(&arguments, 0, "tohex")?;
    let spaced = argument(&arguments, 1).truthy();

    let digits = if argument(&arguments, 2).truthy() {
        HEX_UPPER
    } else {
        HEX_LOWER
    };

    vm.charge(data.len() / SCANNED_BYTES_PER_STEP)?;
    vm.reserve(data.len().saturating_mul(3))?;
    let mut out = Vec::with_capacity(data.len() * 3);

    for (at, byte) in data.iter().enumerate() {
        if spaced && at > 0 {
            out.push(b' ');
        }

        out.push(digits[usize::from(byte >> 4)]);
        out.push(digits[usize::from(byte & 15)]);
    }

    Ok(vec![Value::bytes(&out)])
}

fn fromhex(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let text = check_bytes(&arguments, 0, "fromhex")?;
    vm.charge(text.len() / SCANNED_BYTES_PER_STEP)?;
    vm.reserve(text.len())?;
    let digits: Vec<u8> = text
        .iter()
        .filter_map(|byte| char::from(*byte).to_digit(16))
        .map(|digit| digit as u8)
        .collect();
    let (pairs, _) = digits.as_chunks::<2>();
    let bytes: Vec<u8> = pairs.iter().map(|[high, low]| high << 4 | low).collect();
    Ok(vec![Value::bytes(&bytes)])
}

fn levenshtein(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let left = check_bytes(&arguments, 0, "levenshtein")?;
    let right = check_bytes(&arguments, 1, "levenshtein")?;
    vm.charge(left.len().saturating_mul(right.len()))?;
    vm.reserve(left.len().saturating_mul(size_of::<i64>()))?;
    let mut distances: Vec<i64> = (0..=left.len() as i64).collect();

    for (row, wanted) in right.iter().enumerate() {
        let mut diagonal = distances[0];
        distances[0] = row as i64 + 1;

        for (column, byte) in left.iter().enumerate() {
            let above = distances[column + 1];

            distances[column + 1] = if byte == wanted {
                diagonal
            } else {
                1 + diagonal.min(above).min(distances[column])
            };

            diagonal = above;
        }
    }

    Ok(vec![Value::Int(distances[left.len()])])
}

pub fn entries() -> Vec<(&'static str, Value)> {
    vec![
        every("isascii", u8::is_ascii),
        every("isalnum", u8::is_ascii_alphanumeric),
        every("isalpha", u8::is_ascii_alphabetic),
        every("isupper", u8::is_ascii_uppercase),
        every("islower", u8::is_ascii_lowercase),
        every("iswhitespace", |byte| {
            byte.is_ascii_whitespace() || *byte == b'\x0b'
        }),
        strip("strip", true, true),
        strip("lstrip", true, false),
        strip("rstrip", false, true),
        ("span", Value::native("span", span)),
        ("partition", Value::native("partition", partition)),
        ("split", Value::native("split", split)),
        ("casefold", Value::native("casefold", casefold)),
        ("rfind", Value::native("rfind", rfind)),
        ("truncate", Value::native("truncate", truncate)),
        ("replace", Value::native("replace", replace)),
        ("formatint", Value::native("formatint", formatint)),
        ("tohex", Value::native("tohex", tohex)),
        ("fromhex", Value::native("fromhex", fromhex)),
        ("levenshtein", Value::native("levenshtein", levenshtein)),
    ]
}

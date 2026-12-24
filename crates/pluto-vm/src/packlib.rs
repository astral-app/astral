use crate::base::{argument, bad_argument, check_bytes, check_integer, check_number, clamped_size};
use crate::value::Kind;
use crate::value::Value;
use crate::vm::{Error, Vm};

const MAX_SIZE: u64 = i64::MAX as u64;
const MAX_INTEGER_SIZE: usize = 16;
const NATIVE_ALIGNMENT: usize = 8;
const INT_SIZE: usize = 4;
const LONG_SIZE: usize = 8;
const SIZE_T_SIZE: usize = 8;

#[derive(Clone, Copy)]
enum Item {
    Int { size: usize, signed: bool },
    Float,
    Double,
    Fixed(u64),
    Sized(usize),
    Zero,
    Padding,
    AlignTo(usize),
    Skip,
}

struct Format<'a> {
    text: &'a [u8],
    at: usize,
    little: bool,
    max_align: usize,
}

/// A size as this machine counts it. One that doesn't fit is larger than anything it can hold.
fn whole_size(size: u64) -> usize {
    usize::try_from(size).unwrap_or(usize::MAX)
}

impl Format<'_> {
    /// Reads digits while the number fits, so one more digit is an unknown option.
    fn number(&mut self) -> Option<u64> {
        let mut number = None;

        while let Some(digit) = self.text.get(self.at).filter(|byte| byte.is_ascii_digit())
            && number.is_none_or(|number| number <= (MAX_SIZE - 9) / 10)
        {
            number = Some(number.unwrap_or(0) * 10 + u64::from(digit - b'0'));
            self.at += 1;
        }

        number
    }

    fn size(&mut self, default: usize, function: &str) -> Result<usize, Error> {
        let size = self.number().map_or(default, whole_size);

        if !(1..=MAX_INTEGER_SIZE).contains(&size) {
            return Err(Error::message(format!(
                "bad argument #1 to '{function}' (integral size ({size}) out of limits [1,{MAX_INTEGER_SIZE}])"
            )));
        }

        Ok(size)
    }

    fn next(&mut self, function: &str) -> Result<Option<(Item, usize)>, Error> {
        while let Some(item) = self.option(function)? {
            if !matches!(item, Item::Skip) {
                return Ok(Some((item, self.alignment(item, function)?)));
            }
        }

        Ok(None)
    }

    fn option(&mut self, function: &str) -> Result<Option<Item>, Error> {
        let Some(&option) = self.text.get(self.at) else {
            return Ok(None);
        };

        self.at += 1;

        let item = match option {
            b'b' => Item::Int {
                size: 1,
                signed: true,
            },
            b'B' => Item::Int {
                size: 1,
                signed: false,
            },
            b'h' => Item::Int {
                size: 2,
                signed: true,
            },
            b'H' => Item::Int {
                size: 2,
                signed: false,
            },
            b'i' => Item::Int {
                size: self.size(INT_SIZE, function)?,
                signed: true,
            },
            b'I' => Item::Int {
                size: self.size(INT_SIZE, function)?,
                signed: false,
            },
            b'l' | b'j' => Item::Int {
                size: LONG_SIZE,
                signed: true,
            },
            b'L' | b'J' | b'T' => Item::Int {
                size: LONG_SIZE,
                signed: false,
            },
            b'f' => Item::Float,
            b'd' | b'n' => Item::Double,
            b's' => Item::Sized(self.size(SIZE_T_SIZE, function)?),
            b'c' => match self.number() {
                Some(size) => Item::Fixed(size),
                None => return Err(Error::message("missing size for format option 'c'")),
            },
            b'z' => Item::Zero,
            b'x' => Item::Padding,
            b'X' => {
                let alignment = match self.option(function)? {
                    Some(Item::Padding) => Some(1),
                    Some(Item::AlignTo(_)) | None => None,
                    Some(next) => alignment_of(next),
                };

                let Some(alignment) = alignment else {
                    return Err(bad_argument(
                        0,
                        function,
                        "invalid next option for option 'X'",
                    ));
                };

                Item::AlignTo(alignment)
            }
            b' ' => Item::Skip,
            b'<' => {
                self.little = true;
                Item::Skip
            }
            b'>' => {
                self.little = false;
                Item::Skip
            }
            b'=' => {
                self.little = cfg!(target_endian = "little");
                Item::Skip
            }
            b'!' => {
                self.max_align = self.size(NATIVE_ALIGNMENT, function)?;
                Item::Skip
            }
            other => {
                return Err(Error::message(format!(
                    "invalid format option '{}'",
                    other as char
                )));
            }
        };

        Ok(Some(item))
    }

    fn alignment(&self, item: Item, function: &str) -> Result<usize, Error> {
        let alignment = alignment_of(item).unwrap_or(1).min(self.max_align);

        if !alignment.is_power_of_two() {
            return Err(bad_argument(
                0,
                function,
                "format asks for alignment not power of 2",
            ));
        }

        Ok(alignment)
    }
}

fn alignment_of(item: Item) -> Option<usize> {
    match item {
        Item::Int { size, .. } | Item::Sized(size) => Some(size),
        Item::Float => Some(4),
        Item::Double => Some(8),
        Item::AlignTo(alignment) => Some(alignment),
        _ => None,
    }
}

fn format_of(text: &[u8]) -> Format<'_> {
    Format {
        text,
        at: 0,
        little: cfg!(target_endian = "little"),
        max_align: 1,
    }
}

fn pad(out_len: usize, alignment: usize) -> usize {
    (alignment - out_len % alignment) % alignment
}

fn write_int(out: &mut Vec<u8>, value: i64, size: usize, little: bool) {
    let extended = if value < 0 { 0xFF } else { 0 };
    let bytes: Vec<u8> = (0..size)
        .map(|index| {
            if index < 8 {
                (value >> (8 * index)) as u8
            } else {
                extended
            }
        })
        .collect();

    if little {
        out.extend(bytes);
    } else {
        out.extend(bytes.into_iter().rev());
    }
}

fn read_int(bytes: &[u8], signed: bool, little: bool) -> Result<i64, Error> {
    let ordered: Vec<u8> = if little {
        bytes.to_vec()
    } else {
        bytes.iter().rev().copied().collect()
    };

    let mut value: u64 = 0;

    for (index, byte) in ordered.iter().take(8).enumerate() {
        value |= u64::from(*byte) << (8 * index);
    }

    let size = ordered.len();

    if size < 8 && signed {
        let shift = 64 - 8 * size;
        return Ok(((value << shift) as i64) >> shift);
    }

    if size > 8 {
        let extension = if signed && (value as i64) < 0 {
            0xFF
        } else {
            0
        };

        if ordered[8..].iter().any(|byte| *byte != extension) {
            return Err(Error::message(format!(
                "{size}-byte integer does not fit into Lua Integer"
            )));
        }
    }

    Ok(value as i64)
}

fn pack(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let template = check_bytes(&arguments, 0, "pack")?;
    let mut format = format_of(&template);
    let mut out = Vec::new();
    let mut next_argument = 1;

    while let Some((item, alignment)) = format.next("pack")? {
        out.extend(std::iter::repeat_n(0, pad(out.len(), alignment)));
        let little = format.little;

        match item {
            Item::Int { size, signed } => {
                let value = check_integer(&arguments, next_argument, "pack")?;

                if size < 8 {
                    let limit = 1i64 << (size * 8 - usize::from(signed));

                    let fits = if signed {
                        (-limit..limit).contains(&value)
                    } else {
                        (value as u64) < (1u64 << (size * 8))
                    };

                    if !fits {
                        let what = if signed { "integer" } else { "unsigned" };
                        return Err(bad_argument(
                            next_argument,
                            "pack",
                            &format!("{what} overflow"),
                        ));
                    }
                }

                write_int(&mut out, value, size, little);
                next_argument += 1;
            }
            Item::Float | Item::Double => {
                let value = match check_number(&arguments, next_argument, "pack")?.kind() {
                    Kind::Int(int) => int as f64,
                    Kind::Float(float) => float,
                    _ => 0.0,
                };

                let bytes = if matches!(item, Item::Float) {
                    let bytes = (value as f32).to_le_bytes();
                    bytes.to_vec()
                } else {
                    value.to_le_bytes().to_vec()
                };

                if little {
                    out.extend(bytes);
                } else {
                    out.extend(bytes.into_iter().rev());
                }

                next_argument += 1;
            }
            Item::Fixed(size) => {
                if size > MAX_SIZE - out.len() as u64 {
                    return Err(bad_argument(next_argument, "pack", "result too long"));
                }

                let size = whole_size(size);
                let text = check_bytes(&arguments, next_argument, "pack")?;

                if text.len() > size {
                    return Err(bad_argument(
                        next_argument,
                        "pack",
                        "string longer than given size",
                    ));
                }

                vm.charge_result(out.len().saturating_add(size))?;
                out.extend_from_slice(&text);
                out.extend(std::iter::repeat_n(0, size - text.len()));
                next_argument += 1;
            }
            Item::Sized(size) => {
                let text = check_bytes(&arguments, next_argument, "pack")?;

                if size < 8 && text.len() as u64 >= 1u64 << (size * 8) {
                    return Err(bad_argument(
                        next_argument,
                        "pack",
                        "string length does not fit in given size",
                    ));
                }

                vm.charge_result(out.len() + text.len())?;
                write_int(&mut out, text.len() as i64, size, little);
                out.extend_from_slice(&text);
                next_argument += 1;
            }
            Item::Zero => {
                let text = check_bytes(&arguments, next_argument, "pack")?;

                if text.contains(&0) {
                    return Err(bad_argument(next_argument, "pack", "string contains zeros"));
                }

                out.extend_from_slice(&text);
                out.push(0);
                next_argument += 1;
            }
            Item::Padding => out.push(0),
            Item::AlignTo(_) | Item::Skip => {}
        }
    }

    Ok(vec![Value::bytes(&out)])
}

fn unpack(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let template = check_bytes(&arguments, 0, "unpack")?;
    let data = check_bytes(&arguments, 1, "unpack")?;

    let start = match (argument(&arguments, 2)).kind() {
        Kind::Nil => 1,
        _ => check_integer(&arguments, 2, "unpack")?,
    };

    let mut at = if start < 0 {
        (data.len() as i64 + start).max(0) as usize
    } else {
        clamped_size(start.max(1) - 1)
    };

    if at > data.len() {
        return Err(bad_argument(2, "unpack", "initial position out of string"));
    }

    let mut format = format_of(&template);
    let mut results = Vec::new();
    let short = || Error::message("bad argument #2 to 'unpack' (data string too short)");

    while let Some((item, alignment)) = format.next("unpack")? {
        at += pad(at, alignment);
        let little = format.little;

        let mut take = |count: usize| -> Result<&[u8], Error> {
            let slice = data.get(at..at.saturating_add(count)).ok_or_else(short)?;
            at += count;
            Ok(slice)
        };

        match item {
            Item::Int { size, signed } => {
                results.push(Value::Int(read_int(take(size)?, signed, little)?));
            }
            Item::Float => {
                let mut bytes: [u8; 4] = take(4)?.try_into().unwrap_or_default();

                if !little {
                    bytes.reverse();
                }

                results.push(Value::Float(f64::from(f32::from_le_bytes(bytes))));
            }
            Item::Double => {
                let mut bytes: [u8; 8] = take(8)?.try_into().unwrap_or_default();

                if !little {
                    bytes.reverse();
                }

                results.push(Value::Float(f64::from_le_bytes(bytes)));
            }
            Item::Fixed(size) => results.push(Value::bytes(take(whole_size(size))?)),
            Item::Sized(size) => {
                let length = read_int(take(size)?, false, little)?;
                let length = whole_size(length as u64);
                results.push(Value::bytes(take(length)?));
            }
            Item::Zero => {
                let rest = data.get(at..).ok_or_else(short)?;
                let end = rest
                    .iter()
                    .position(|byte| *byte == 0)
                    .ok_or_else(|| Error::message("unfinished string for format 'z'"))?;
                results.push(Value::bytes(&rest[..end]));
                at += end + 1;
            }
            Item::Padding => {
                take(1)?;
            }
            Item::AlignTo(_) | Item::Skip => {}
        }
    }

    results.push(Value::Int(at as i64 + 1));
    Ok(results)
}

fn packsize(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let template = check_bytes(&arguments, 0, "packsize")?;
    let mut format = format_of(&template);
    let mut total = 0u64;

    while let Some((item, alignment)) = format.next("packsize")? {
        total += pad(whole_size(total % alignment as u64), alignment) as u64;

        let size = match item {
            Item::Int { size, .. } => size as u64,
            Item::Float => 4,
            Item::Double => 8,
            Item::Fixed(size) => size,
            Item::Padding => 1,
            Item::Sized(_) | Item::Zero => {
                return Err(bad_argument(0, "packsize", "variable-length format"));
            }
            Item::AlignTo(_) | Item::Skip => 0,
        };

        if size > MAX_SIZE - total {
            return Err(bad_argument(0, "packsize", "format result too large"));
        }

        total += size;
    }

    Ok(vec![Value::Int(total as i64)])
}

pub fn entries() -> [(&'static str, Value); 3] {
    [
        ("pack", Value::native("pack", pack)),
        ("unpack", Value::native("unpack", unpack)),
        ("packsize", Value::native("packsize", packsize)),
    ]
}

use std::collections::BTreeMap;

const USAGE: &str = "usage: astral proto-fixture <captured.pb> <sanitized.pb>";
const FAKE_SNOWFLAKE_BASE: u64 = 1_100_000_000_000_000_000;
const SNOWFLAKE_FLOOR: u64 = 1 << 32;
const BLANK: u8 = b'x';
const MAX_DEPTH: usize = 32;

enum Value {
    Varint(u64),
    Fixed64([u8; 8]),
    Bytes(Vec<u8>),
    Fixed32([u8; 4]),
}

struct Field {
    number: u64,
    value: Value,
}

fn read_varint(bytes: &[u8], position: &mut usize) -> Option<u64> {
    let mut value = 0u64;

    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*position)?;
        *position += 1;
        value |= u64::from(byte & 0x7f) << shift;

        if byte & 0x80 == 0 {
            return Some(value);
        }
    }

    None
}

fn read_array<const N: usize>(bytes: &[u8], position: &mut usize) -> Option<[u8; N]> {
    let array = bytes
        .get(*position..position.checked_add(N)?)?
        .try_into()
        .ok()?;
    *position += N;
    Some(array)
}

fn parse(bytes: &[u8]) -> Option<Vec<Field>> {
    let mut position = 0;
    let mut fields = Vec::new();

    while position < bytes.len() {
        let key = read_varint(bytes, &mut position)?;
        let number = key >> 3;

        if number == 0 {
            return None;
        }

        let value = match key & 7 {
            0 => Value::Varint(read_varint(bytes, &mut position)?),
            1 => Value::Fixed64(read_array(bytes, &mut position)?),
            2 => {
                let length = usize::try_from(read_varint(bytes, &mut position)?).ok()?;
                let end = position.checked_add(length)?;
                let payload = bytes.get(position..end)?.to_vec();
                position = end;
                Value::Bytes(payload)
            }
            5 => Value::Fixed32(read_array(bytes, &mut position)?),
            _ => return None,
        };

        fields.push(Field { number, value });
    }

    Some(fields)
}

fn looks_like_text(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes)
        .is_ok_and(|text| text.chars().all(|character| !character.is_control()))
}

fn write_varint(output: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        output.push((value as u8) | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}

struct Sanitizer {
    snowflakes: BTreeMap<u64, u64>,
}

impl Sanitizer {
    fn snowflake(&mut self, value: u64) -> u64 {
        let next = FAKE_SNOWFLAKE_BASE + self.snowflakes.len() as u64;
        *self.snowflakes.entry(value).or_insert(next)
    }

    fn payload(&mut self, payload: &[u8], depth: usize) -> Vec<u8> {
        let nested = (depth < MAX_DEPTH && !payload.is_empty() && !looks_like_text(payload))
            .then(|| parse(payload))
            .flatten();

        match nested {
            Some(fields) => self.message(fields, depth + 1),
            None => vec![BLANK; payload.len()],
        }
    }

    fn message(&mut self, fields: Vec<Field>, depth: usize) -> Vec<u8> {
        let mut output = Vec::new();

        for field in fields {
            match field.value {
                Value::Varint(value) => {
                    write_varint(&mut output, field.number << 3);
                    let value = if value >= SNOWFLAKE_FLOOR {
                        self.snowflake(value)
                    } else {
                        value
                    };
                    write_varint(&mut output, value);
                }
                Value::Fixed64(bytes) => {
                    write_varint(&mut output, (field.number << 3) | 1);
                    let value = u64::from_le_bytes(bytes);
                    let value = if value >= SNOWFLAKE_FLOOR {
                        self.snowflake(value)
                    } else {
                        value
                    };
                    output.extend_from_slice(&value.to_le_bytes());
                }
                Value::Bytes(payload) => {
                    let sanitized = self.payload(&payload, depth);
                    write_varint(&mut output, (field.number << 3) | 2);
                    write_varint(&mut output, sanitized.len() as u64);
                    output.extend_from_slice(&sanitized);
                }
                Value::Fixed32(bytes) => {
                    write_varint(&mut output, (field.number << 3) | 5);
                    output.extend_from_slice(&bytes);
                }
            }
        }

        output
    }
}

pub fn sanitize(captured: &[u8]) -> Result<Vec<u8>, String> {
    let fields = parse(captured).ok_or("the capture is not a protobuf message")?;
    let mut sanitizer = Sanitizer {
        snowflakes: BTreeMap::new(),
    };
    Ok(sanitizer.message(fields, 0))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let [captured, sanitized] = arguments else {
        return Err(USAGE.into());
    };
    let bytes =
        std::fs::read(captured).map_err(|error| format!("Failed to read {captured}: {error}"))?;
    let output = sanitize(&bytes)?;
    std::fs::write(sanitized, &output)
        .map_err(|error| format!("Failed to write {sanitized}: {error}"))?;
    println!("{sanitized}: {} bytes from {}", output.len(), bytes.len());
    Ok(())
}

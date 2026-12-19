use crate::number::{Number, float_to_exact_int, str_to_number};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
}

pub type Outcome = std::result::Result<Value, String>;

const BASE: [&str; 5] = ["tonumber", "utonumber", "tostring", "utostring", "assert"];
const MATH: [&str; 35] = [
    "abs",
    "acos",
    "asin",
    "atan",
    "hypot",
    "ceil",
    "cos",
    "deg",
    "exp",
    "tointeger",
    "floor",
    "fmod",
    "frexp",
    "ult",
    "ldexp",
    "log",
    "max",
    "min",
    "modf",
    "rad",
    "round",
    "trunc",
    "sin",
    "sqrt",
    "cbrt",
    "tan",
    "type",
    "isnan",
    "clz",
    "ctz",
    "popcnt",
    "sdiv",
    "udiv",
    "smod",
    "umod",
];
const IO: [&str; 0] = [];
const CRYPTO: [&str; 11] = [
    "fnv1", "fnv1a", "fnv1a32", "joaat", "crc32", "crc32c", "sha1", "sha256", "sha384", "sha512",
    "md5",
];

pub fn is_base_function(name: &[u8]) -> bool {
    BASE.iter().any(|function| function.as_bytes() == name)
}

pub fn library_functions(library: &[u8]) -> Option<&'static [&'static str]> {
    match library {
        b"math" => Some(&MATH),
        b"io" => Some(&IO),
        b"crypto" => Some(&CRYPTO),
        _ => None,
    }
}

pub fn call(library: Option<&[u8]>, name: &[u8], args: &[Value]) -> Outcome {
    match library {
        None => base(name, args),
        Some(b"math") => math(name, args),
        Some(b"crypto") => crypto(name, args),
        Some(other) => Err(format!(
            "{} is not available in constant expression",
            String::from_utf8_lossy(other)
        )),
    }
}

pub fn tostring(value: &Value) -> Vec<u8> {
    match value {
        Value::Nil => b"nil".to_vec(),
        Value::Bool(flag) => {
            if *flag {
                b"true".to_vec()
            } else {
                b"false".to_vec()
            }
        }
        Value::Int(number) => number.to_string().into_bytes(),
        Value::Float(number) => float_to_string(*number).into_bytes(),
        Value::Str(bytes) => bytes.clone(),
    }
}

pub fn float_to_string(number: f64) -> String {
    let mut text = format_g(number, 15);
    if text.parse::<f64>().ok() != Some(number) && !number.is_nan() {
        text = format_g(number, 17);
    }
    if text
        .bytes()
        .all(|byte| byte == b'-' || byte.is_ascii_digit())
    {
        text.push_str(".0");
    }
    text
}

fn format_g(number: f64, precision: usize) -> String {
    if number.is_nan() {
        return if number.is_sign_negative() {
            "-nan".into()
        } else {
            "nan".into()
        };
    }
    if number.is_infinite() {
        return if number < 0.0 {
            "-inf".into()
        } else {
            "inf".into()
        };
    }
    let scientific = format!("{:.*e}", precision - 1, number);
    let (_, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if exponent < -4 || exponent >= precision as i32 {
        let (mantissa, _) = scientific.split_once('e').unwrap_or((&scientific, ""));
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{}e{sign}{:02}",
            strip_zeros(mantissa),
            exponent.unsigned_abs()
        );
    }
    let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
    strip_zeros(&format!("{number:.decimals$}")).to_string()
}

fn strip_zeros(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Nil | Value::Bool(false))
}

fn argument(args: &[Value], index: usize) -> &Value {
    args.get(index).unwrap_or(&Value::Nil)
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Nil => "nil",
        Value::Bool(_) => "boolean",
        Value::Int(_) | Value::Float(_) => "number",
        Value::Str(_) => "string",
    }
}

fn to_number(value: &Value) -> Option<Number> {
    match value {
        Value::Int(number) => Some(Number::Int(*number)),
        Value::Float(number) => Some(Number::Float(*number)),
        Value::Str(bytes) => str_to_number(bytes),
        _ => None,
    }
}

fn number_value(number: Number) -> Value {
    match number {
        Number::Int(value) => Value::Int(value),
        Number::Float(value) => Value::Float(value),
    }
}

fn check_number(args: &[Value], index: usize) -> Result<f64, String> {
    match to_number(argument(args, index)) {
        Some(Number::Int(value)) => Ok(value as f64),
        Some(Number::Float(value)) => Ok(value),
        None => Err(bad_argument(args, index, "number")),
    }
}

fn check_integer(args: &[Value], index: usize) -> Result<i64, String> {
    match to_number(argument(args, index)) {
        Some(Number::Int(value)) => Ok(value),
        Some(Number::Float(value)) => float_to_exact_int(value).ok_or_else(|| {
            format!(
                "bad argument #{} (number has no integer representation)",
                index + 1
            )
        }),
        None => Err(bad_argument(args, index, "number")),
    }
}

fn bad_argument(args: &[Value], index: usize, expected: &str) -> String {
    let got = if index < args.len() {
        type_name(&args[index])
    } else {
        "no value"
    };
    format!(
        "bad argument #{} ({expected} expected, got {got})",
        index + 1
    )
}

fn number_or_integer(value: f64) -> Value {
    match float_to_exact_int(value) {
        Some(integer) if value.is_finite() => Value::Int(integer),
        _ => Value::Float(value),
    }
}

fn base(name: &[u8], args: &[Value]) -> Outcome {
    match name {
        b"tonumber" | b"utonumber" => tonumber(args),
        b"tostring" | b"utostring" => {
            if args.is_empty() {
                return Err(bad_argument(args, 0, "value"));
            }
            Ok(Value::Str(tostring(&args[0])))
        }
        b"assert" => {
            let value = argument(args, 0);
            if truthy(value) {
                return Ok(value.clone());
            }
            match args.get(1) {
                Some(Value::Str(message)) => Err(String::from_utf8_lossy(message).into_owned()),
                Some(other) => Err(String::from_utf8_lossy(&tostring(other)).into_owned()),
                None => Err("assertion failed!".into()),
            }
        }
        _ => Err(format!(
            "{} is not available in constant expression",
            String::from_utf8_lossy(name)
        )),
    }
}

fn tonumber(args: &[Value]) -> Outcome {
    if matches!(argument(args, 1), Value::Nil) {
        if args.is_empty() {
            return Err(bad_argument(args, 0, "value"));
        }
        return Ok(match &args[0] {
            Value::Int(_) | Value::Float(_) => args[0].clone(),
            Value::Str(bytes) => str_to_number(bytes).map_or(Value::Nil, number_value),
            _ => Value::Nil,
        });
    }
    let base = check_integer(args, 1)?;
    let Value::Str(bytes) = argument(args, 0) else {
        return Err(bad_argument(args, 0, "string"));
    };
    if !(2..=36).contains(&base) {
        return Err("bad argument #2 (base out of range)".into());
    }
    Ok(string_to_integer(bytes, base as u32).map_or(Value::Nil, Value::Int))
}

fn string_to_integer(bytes: &[u8], base: u32) -> Option<i64> {
    let text = std::str::from_utf8(bytes)
        .ok()?
        .trim_matches(|c: char| c.is_ascii_whitespace());
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for character in digits.chars() {
        let digit = character.to_digit(36)?;
        if digit >= base {
            return None;
        }
        value = value
            .wrapping_mul(i64::from(base))
            .wrapping_add(i64::from(digit));
    }
    Some(if negative {
        value.wrapping_neg()
    } else {
        value
    })
}

fn rounded(args: &[Value], round: fn(f64) -> f64) -> Outcome {
    match to_number(argument(args, 0)) {
        Some(Number::Int(value)) if matches!(argument(args, 0), Value::Int(_)) => {
            Ok(Value::Int(value))
        }
        _ => Ok(number_or_integer(round(check_number(args, 0)?))),
    }
}

fn float1(args: &[Value], operation: fn(f64) -> f64) -> Outcome {
    Ok(Value::Float(operation(check_number(args, 0)?)))
}

fn less_than(a: &Value, b: &Value) -> Result<bool, String> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x < y),
        (Value::Int(x), Value::Float(y)) => Ok((*x as f64) < *y),
        (Value::Float(x), Value::Int(y)) => Ok(*x < *y as f64),
        (Value::Float(x), Value::Float(y)) => Ok(x < y),
        (Value::Str(x), Value::Str(y)) => Ok(x < y),
        _ => Err(format!(
            "attempt to compare {} with {}",
            type_name(a),
            type_name(b)
        )),
    }
}

fn extreme(args: &[Value], want_max: bool) -> Outcome {
    if args.is_empty() {
        return Err("bad argument #1 (value expected)".into());
    }
    let mut best = 0;
    for index in 1..args.len() {
        let replace = if want_max {
            less_than(&args[best], &args[index])?
        } else {
            less_than(&args[index], &args[best])?
        };
        if replace {
            best = index;
        }
    }
    Ok(args[best].clone())
}

fn integer_pair(args: &[Value], operation: fn(i64, i64) -> Option<i64>) -> Outcome {
    let a = check_integer(args, 0)?;
    let b = check_integer(args, 1)?;
    operation(a, b)
        .map(Value::Int)
        .ok_or_else(|| "attempt to perform 'n//0'".to_string())
}

fn math(name: &[u8], args: &[Value]) -> Outcome {
    match name {
        b"abs" => match argument(args, 0) {
            Value::Int(value) => Ok(Value::Int(value.wrapping_abs())),
            _ => float1(args, f64::abs),
        },
        b"sin" => float1(args, f64::sin),
        b"cos" => float1(args, f64::cos),
        b"tan" => float1(args, f64::tan),
        b"asin" => float1(args, f64::asin),
        b"acos" => float1(args, f64::acos),
        b"atan" => {
            let y = check_number(args, 0)?;
            let x = if matches!(argument(args, 1), Value::Nil) {
                1.0
            } else {
                check_number(args, 1)?
            };
            Ok(Value::Float(y.atan2(x)))
        }
        b"hypot" => Ok(Value::Float(
            check_number(args, 0)?.hypot(check_number(args, 1)?),
        )),
        b"tointeger" => Ok(match to_number(argument(args, 0)) {
            Some(Number::Int(value)) if !matches!(argument(args, 0), Value::Str(_)) => {
                Value::Int(value)
            }
            Some(Number::Float(value)) if !matches!(argument(args, 0), Value::Str(_)) => {
                float_to_exact_int(value).map_or(Value::Nil, Value::Int)
            }
            _ => Value::Nil,
        }),
        b"floor" => rounded(args, f64::floor),
        b"ceil" => rounded(args, f64::ceil),
        b"trunc" => rounded(args, f64::trunc),
        b"round" => rounded(args, f64::round),
        b"fmod" => match (argument(args, 0), argument(args, 1)) {
            (Value::Int(a), Value::Int(d)) => match d {
                0 => Err("bad argument #2 (zero)".into()),
                -1 => Ok(Value::Int(0)),
                _ => Ok(Value::Int(a % d)),
            },
            _ => Ok(Value::Float(
                check_number(args, 0)? % check_number(args, 1)?,
            )),
        },
        b"modf" => match argument(args, 0) {
            Value::Int(value) => Ok(Value::Int(*value)),
            _ => {
                let number = check_number(args, 0)?;
                let integral = if number < 0.0 {
                    number.ceil()
                } else {
                    number.floor()
                };
                Ok(number_or_integer(integral))
            }
        },
        b"sqrt" => float1(args, f64::sqrt),
        b"cbrt" => float1(args, f64::cbrt),
        b"ult" => Ok(Value::Bool(
            (check_integer(args, 0)? as u64) < (check_integer(args, 1)? as u64),
        )),
        b"log" => {
            let x = check_number(args, 0)?;
            let result = match argument(args, 1) {
                Value::Nil => x.ln(),
                _ => match check_number(args, 1)? {
                    2.0 => x.log2(),
                    10.0 => x.log10(),
                    base => x.ln() / base.ln(),
                },
            };
            Ok(Value::Float(result))
        }
        b"exp" => float1(args, f64::exp),
        b"deg" => Ok(Value::Float(
            check_number(args, 0)? * (180.0 / std::f64::consts::PI),
        )),
        b"rad" => Ok(Value::Float(
            check_number(args, 0)? * (std::f64::consts::PI / 180.0),
        )),
        b"frexp" => Ok(Value::Float(frexp(check_number(args, 0)?))),
        b"ldexp" => {
            let x = check_number(args, 0)?;
            let exponent = check_integer(args, 1)? as i32;
            Ok(Value::Float(x * 2f64.powi(exponent)))
        }
        b"min" => extreme(args, false),
        b"max" => extreme(args, true),
        b"type" => {
            if args.is_empty() {
                return Err(bad_argument(args, 0, "value"));
            }
            Ok(match argument(args, 0) {
                Value::Int(_) => Value::Str(b"integer".to_vec()),
                Value::Float(_) => Value::Str(b"float".to_vec()),
                _ => Value::Nil,
            })
        }
        b"isnan" => Ok(Value::Bool(
            matches!(argument(args, 0), Value::Float(value) if value.is_nan()),
        )),
        b"clz" => Ok(Value::Int(i64::from(
            (check_integer(args, 0)? as u64).leading_zeros(),
        ))),
        b"ctz" => Ok(Value::Int(i64::from(
            (check_integer(args, 0)? as u64).trailing_zeros(),
        ))),
        b"popcnt" => Ok(Value::Int(i64::from(
            (check_integer(args, 0)? as u64).count_ones(),
        ))),
        b"sdiv" => integer_pair(args, i64::checked_div),
        b"smod" => integer_pair(args, i64::checked_rem),
        b"udiv" => integer_pair(args, |a, b| {
            (a as u64).checked_div(b as u64).map(|value| value as i64)
        }),
        b"umod" => integer_pair(args, |a, b| {
            (a as u64).checked_rem(b as u64).map(|value| value as i64)
        }),
        _ => Err(format!(
            "{} is not a member of math",
            String::from_utf8_lossy(name)
        )),
    }
}

fn check_bytes(args: &[Value], index: usize) -> Result<Vec<u8>, String> {
    match argument(args, index) {
        Value::Str(bytes) => Ok(bytes.clone()),
        Value::Int(_) | Value::Float(_) => Ok(tostring(argument(args, index))),
        _ => Err(bad_argument(args, index, "string")),
    }
}

fn crc(bytes: &[u8], init: u32, polynomial: u32) -> u32 {
    let mut value = !init;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 {
            value = if value & 1 != 0 {
                (value >> 1) ^ polynomial
            } else {
                value >> 1
            };
        }
    }
    !value
}

fn digest<D: sha2::Digest>(bytes: &[u8], binary: bool) -> Value {
    let output = D::digest(bytes);
    if binary {
        return Value::Str(output.to_vec());
    }
    let hex = output.iter().flat_map(|byte| {
        let digits = b"0123456789abcdef";
        [
            digits[usize::from(byte >> 4)],
            digits[usize::from(byte & 15)],
        ]
    });
    Value::Str(hex.collect())
}

fn crypto(name: &[u8], args: &[Value]) -> Outcome {
    let bytes = check_bytes(args, 0)?;
    let binary = truthy(argument(args, 1));
    match name {
        b"sha1" => return Ok(digest::<sha1::Sha1>(&bytes, binary)),
        b"sha256" => return Ok(digest::<sha2::Sha256>(&bytes, binary)),
        b"sha384" => return Ok(digest::<sha2::Sha384>(&bytes, binary)),
        b"sha512" => return Ok(digest::<sha2::Sha512>(&bytes, binary)),
        b"md5" => return Ok(digest::<md5::Md5>(&bytes, binary)),
        _ => {}
    }
    let seed = || -> Result<u32, String> {
        match argument(args, 1) {
            Value::Nil => Ok(0),
            _ => check_integer(args, 1).map(|value| value as u32),
        }
    };
    let hash = match name {
        b"fnv1" => bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
            hash.wrapping_mul(0x0100_0000_01b3) ^ u64::from(byte)
        }) as i64,
        b"fnv1a" => bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        }) as i64,
        b"fnv1a32" => i64::from(bytes.iter().fold(2_166_136_261u32, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
        })),
        b"joaat" => {
            let partial = bytes.iter().fold(0u32, |result, &byte| {
                let mixed = 1025u32.wrapping_mul((byte as i8 as i32 as u32).wrapping_add(result));
                (mixed >> 6) ^ mixed
            });
            let mixed = 9u32.wrapping_mul(partial);
            i64::from(0x8001u32.wrapping_mul((mixed >> 11) ^ mixed))
        }
        b"crc32" => i64::from(crc(&bytes, seed()?, 0xEDB8_8320)),
        b"crc32c" => i64::from(crc(&bytes, seed()?, 0x82F6_3B78)),
        _ => {
            return Err(format!(
                "{} is not a member of crypto",
                String::from_utf8_lossy(name)
            ));
        }
    };
    Ok(Value::Int(hash))
}

fn frexp(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    if exponent == 0 {
        return frexp(value * 2f64.powi(64));
    }
    f64::from_bits((bits & !(0x7ff << 52)) | (1022u64 << 52))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_print_like_lua() {
        assert_eq!(float_to_string(1.0), "1.0");
        assert_eq!(float_to_string(0.1), "0.1");
        assert_eq!(float_to_string(1e100), "1e+100");
        assert_eq!(float_to_string(-2.5e-7), "-2.5e-07");
        assert_eq!(float_to_string(1.0 / 3.0), "0.33333333333333331");
        assert_eq!(float_to_string(f64::INFINITY), "inf");
        assert_eq!(
            float_to_string(123456789012345680.0),
            "1.2345678901234568e+17"
        );
    }

    #[test]
    fn tonumber_parses_bases() {
        let parsed = call(
            None,
            b"tonumber",
            &[Value::Str(b"ff".to_vec()), Value::Int(16)],
        );
        assert_eq!(parsed, Ok(Value::Int(255)));
    }

    #[test]
    fn crypto_hashes_match_pluto() {
        let text = || vec![Value::Str(b"hello world".to_vec())];
        let hash = |name: &[u8]| call(Some(b"crypto"), name, &text());
        assert_eq!(hash(b"fnv1"), Ok(Value::Int(0x7DCF_62CD_B191_0E6F)));
        assert_eq!(hash(b"fnv1a"), Ok(Value::Int(8_618_312_879_776_256_743)));
        assert_eq!(hash(b"fnv1a32"), Ok(Value::Int(0xd58b_3fa7)));
        assert_eq!(hash(b"joaat"), Ok(Value::Int(1_045_060_183)));
        assert_eq!(hash(b"crc32"), Ok(Value::Int(222_957_957)));
        assert_eq!(hash(b"crc32c"), Ok(Value::Int(3_381_945_770)));
    }

    #[test]
    fn math_floor_returns_integers() {
        assert_eq!(
            call(Some(b"math"), b"floor", &[Value::Float(2.7)]),
            Ok(Value::Int(2))
        );
        assert_eq!(
            call(Some(b"math"), b"max", &[Value::Int(2), Value::Float(2.5)]),
            Ok(Value::Float(2.5))
        );
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Number {
    Int(i64),
    Float(f64),
}

const MAX_SIGNIFICANT_DIGITS: i32 = 30;

const UNITS: [(&[u8], i64); 5] = [
    (b"ms", 1),
    (b"s", 1000),
    (b"m", 60_000),
    (b"h", 3_600_000),
    (b"d", 86_400_000),
];

/// How many milliseconds a written duration such as `5m` or `1.5s` lasts.
pub fn milliseconds(text: &[u8]) -> Option<Number> {
    let (amount, unit) = UNITS
        .iter()
        .find_map(|(name, unit)| Some((text.strip_suffix(*name)?, *unit)))?;

    if !amount
        .iter()
        .all(|byte| byte.is_ascii_digit() || *byte == b'.')
    {
        return None;
    }

    match str_to_number(amount)? {
        Number::Int(count) => count.checked_mul(unit).map(Number::Int),
        Number::Float(count) => {
            let total = count * unit as f64;
            let whole = total.round();

            Some(if (total - whole).abs() < 1e-6 && whole.abs() < 1e15 {
                Number::Int(whole as i64)
            } else {
                Number::Float(total)
            })
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

fn hex_value(byte: u8) -> u64 {
    match byte {
        b'0'..=b'9' => u64::from(byte - b'0'),
        _ => u64::from((byte | 0x20) - b'a' + 10),
    }
}

fn skip_spaces(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && is_space(text[at]) {
        at += 1;
    }
    at
}

fn take_sign(text: &[u8], at: &mut usize) -> bool {
    match text.get(*at) {
        Some(b'-') => {
            *at += 1;
            true
        }
        Some(b'+') => {
            *at += 1;
            false
        }
        _ => false,
    }
}

fn digits_in_base(text: &[u8], at: &mut usize, base: u64) -> Option<(u64, bool)> {
    let mut value: u64 = 0;
    let mut empty = true;

    while let Some(&byte) = text.get(*at) {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = u64::from(byte - b'0');
        if digit >= base {
            return None;
        }
        value = value.wrapping_mul(base).wrapping_add(digit);
        empty = false;
        *at += 1;
    }

    Some((value, empty))
}

fn str_to_int(text: &[u8]) -> Option<i64> {
    let mut at = skip_spaces(text, 0);
    let negative = take_sign(text, &mut at);
    let mut value: u64 = 0;
    let mut empty = true;
    let prefix = |letter: u8| {
        text.get(at) == Some(&b'0') && text.get(at + 1).map(|byte| byte | 0x20) == Some(letter)
    };

    if prefix(b'x') {
        at += 2;
        while let Some(&byte) = text.get(at) {
            if !byte.is_ascii_hexdigit() {
                break;
            }
            value = value.wrapping_mul(16).wrapping_add(hex_value(byte));
            empty = false;
            at += 1;
        }
    } else if prefix(b'b') {
        at += 2;
        (value, empty) = digits_in_base(text, &mut at, 2)?;
    } else if prefix(b'o') {
        at += 2;
        (value, empty) = digits_in_base(text, &mut at, 8)?;
    } else {
        let max_by_ten = (i64::MAX / 10) as u64;
        let max_last_digit = (i64::MAX % 10) as u64;
        while let Some(&byte) = text.get(at) {
            if !byte.is_ascii_digit() {
                break;
            }
            let digit = u64::from(byte - b'0');
            if value >= max_by_ten
                && (value > max_by_ten || digit > max_last_digit + u64::from(negative))
            {
                return None;
            }
            value = value * 10 + digit;
            empty = false;
            at += 1;
        }
    }

    at = skip_spaces(text, at);
    if empty || at != text.len() {
        return None;
    }

    let value = if negative {
        0u64.wrapping_sub(value)
    } else {
        value
    };
    Some(value as i64)
}

fn hex_to_float(text: &[u8]) -> Option<(f64, usize)> {
    let mut at = skip_spaces(text, 0);
    let negative = take_sign(text, &mut at);

    if !(text.get(at) == Some(&b'0') && matches!(text.get(at + 1), Some(b'x' | b'X'))) {
        return None;
    }

    at += 2;
    let mut result = 0.0f64;
    let mut significant = 0;
    let mut insignificant = 0;
    let mut exponent: i32 = 0;
    let mut has_dot = false;

    while let Some(&byte) = text.get(at) {
        if byte == b'.' {
            if has_dot {
                break;
            }
            has_dot = true;
        } else if byte.is_ascii_hexdigit() {
            if significant == 0 && byte == b'0' {
                insignificant += 1;
            } else {
                significant += 1;
                if significant <= MAX_SIGNIFICANT_DIGITS {
                    result = result * 16.0 + hex_value(byte) as f64;
                } else {
                    exponent += 1;
                }
            }
            if has_dot {
                exponent -= 1;
            }
        } else {
            break;
        }
        at += 1;
    }

    if insignificant + significant == 0 {
        return None;
    }

    let mut end = at;
    exponent *= 4;

    if matches!(text.get(at), Some(b'p' | b'P')) {
        at += 1;
        let negative_exponent = take_sign(text, &mut at);
        if !text.get(at).is_some_and(u8::is_ascii_digit) {
            return Some((0.0, 0));
        }
        let mut written: i32 = 0;
        while let Some(&byte) = text.get(at) {
            if !byte.is_ascii_digit() {
                break;
            }
            written = written
                .wrapping_mul(10)
                .wrapping_add(i32::from(byte - b'0'));
            at += 1;
        }
        if negative_exponent {
            written = -written;
        }
        exponent += written;
        end = at;
    }

    if negative {
        result = -result;
    }

    Some((libm_ldexp(result, exponent), end))
}

fn libm_ldexp(value: f64, exponent: i32) -> f64 {
    unsafe extern "C" {
        fn ldexp(value: f64, exponent: i32) -> f64;
    }
    unsafe { ldexp(value, exponent) }
}

fn str_to_float(text: &[u8]) -> Option<f64> {
    let mode = text
        .iter()
        .find(|byte| matches!(byte, b'.' | b'x' | b'X' | b'n' | b'N'))
        .map(|byte| byte | 0x20);

    if mode == Some(b'n') {
        return None;
    }

    if mode == Some(b'x') {
        let (value, end) = hex_to_float(text)?;
        if end == 0 {
            return None;
        }
        return (skip_spaces(text, end) == text.len()).then_some(value);
    }

    std::str::from_utf8(text)
        .ok()?
        .trim_matches(|c: char| c.is_ascii() && is_space(c as u8))
        .parse::<f64>()
        .ok()
}

pub fn str_to_number(text: &[u8]) -> Option<Number> {
    if let Some(value) = str_to_int(text) {
        return Some(Number::Int(value));
    }

    str_to_float(text).map(Number::Float)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Mod,
    Pow,
    Div,
    IntDiv,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    Negate,
    BitNot,
}

pub fn float_to_exact_int(value: f64) -> Option<i64> {
    let floored = value.floor();
    if floored != value {
        return None;
    }
    if floored >= -(i64::MIN as f64) || floored < i64::MIN as f64 {
        return None;
    }
    Some(floored as i64)
}

fn to_exact_int(value: Number) -> Option<i64> {
    match value {
        Number::Int(int) => Some(int),
        Number::Float(float) => float_to_exact_int(float),
    }
}

fn as_float(value: Number) -> f64 {
    match value {
        Number::Int(int) => int as f64,
        Number::Float(float) => float,
    }
}

pub fn shift_left(value: i64, by: i64) -> i64 {
    if by < 0 {
        if by <= -64 {
            0
        } else {
            ((value as u64) >> (-by) as u32) as i64
        }
    } else if by >= 64 {
        0
    } else {
        ((value as u64) << by as u32) as i64
    }
}

fn int_mod(a: i64, b: i64) -> i64 {
    if b == -1 {
        return 0;
    }
    let mut remainder = a % b;
    if remainder != 0 && (remainder ^ b) < 0 {
        remainder += b;
    }
    remainder
}

fn int_div(a: i64, b: i64) -> i64 {
    if b == -1 {
        return 0i64.wrapping_sub(a);
    }
    let mut quotient = a / b;
    if (a ^ b) < 0 && a % b != 0 {
        quotient -= 1;
    }
    quotient
}

fn float_mod(a: f64, b: f64) -> f64 {
    let mut remainder = a % b;
    if if remainder > 0.0 {
        b < 0.0
    } else {
        remainder < 0.0 && b > 0.0
    } {
        remainder += b;
    }
    remainder
}

fn float_pow(a: f64, b: f64) -> f64 {
    if b == 2.0 { a * a } else { a.powf(b) }
}

fn int_arith(op: ArithOp, a: i64, b: i64) -> i64 {
    match op {
        ArithOp::Add => a.wrapping_add(b),
        ArithOp::Sub => a.wrapping_sub(b),
        ArithOp::Mul => a.wrapping_mul(b),
        ArithOp::Mod => int_mod(a, b),
        ArithOp::IntDiv => int_div(a, b),
        ArithOp::BitAnd => a & b,
        ArithOp::BitOr => a | b,
        ArithOp::BitXor => a ^ b,
        ArithOp::ShiftLeft => shift_left(a, b),
        ArithOp::ShiftRight => shift_left(a, 0i64.wrapping_sub(b)),
        ArithOp::Negate => 0i64.wrapping_sub(a),
        ArithOp::BitNot => !a,
        ArithOp::Pow | ArithOp::Div => unreachable!(),
    }
}

fn float_arith(op: ArithOp, a: f64, b: f64) -> f64 {
    match op {
        ArithOp::Add => a + b,
        ArithOp::Sub => a - b,
        ArithOp::Mul => a * b,
        ArithOp::Div => a / b,
        ArithOp::Pow => float_pow(a, b),
        ArithOp::IntDiv => (a / b).floor(),
        ArithOp::Negate => -a,
        ArithOp::Mod => float_mod(a, b),
        _ => unreachable!(),
    }
}

fn is_bitwise(op: ArithOp) -> bool {
    matches!(
        op,
        ArithOp::BitAnd
            | ArithOp::BitOr
            | ArithOp::BitXor
            | ArithOp::ShiftLeft
            | ArithOp::ShiftRight
            | ArithOp::BitNot
    )
}

pub fn valid_op(op: ArithOp, a: Number, b: Number) -> bool {
    if is_bitwise(op) {
        return to_exact_int(a).is_some() && to_exact_int(b).is_some();
    }
    if matches!(op, ArithOp::Div | ArithOp::IntDiv | ArithOp::Mod) {
        return as_float(b) != 0.0;
    }
    true
}

pub fn raw_arith(op: ArithOp, a: Number, b: Number) -> Number {
    if is_bitwise(op) {
        let (Some(x), Some(y)) = (to_exact_int(a), to_exact_int(b)) else {
            unreachable!()
        };
        return Number::Int(int_arith(op, x, y));
    }
    if matches!(op, ArithOp::Div | ArithOp::Pow) {
        return Number::Float(float_arith(op, as_float(a), as_float(b)));
    }
    if let (Number::Int(x), Number::Int(y)) = (a, b) {
        return Number::Int(int_arith(op, x, y));
    }
    Number::Float(float_arith(op, as_float(a), as_float(b)))
}

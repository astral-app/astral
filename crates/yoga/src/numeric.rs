pub const UNDEFINED: f32 = f32::NAN;

pub fn is_undefined(value: f32) -> bool {
    value.is_nan()
}

pub fn is_defined(value: f32) -> bool {
    !value.is_nan()
}

pub fn is_infinite(value: f32) -> bool {
    value.is_infinite()
}

pub fn max_or_defined(a: f32, b: f32) -> f32 {
    if is_defined(a) && is_defined(b) {
        return a.max(b);
    }
    if is_undefined(a) { b } else { a }
}

pub fn min_or_defined(a: f32, b: f32) -> f32 {
    if is_defined(a) && is_defined(b) {
        return a.min(b);
    }
    if is_undefined(a) { b } else { a }
}

pub fn inexact_equals(a: f32, b: f32) -> bool {
    if is_defined(a) && is_defined(b) {
        return (a - b).abs() < 0.0001;
    }
    is_undefined(a) && is_undefined(b)
}

pub fn inexact_equals_f64(a: f64, b: f64) -> bool {
    if !a.is_nan() && !b.is_nan() {
        return (a - b).abs() < 0.0001;
    }
    a.is_nan() && b.is_nan()
}

pub fn optional_equals(a: f32, b: f32) -> bool {
    a == b || (is_undefined(a) && is_undefined(b))
}

pub fn optional_at_least(a: f32, b: f32) -> bool {
    a > b || optional_equals(a, b)
}

pub fn optional_at_most(a: f32, b: f32) -> bool {
    a < b || optional_equals(a, b)
}

pub fn or_default(value: f32, fallback: f32) -> f32 {
    if is_undefined(value) { fallback } else { value }
}

pub fn cpp_max(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

pub fn cpp_min(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

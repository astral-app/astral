use crate::text::Str;
use std::cell::RefCell;
use std::fmt::Write;
use std::rc::Rc;

use crate::load::Proto;
use crate::table::Table;
use crate::vm::{Coroutine, Error, Vm};

pub type TableRef = Rc<RefCell<Table>>;
pub type NativeFn = dyn Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error>;

pub enum Upvalue {
    Open(usize, usize),
    Closed(Value),
}

pub struct Closure {
    pub proto: Rc<Proto>,
    pub upvalues: Vec<Rc<RefCell<Upvalue>>>,
}

const USERDATA_ALIGNMENT: usize = 16;

pub struct Userdata {
    data: *mut u8,
    size: usize,
    pub meta: RefCell<Option<TableRef>>,
    pub user_values: RefCell<Vec<Value>>,
}

impl Userdata {
    pub fn new(size: usize, user_values: usize) -> Userdata {
        let layout = Userdata::layout(size);
        let data = unsafe { std::alloc::alloc_zeroed(layout) };

        if data.is_null() {
            std::alloc::handle_alloc_error(layout);
        }

        Userdata {
            data,
            size,
            meta: RefCell::new(None),
            user_values: RefCell::new(vec![Value::Nil; user_values]),
        }
    }

    fn layout(size: usize) -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(size.max(1), USERDATA_ALIGNMENT)
            .expect("userdata layout")
    }

    pub fn data(&self) -> *mut u8 {
        self.data
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

impl Drop for Userdata {
    fn drop(&mut self) {
        unsafe { std::alloc::dealloc(self.data, Userdata::layout(self.size)) };
    }
}

pub type QuickFn = dyn Fn(&mut Vm, usize, usize) -> Result<usize, Error>;

pub const FALLBACK: usize = usize::MAX;

pub struct Native {
    pub name: &'static str,
    pub call: Box<NativeFn>,
    pub quick: Option<Box<QuickFn>>,
}

#[derive(Clone, Default)]
#[repr(C, u8)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Str),
    Table(TableRef),
    Lua(Rc<Closure>),
    Native(Rc<Native>),
    Thread(Rc<RefCell<Coroutine>>),
    Userdata(Rc<Userdata>),
    LightUserdata(usize),
}

const _: () = assert!(size_of::<Value>() == 16);

impl Value {
    #[inline(always)]
    pub(crate) fn is_scalar(&self) -> bool {
        matches!(
            self,
            Value::Nil | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::LightUserdata(_)
        )
    }

    #[inline(always)]
    pub(crate) fn copy_scalar_into(&self, target: &mut Value) -> bool {
        if !self.is_scalar() || !target.is_scalar() {
            return false;
        }

        let words = std::mem::size_of::<Value>() / 8;
        unsafe {
            std::ptr::copy(
                self as *const Value as *const u64,
                target as *mut Value as *mut u64,
                words,
            );
        }
        true
    }

    #[inline(always)]
    pub(crate) fn release(self) {
        match self {
            Value::Str(text) => drop(text),
            Value::Table(table) => drop(table),
            Value::Lua(closure) => drop(closure),
            Value::Native(native) => drop(native),
            Value::Thread(thread) => drop(thread),
            Value::Userdata(userdata) => drop(userdata),
            Value::Nil
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::LightUserdata(_) => {}
        }
    }

    #[inline(always)]
    pub(crate) fn duplicate(&self) -> Value {
        let start = self as *const Value as *const u8;
        unsafe {
            if !self.is_scalar() {
                let payload = start.add(std::mem::align_of::<Value>()) as *const *mut usize;
                let strong = *payload;
                *strong = (*strong).wrapping_add(1);
            }
            let mut copy = std::mem::MaybeUninit::<Value>::uninit();
            std::ptr::copy_nonoverlapping(
                start as *const u64,
                copy.as_mut_ptr() as *mut u64,
                std::mem::size_of::<Value>() / 8,
            );
            copy.assume_init()
        }
    }

    #[inline(always)]
    pub(crate) fn store(&mut self, value: Value) {
        if self.is_scalar() {
            unsafe { std::ptr::write(self, value) }
        } else {
            std::mem::replace(self, value).release();
        }
    }

    pub fn str(text: &str) -> Value {
        Value::Str(Str::from(text.as_bytes()))
    }

    pub fn bytes(bytes: &[u8]) -> Value {
        Value::Str(Str::from(bytes))
    }

    pub fn native(
        name: &'static str,
        call: impl Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
    ) -> Value {
        Value::Native(Rc::new(Native {
            name,
            call: Box::new(call),
            quick: None,
        }))
    }

    pub fn native_with_quick(
        name: &'static str,
        call: impl Fn(&mut Vm, Vec<Value>) -> Result<Vec<Value>, Error> + 'static,
        quick: impl Fn(&mut Vm, usize, usize) -> Result<usize, Error> + 'static,
    ) -> Value {
        Value::Native(Rc::new(Native {
            name,
            call: Box::new(call),
            quick: Some(Box::new(quick)),
        }))
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Float(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            Value::Lua(_) | Value::Native(_) => "function",
            Value::Thread(_) => "thread",
            Value::Userdata(_) | Value::LightUserdata(_) => "userdata",
        }
    }

    pub fn identity(&self) -> usize {
        match self {
            Value::Table(table) => Rc::as_ptr(table) as *const u8 as usize,
            Value::Lua(closure) => Rc::as_ptr(closure) as *const u8 as usize,
            Value::Native(native) => Rc::as_ptr(native) as *const u8 as usize,
            Value::Str(string) => Str::as_ptr(string) as usize,
            Value::Thread(thread) => Rc::as_ptr(thread) as *const u8 as usize,
            Value::Userdata(userdata) => userdata.data() as usize,
            Value::LightUserdata(address) => *address,
            _ => 0,
        }
    }

    pub fn raw_equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(left), Value::Bool(right)) => left == right,
            (Value::Int(left), Value::Int(right)) => left == right,
            (Value::Float(left), Value::Float(right)) => left == right,
            (Value::Int(int), Value::Float(float)) | (Value::Float(float), Value::Int(int)) => {
                float_equals_int(*float, *int)
            }
            (Value::Str(left), Value::Str(right)) => left == right,
            (Value::Table(left), Value::Table(right)) => Rc::ptr_eq(left, right),
            (Value::Lua(left), Value::Lua(right)) => Rc::ptr_eq(left, right),
            (Value::Native(left), Value::Native(right)) => Rc::ptr_eq(left, right),
            (Value::Thread(left), Value::Thread(right)) => Rc::ptr_eq(left, right),
            (Value::Userdata(left), Value::Userdata(right)) => Rc::ptr_eq(left, right),
            (Value::LightUserdata(left), Value::LightUserdata(right)) => left == right,
            _ => false,
        }
    }

    pub fn to_number(&self) -> Option<Value> {
        match self {
            Value::Int(_) | Value::Float(_) => Some(self.clone()),
            Value::Str(text) => parse_number(text),
            _ => None,
        }
    }

    pub fn to_float(&self) -> Option<f64> {
        match self.to_number()? {
            Value::Int(int) => Some(int as f64),
            Value::Float(float) => Some(float),
            _ => None,
        }
    }

    pub fn to_integer(&self) -> Option<i64> {
        match self.to_number()? {
            Value::Int(int) => Some(int),
            Value::Float(float) => float_to_int(float),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<Str> {
        match self {
            Value::Str(text) => Some(text.clone()),
            Value::Int(_) | Value::Float(_) => Some(Str::from(number_text(self).as_bytes())),
            _ => None,
        }
    }
}

pub fn float_equals_int(float: f64, int: i64) -> bool {
    float_to_int(float) == Some(int)
}

pub fn float_to_int(float: f64) -> Option<i64> {
    if float.fract() == 0.0
        && (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&float)
    {
        Some(float as i64)
    } else {
        None
    }
}

pub fn format_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }

    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }

    let short = format_g(value, 15, false);

    let mut text = if short.parse::<f64>().ok() == Some(value) {
        short
    } else {
        format_g(value, 17, false)
    };

    if !text.contains(['.', 'e', 'n', 'i']) {
        text.push_str(".0");
    }

    text
}

pub fn format_g(value: f64, precision: usize, alternate: bool) -> String {
    let precision = precision.max(1);

    if value == 0.0 {
        let zero = if value.is_sign_negative() { "-0" } else { "0" };
        return if alternate {
            format!("{zero}.{}", "0".repeat(precision - 1))
        } else {
            zero.to_owned()
        };
    }

    let exponent = format!("{:.*e}", precision - 1, value);
    let (mantissa, power) = exponent.split_once('e').unwrap_or((&exponent, "0"));
    let power: i32 = power.parse().unwrap_or(0);

    if power < -4 || power >= precision as i32 {
        let mantissa = if alternate {
            mantissa.to_owned()
        } else {
            trim_zeros(mantissa)
        };

        let sign = if power < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", power.abs());
    }

    let decimals = (precision as i32 - 1 - power).max(0) as usize;
    let fixed = format!("{value:.decimals$}");

    if alternate { fixed } else { trim_zeros(&fixed) }
}

fn trim_zeros(text: &str) -> String {
    if !text.contains('.') {
        return text.to_owned();
    }

    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn number_text(value: &Value) -> String {
    match value {
        Value::Int(int) => int.to_string(),
        Value::Float(float) => format_float(*float),
        _ => String::new(),
    }
}

pub fn parse_number(text: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(text)
        .ok()?
        .trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);

    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };

    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return parse_hex_float(hex, negative);
        }

        let mut value: u64 = 0;

        for digit in hex.bytes() {
            value = value
                .wrapping_mul(16)
                .wrapping_add(u64::from((digit as char).to_digit(16)?));
        }

        let value = value as i64;
        return Some(Value::Int(if negative {
            value.wrapping_neg()
        } else {
            value
        }));
    }

    if body.is_empty() || body.starts_with(['+', '-']) {
        return None;
    }

    if body.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(int) = text.parse::<i64>()
    {
        return Some(Value::Int(int));
    }

    let lowered = body.to_ascii_lowercase();

    if lowered.contains("inf")
        || lowered.contains("nan")
        || body.ends_with(['e', 'E', '.']) && body == "."
    {
        return None;
    }

    if !body
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        return None;
    }

    text.parse::<f64>().ok().map(Value::Float)
}

fn parse_hex_float(hex: &str, negative: bool) -> Option<Value> {
    let (mantissa, exponent) = match hex.find(['p', 'P']) {
        Some(at) => (&hex[..at], hex[at + 1..].parse::<i32>().ok()?),
        None => (hex, 0),
    };

    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));

    if whole.is_empty() && fraction.is_empty() {
        return None;
    }

    let mut value = 0.0f64;

    for digit in whole.chars() {
        value = value * 16.0 + f64::from(digit.to_digit(16)?);
    }

    let mut scale = 1.0 / 16.0;

    for digit in fraction.chars() {
        value += f64::from(digit.to_digit(16)?) * scale;
        scale /= 16.0;
    }

    let value = value * 2f64.powi(exponent);

    Some(Value::Float(if negative { -value } else { value }))
}

pub fn quote(bytes: &[u8]) -> String {
    let mut out = String::from("\"");

    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\\n"),
            b'\r' => out.push_str("\\r"),
            0 => {
                if bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
                    out.push_str("\\000");
                } else {
                    out.push_str("\\0");
                }
            }
            byte if byte.is_ascii_control() => {
                let _ = write!(out, "\\{byte}");
            }
            byte => out.push(*byte as char),
        }
    }

    out.push('"');
    out
}

use crate::value::Kind;
use std::cell::Cell;
use std::rc::Rc;

use crate::base::{argument, bad_argument, check_integer, check_number, expected};
use crate::randomness::{chosen_start, system_start};
use crate::value::{Value, float_to_int};
use crate::vm::{Error, Vm, floor_mod_float};

fn float_of(arguments: &[Value], index: usize, function: &str) -> Result<f64, Error> {
    match check_number(arguments, index, function)?.kind() {
        Kind::Int(int) => Ok(int as f64),
        Kind::Float(float) => Ok(float),
        _ => Err(expected(arguments, index, function, "number")),
    }
}

fn integer_or_float(value: f64) -> Value {
    match float_to_int(value) {
        Some(int) => Value::Int(int),
        None => Value::Float(value),
    }
}

fn unary(name: &'static str, operation: fn(f64) -> f64) -> Value {
    Value::native(name, move |_, arguments| {
        Ok(vec![Value::Float(operation(float_of(
            &arguments, 0, name,
        )?))])
    })
}

fn rounding(name: &'static str, operation: fn(f64) -> f64) -> Value {
    Value::native(name, move |_, arguments| {
        Ok(vec![match check_number(&arguments, 0, name)?.kind() {
            Kind::Int(int) => Value::Int(int),
            Kind::Float(float) => integer_or_float(operation(float)),
            _ => Value::Nil,
        }])
    })
}

fn extreme(name: &'static str, pick_greater: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        if arguments.is_empty() {
            return Err(bad_argument(0, name, "value expected"));
        }

        let mut best = check_number(&arguments, 0, name)?;

        for index in 1..arguments.len() {
            let candidate = check_number(&arguments, index, name)?;

            let better = if pick_greater {
                vm.less_than(&best, &candidate)?
            } else {
                vm.less_than(&candidate, &best)?
            };

            if better {
                best = candidate;
            }
        }

        Ok(vec![best])
    })
}

fn bits(name: &'static str, operation: fn(i64) -> u32) -> Value {
    Value::native(name, move |_, arguments| {
        let value = check_integer(&arguments, 0, name)?;
        Ok(vec![Value::Int(i64::from(operation(value)))])
    })
}

fn divide(name: &'static str, operation: fn(i64, i64) -> i64) -> Value {
    Value::native(name, move |_, arguments| {
        let left = check_integer(&arguments, 0, name)?;
        let right = check_integer(&arguments, 1, name)?;
        Ok(vec![Value::Int(operation(left, right))])
    })
}

const EXPONENT_BIAS: i64 = 1022;
const EXPONENT_MASK: u64 = 0x7ff;
const MANTISSA_BITS: u32 = 52;
const SUBNORMAL_SHIFT: i64 = 64;
const LARGEST_STEP: i64 = 1000;

fn frexp(value: f64) -> (f64, i64) {
    if value == 0.0 || !value.is_finite() {
        return (value, 0);
    }

    let exponent = (value.to_bits() >> MANTISSA_BITS) & EXPONENT_MASK;

    if exponent == 0 {
        let (fraction, exponent) = frexp(value * 2f64.powi(SUBNORMAL_SHIFT as i32));
        return (fraction, exponent - SUBNORMAL_SHIFT);
    }

    let cleared = value.to_bits() & !(EXPONENT_MASK << MANTISSA_BITS);
    let fraction = f64::from_bits(cleared | (EXPONENT_BIAS as u64) << MANTISSA_BITS);
    (fraction, exponent as i64 - EXPONENT_BIAS)
}

fn ldexp(fraction: f64, exponent: i64) -> f64 {
    let mut value = fraction;
    let mut left = exponent.clamp(-3 * LARGEST_STEP, 3 * LARGEST_STEP);

    while left != 0 {
        let step = left.clamp(-LARGEST_STEP, LARGEST_STEP);
        value *= 2f64.powi(step as i32);
        left -= step;
    }

    value
}

pub(crate) struct Xoshiro {
    state: [Cell<u64>; 4],
}

impl Xoshiro {
    pub(crate) fn seeded(seed: u64, extra: u64) -> Xoshiro {
        let generator = Xoshiro {
            state: [
                Cell::new(seed),
                Cell::new(0xff),
                Cell::new(extra),
                Cell::new(0),
            ],
        };

        for _ in 0..16 {
            generator.next();
        }

        generator
    }

    fn reseed(&self, seed: u64, extra: u64) {
        let fresh = Xoshiro::seeded(seed, extra);

        for (slot, value) in self.state.iter().zip(fresh.state.iter()) {
            slot.set(value.get());
        }
    }

    pub(crate) fn next(&self) -> u64 {
        let s = &self.state;
        let result = s[1].get().wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1].get() << 17;
        s[2].set(s[2].get() ^ s[0].get());
        s[3].set(s[3].get() ^ s[1].get());
        s[1].set(s[1].get() ^ s[2].get());
        s[0].set(s[0].get() ^ s[3].get());
        s[2].set(s[2].get() ^ t);
        s[3].set(s[3].get().rotate_left(45));
        result
    }
}

fn project(random: u64, low: i64, high: i64, generator: &Xoshiro) -> i64 {
    let span = (high as u64).wrapping_sub(low as u64);
    let limit = u64::MAX.checked_shr(span.leading_zeros()).unwrap_or(0);
    let mut value = random & limit;

    while value > span {
        value = generator.next() & limit;
    }

    low.wrapping_add(value as i64)
}

pub fn install(vm: &mut Vm) {
    let library = vm.new_table();
    let generator = Rc::new(Xoshiro::seeded(
        chosen_start().unwrap_or_else(system_start),
        0,
    ));
    let reseeder = generator.clone();

    let entries: Vec<(&'static str, Value)> = vec![
        ("pi", Value::Float(std::f64::consts::PI)),
        ("huge", Value::Float(f64::INFINITY)),
        ("maxinteger", Value::Int(i64::MAX)),
        ("mininteger", Value::Int(i64::MIN)),
        ("sqrt", unary("sqrt", f64::sqrt)),
        ("sin", unary("sin", f64::sin)),
        ("cos", unary("cos", f64::cos)),
        ("tan", unary("tan", f64::tan)),
        ("asin", unary("asin", f64::asin)),
        ("acos", unary("acos", f64::acos)),
        ("exp", unary("exp", f64::exp)),
        ("floor", rounding("floor", f64::floor)),
        ("ceil", rounding("ceil", f64::ceil)),
        ("max", extreme("max", true)),
        ("min", extreme("min", false)),
        ("round", rounding("round", f64::round)),
        ("trunc", rounding("trunc", f64::trunc)),
        ("cbrt", unary("cbrt", f64::cbrt)),
        ("deg", unary("deg", |x| x * (180.0 / std::f64::consts::PI))),
        ("rad", unary("rad", |x| x * (std::f64::consts::PI / 180.0))),
        ("inf", Value::Float(f64::INFINITY)),
        ("clz", bits("clz", i64::leading_zeros)),
        ("ctz", bits("ctz", i64::trailing_zeros)),
        ("popcnt", bits("popcnt", i64::count_ones)),
        (
            "sdiv",
            divide("sdiv", |a, b| {
                a.checked_div(b).unwrap_or(if b == 0 { 0 } else { a })
            }),
        ),
        (
            "smod",
            divide("smod", |a, b| {
                a.checked_rem(b).unwrap_or(if b == 0 { a } else { 0 })
            }),
        ),
        (
            "udiv",
            divide("udiv", |a, b| {
                (a as u64).checked_div(b as u64).unwrap_or(0) as i64
            }),
        ),
        (
            "umod",
            divide("umod", |a, b| {
                (a as u64).checked_rem(b as u64).unwrap_or(a as u64) as i64
            }),
        ),
        (
            "hypot",
            Value::native("hypot", |_, arguments| {
                let x = float_of(&arguments, 0, "hypot")?;
                let y = float_of(&arguments, 1, "hypot")?;
                Ok(vec![Value::Float(x.hypot(y))])
            }),
        ),
        (
            "isnan",
            Value::native("isnan", |_, arguments| {
                let value = argument(&arguments, 0).float();
                Ok(vec![Value::Bool(value.is_some_and(f64::is_nan))])
            }),
        ),
        (
            "frexp",
            Value::native("frexp", |_, arguments| {
                let (fraction, exponent) = frexp(float_of(&arguments, 0, "frexp")?);
                Ok(vec![Value::Float(fraction), Value::Int(exponent)])
            }),
        ),
        (
            "ldexp",
            Value::native("ldexp", |_, arguments| {
                let fraction = float_of(&arguments, 0, "ldexp")?;
                let exponent = check_integer(&arguments, 1, "ldexp")?;
                Ok(vec![Value::Float(ldexp(fraction, exponent))])
            }),
        ),
        (
            "abs",
            Value::native("abs", |_, arguments| {
                Ok(vec![match check_number(&arguments, 0, "abs")?.kind() {
                    Kind::Int(int) => Value::Int(int.wrapping_abs()),
                    Kind::Float(float) => Value::Float(float.abs()),
                    _ => Value::Nil,
                }])
            }),
        ),
        (
            "atan",
            Value::native("atan", |_, arguments| {
                let y = float_of(&arguments, 0, "atan")?;
                let x = match arguments.get(1).filter(|value| !value.is_nil()) {
                    None => 1.0,
                    _ => float_of(&arguments, 1, "atan")?,
                };
                Ok(vec![Value::Float(y.atan2(x))])
            }),
        ),
        (
            "log",
            Value::native("log", |_, arguments| {
                let x = float_of(&arguments, 0, "log")?;
                let result = match arguments.get(1).filter(|value| !value.is_nil()) {
                    None => x.ln(),
                    _ => {
                        let base = float_of(&arguments, 1, "log")?;
                        if base == 2.0 {
                            x.log2()
                        } else if base == 10.0 {
                            x.log10()
                        } else {
                            x.ln() / base.ln()
                        }
                    }
                };
                Ok(vec![Value::Float(result)])
            }),
        ),
        (
            "fmod",
            Value::native("fmod", |_, arguments| {
                match (
                    (check_number(&arguments, 0, "fmod")?).kind(),
                    (check_number(&arguments, 1, "fmod")?).kind(),
                ) {
                    (Kind::Int(a), Kind::Int(b)) => {
                        if b == 0 {
                            return Err(bad_argument(1, "fmod", "zero"));
                        }
                        Ok(vec![Value::Int(if b == -1 { 0 } else { a % b })])
                    }
                    (a, b) => {
                        let (a, b) = (a.to_float().unwrap_or(0.0), b.to_float().unwrap_or(0.0));
                        Ok(vec![Value::Float(a % b)])
                    }
                }
            }),
        ),
        (
            "modf",
            Value::native("modf", |_, arguments| {
                if let Kind::Int(whole) = argument(&arguments, 0).kind() {
                    return Ok(vec![Value::Int(whole), Value::Float(0.0)]);
                }

                let x = float_of(&arguments, 0, "modf")?;
                let whole = if x.is_infinite() { x } else { x.trunc() };
                let fraction = if x.is_infinite() { 0.0 } else { x - whole };
                Ok(vec![Value::Float(whole), Value::Float(fraction)])
            }),
        ),
        (
            "tointeger",
            Value::native("tointeger", |_, arguments| {
                Ok(vec![match (argument(&arguments, 0)).kind() {
                    Kind::Int(int) => Value::Int(int),
                    Kind::Float(float) => float_to_int(float).map_or(Value::Nil, Value::Int),
                    Kind::Str(text) => match crate::value::parse_number(&text)
                        .as_ref()
                        .map(|value| value.kind())
                    {
                        Some(Kind::Int(int)) => Value::Int(int),
                        Some(Kind::Float(float)) => {
                            float_to_int(float).map_or(Value::Nil, Value::Int)
                        }
                        _ => Value::Nil,
                    },
                    _ => Value::Nil,
                }])
            }),
        ),
        (
            "type",
            Value::native("type", |_, arguments| {
                if arguments.is_empty() {
                    return Err(bad_argument(0, "type", "value expected"));
                }
                Ok(vec![match (argument(&arguments, 0)).kind() {
                    Kind::Int(_) => Value::str("integer"),
                    Kind::Float(_) => Value::str("float"),
                    _ => Value::Nil,
                }])
            }),
        ),
        (
            "ult",
            Value::native("ult", |_, arguments| {
                let a = check_integer(&arguments, 0, "ult")?;
                let b = check_integer(&arguments, 1, "ult")?;
                Ok(vec![Value::Bool((a as u64) < (b as u64))])
            }),
        ),
        (
            "random",
            Value::native("random", move |_, arguments| {
                let random = generator.next();
                let (low, high) = match arguments.len() {
                    0 => {
                        return Ok(vec![Value::Float(
                            (random >> 11) as f64 * (0.5 / (1u64 << 52) as f64),
                        )]);
                    }
                    1 => {
                        let high = check_integer(&arguments, 0, "random")?;
                        if high == 0 {
                            return Ok(vec![Value::Int(random as i64)]);
                        }
                        (1, high)
                    }
                    2 => (
                        check_integer(&arguments, 0, "random")?,
                        check_integer(&arguments, 1, "random")?,
                    ),
                    _ => return Err(Error::message("wrong number of arguments")),
                };
                if low > high {
                    return Err(bad_argument(0, "random", "interval is empty"));
                }
                Ok(vec![Value::Int(project(random, low, high, &generator))])
            }),
        ),
        (
            "randomseed",
            Value::native("randomseed", move |_, arguments| {
                let (seed, extra) = match arguments.len() {
                    0 => match chosen_start() {
                        Some(start) => (start as i64, 0),
                        None => (system_start() as i64, reseeder.next() as i64),
                    },
                    1 => (check_integer(&arguments, 0, "randomseed")?, 0),
                    _ if arguments[1].is_nil() => (check_integer(&arguments, 0, "randomseed")?, 0),
                    _ => (
                        check_integer(&arguments, 0, "randomseed")?,
                        check_integer(&arguments, 1, "randomseed")?,
                    ),
                };
                reseeder.reseed(seed as u64, extra as u64);
                Ok(vec![Value::Int(seed), Value::Int(extra)])
            }),
        ),
    ];

    {
        let mut table = library.borrow_mut();

        for (name, value) in entries {
            if let Some(intrinsic) = crate::jit::Intrinsic::named(name) {
                vm.intrinsics.push((value.clone(), intrinsic));
            }

            table.set_str(name, value);
        }
    }

    for (alias, name) in [("atan2", "atan"), ("rand", "random")] {
        let function = library.borrow().get_str(name);
        library.borrow_mut().set_str(alias, function);
    }

    let _ = floor_mod_float;
    vm.set_global("math", Value::Table(library));
}

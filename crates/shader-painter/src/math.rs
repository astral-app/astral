use std::rc::Rc;

use naga::{BinaryOperator, MathFunction, RelationalFunction, ScalarKind, UnaryOperator};

use crate::value::{MIXED, Number, Value};

type Joined = Result<Number, String>;

fn float(change: impl Fn(f32) -> f32) -> impl Fn(Number) -> Joined {
    move |number| Ok(Number::Float(change(number.float()?)))
}

fn floats(join: impl Fn(f32, f32) -> f32) -> impl Fn(Number, Number) -> Joined {
    move |left, right| Ok(Number::Float(join(left.float()?, right.float()?)))
}

fn arithmetic(
    left: Number,
    right: Number,
    on_floats: fn(f32, f32) -> f32,
    on_ints: fn(i32, i32) -> i32,
    on_whole: fn(u32, u32) -> u32,
) -> Joined {
    match (left, right) {
        (Number::Float(left), Number::Float(right)) => Ok(Number::Float(on_floats(left, right))),
        (Number::Int(left), Number::Int(right)) => Ok(Number::Int(on_ints(left, right))),
        (Number::Whole(left), Number::Whole(right)) => Ok(Number::Whole(on_whole(left, right))),
        _ => Err(MIXED.to_owned()),
    }
}

fn bits(
    left: Number,
    right: Number,
    on_flags: fn(bool, bool) -> bool,
    on_whole: fn(u32, u32) -> u32,
) -> Joined {
    match (left, right) {
        (Number::Flag(left), Number::Flag(right)) => Ok(Number::Flag(on_flags(left, right))),
        (Number::Int(left), Number::Int(right)) => Ok(Number::Int(
            on_whole(left.cast_unsigned(), right.cast_unsigned()).cast_signed(),
        )),
        (Number::Whole(left), Number::Whole(right)) => Ok(Number::Whole(on_whole(left, right))),
        _ => Err(MIXED.to_owned()),
    }
}

fn shifted(left: Number, right: Number, is_left: bool) -> Joined {
    let Number::Whole(by) = right else {
        return Err(MIXED.to_owned());
    };

    match (left, is_left) {
        (Number::Int(value), true) => Ok(Number::Int(value.wrapping_shl(by))),
        (Number::Int(value), false) => Ok(Number::Int(value.wrapping_shr(by))),
        (Number::Whole(value), true) => Ok(Number::Whole(value.wrapping_shl(by))),
        (Number::Whole(value), false) => Ok(Number::Whole(value.wrapping_shr(by))),
        _ => Err(MIXED.to_owned()),
    }
}

fn compared(left: Number, right: Number, is_so: fn(Option<std::cmp::Ordering>) -> bool) -> Joined {
    let order = match (left, right) {
        (Number::Float(left), Number::Float(right)) => left.partial_cmp(&right),
        (Number::Int(left), Number::Int(right)) => Some(left.cmp(&right)),
        (Number::Whole(left), Number::Whole(right)) => Some(left.cmp(&right)),
        (Number::Flag(left), Number::Flag(right)) => Some(left.cmp(&right)),
        _ => return Err(MIXED.to_owned()),
    };

    Ok(Number::Flag(is_so(order)))
}

fn joined(operator: BinaryOperator, left: Number, right: Number) -> Joined {
    use std::cmp::Ordering::{Equal, Greater, Less};

    match operator {
        BinaryOperator::Add => arithmetic(
            left,
            right,
            |left, right| left + right,
            i32::wrapping_add,
            u32::wrapping_add,
        ),
        BinaryOperator::Subtract => arithmetic(
            left,
            right,
            |left, right| left - right,
            i32::wrapping_sub,
            u32::wrapping_sub,
        ),
        BinaryOperator::Multiply => arithmetic(
            left,
            right,
            |left, right| left * right,
            i32::wrapping_mul,
            u32::wrapping_mul,
        ),
        BinaryOperator::Divide => arithmetic(
            left,
            right,
            |left, right| left / right,
            |left, right| left.checked_div(right).unwrap_or(left),
            |left, right| left.checked_div(right).unwrap_or(left),
        ),
        BinaryOperator::Modulo => arithmetic(
            left,
            right,
            |left, right| left % right,
            |left, right| left.checked_rem(right).unwrap_or(0),
            |left, right| left.checked_rem(right).unwrap_or(0),
        ),
        BinaryOperator::Equal => compared(left, right, |order| order == Some(Equal)),
        BinaryOperator::NotEqual => compared(left, right, |order| order != Some(Equal)),
        BinaryOperator::Less => compared(left, right, |order| order == Some(Less)),
        BinaryOperator::LessEqual => {
            compared(left, right, |order| matches!(order, Some(Less | Equal)))
        }
        BinaryOperator::Greater => compared(left, right, |order| order == Some(Greater)),
        BinaryOperator::GreaterEqual => {
            compared(left, right, |order| matches!(order, Some(Greater | Equal)))
        }
        BinaryOperator::And | BinaryOperator::LogicalAnd => bits(
            left,
            right,
            |left, right| left & right,
            |left, right| left & right,
        ),
        BinaryOperator::InclusiveOr | BinaryOperator::LogicalOr => bits(
            left,
            right,
            |left, right| left | right,
            |left, right| left | right,
        ),
        BinaryOperator::ExclusiveOr => bits(
            left,
            right,
            |left, right| left ^ right,
            |left, right| left ^ right,
        ),
        BinaryOperator::ShiftLeft => shifted(left, right, true),
        BinaryOperator::ShiftRight => shifted(left, right, false),
    }
}

fn sum(values: &Value) -> Result<f32, String> {
    values.numbers()?.iter().map(|number| number.float()).sum()
}

fn dot(left: &Value, right: &Value) -> Result<f32, String> {
    sum(&left.with(right, &floats(|left, right| left * right))?)
}

fn length(value: &Value) -> Result<f32, String> {
    dot(value, value).map(f32::sqrt)
}

fn scaled(value: &Value, by: f32) -> Result<Value, String> {
    value.each(float(|number| number * by))
}

fn added(left: &Value, right: &Value) -> Result<Value, String> {
    left.with(right, &floats(|left, right| left + right))
}

fn transposed(columns: &[Value]) -> Result<Value, String> {
    let rows = columns
        .first()
        .map_or(Ok(0), |column| column.numbers().map(<[Number]>::len))?;
    let turned: Result<Vec<Value>, String> = (0..rows)
        .map(|row| {
            let numbers: Result<Vec<Number>, String> = columns
                .iter()
                .map(|column| column.part(row).one())
                .collect();

            numbers.map(|numbers| Value::few(&numbers))
        })
        .collect();

    turned.map(|turned| Value::Many(Rc::new(turned)))
}

fn matrix_by_vector(columns: &[Value], vector: &Value) -> Result<Value, String> {
    let numbers = vector.numbers()?;
    let mut total = scaled(&columns[0], numbers[0].float()?)?;

    for (column, number) in columns.iter().zip(numbers).skip(1) {
        total = added(&total, &scaled(column, number.float()?)?)?;
    }

    Ok(total)
}

fn multiplied(left: &Value, right: &Value) -> Option<Result<Value, String>> {
    match (left, right) {
        (Value::Many(columns), Value::Few(..)) => Some(matrix_by_vector(columns, right)),
        (Value::Few(..), Value::Many(columns)) => Some(
            columns
                .iter()
                .map(|column| dot(left, column))
                .collect::<Result<Vec<f32>, String>>()
                .map(|numbers| Value::floats(&numbers)),
        ),
        (Value::Many(left), Value::Many(right)) => Some(
            right
                .iter()
                .map(|column| matrix_by_vector(left, column))
                .collect::<Result<Vec<Value>, String>>()
                .map(|columns| Value::Many(Rc::new(columns))),
        ),
        _ => None,
    }
}

pub fn binary(operator: BinaryOperator, left: &Value, right: &Value) -> Result<Value, String> {
    if operator == BinaryOperator::Multiply
        && let Some(product) = multiplied(left, right)
    {
        return product;
    }

    left.with(right, &|left, right| joined(operator, left, right))
}

pub fn unary(operator: UnaryOperator, value: &Value) -> Result<Value, String> {
    value.each(|number| match (operator, number) {
        (UnaryOperator::Negate, Number::Float(value)) => Ok(Number::Float(-value)),
        (UnaryOperator::Negate, Number::Int(value)) => Ok(Number::Int(value.wrapping_neg())),
        (UnaryOperator::LogicalNot, Number::Flag(value)) => Ok(Number::Flag(!value)),
        (UnaryOperator::BitwiseNot, Number::Int(value)) => Ok(Number::Int(!value)),
        (UnaryOperator::BitwiseNot, Number::Whole(value)) => Ok(Number::Whole(!value)),
        _ => Err(MIXED.to_owned()),
    })
}

pub fn relational(function: RelationalFunction, value: &Value) -> Result<Value, String> {
    let flags = || -> Result<Vec<bool>, String> {
        value
            .numbers()?
            .iter()
            .map(|number| number.flag())
            .collect()
    };

    match function {
        RelationalFunction::All => Ok(flags()?.into_iter().all(|flag| flag).into()),
        RelationalFunction::Any => Ok(flags()?.into_iter().any(|flag| flag).into()),
        RelationalFunction::IsNan => {
            value.each(|number| Ok(Number::Flag(number.float()?.is_nan())))
        }
        RelationalFunction::IsInf => {
            value.each(|number| Ok(Number::Flag(number.float()?.is_infinite())))
        }
    }
}

/// Turns numbers into another kind, by their worth.
pub fn converted(value: &Value, kind: ScalarKind) -> Result<Value, String> {
    value.each(|number| {
        Ok(match (kind, number) {
            (ScalarKind::Float, Number::Float(value)) => Number::Float(value),
            (ScalarKind::Float, Number::Int(value)) => Number::Float(value as f32),
            (ScalarKind::Float, Number::Whole(value)) => Number::Float(value as f32),
            (ScalarKind::Float, Number::Flag(value)) => Number::Float(f32::from(u8::from(value))),
            (ScalarKind::Sint, Number::Float(value)) => Number::Int(value as i32),
            (ScalarKind::Sint, Number::Int(value)) => Number::Int(value),
            (ScalarKind::Sint, Number::Whole(value)) => Number::Int(value.cast_signed()),
            (ScalarKind::Sint, Number::Flag(value)) => Number::Int(i32::from(value)),
            (ScalarKind::Uint, Number::Float(value)) => Number::Whole(value as u32),
            (ScalarKind::Uint, Number::Int(value)) => Number::Whole(value.cast_unsigned()),
            (ScalarKind::Uint, Number::Whole(value)) => Number::Whole(value),
            (ScalarKind::Uint, Number::Flag(value)) => Number::Whole(u32::from(value)),
            (ScalarKind::Bool, Number::Float(value)) => Number::Flag(value != 0.0),
            (ScalarKind::Bool, Number::Int(value)) => Number::Flag(value != 0),
            (ScalarKind::Bool, Number::Whole(value)) => Number::Flag(value != 0),
            (ScalarKind::Bool, Number::Flag(value)) => Number::Flag(value),
            _ => return Err(MIXED.to_owned()),
        })
    })
}

/// Reads the bits of numbers as another kind.
pub fn reread(value: &Value, kind: ScalarKind) -> Result<Value, String> {
    value.each(|number| {
        let bits = match number {
            Number::Float(value) => value.to_bits(),
            Number::Int(value) => value.cast_unsigned(),
            Number::Whole(value) => value,
            Number::Flag(_) => return Err(MIXED.to_owned()),
        };

        match kind {
            ScalarKind::Float => Ok(Number::Float(f32::from_bits(bits))),
            ScalarKind::Sint => Ok(Number::Int(bits.cast_signed())),
            ScalarKind::Uint => Ok(Number::Whole(bits)),
            _ => Err(MIXED.to_owned()),
        }
    })
}

fn least(left: Number, right: Number) -> Joined {
    arithmetic(left, right, f32::min, Ord::min, Ord::min)
}

fn most(left: Number, right: Number) -> Joined {
    arithmetic(left, right, f32::max, Ord::max, Ord::max)
}

fn between(value: &Value, low: &Value, high: &Value) -> Result<Value, String> {
    value.with(low, &most)?.with(high, &least)
}

fn smooth_step(low: &Value, high: &Value, value: &Value) -> Result<Value, String> {
    let from_low = value.with(low, &floats(|value, low| value - low))?;
    let span = high.with(low, &floats(|high, low| high - low))?;

    from_low
        .with(&span, &floats(|value, span| value / span))?
        .each(float(|share| {
            let share = share.clamp(0.0, 1.0);

            share * share * (3.0 - 2.0 * share)
        }))
}

fn mixed(from: &Value, to: &Value, share: &Value) -> Result<Value, String> {
    let change = to.with(from, &floats(|to, from| to - from))?;

    added(
        from,
        &change.with(share, &floats(|change, share| change * share))?,
    )
}

fn cross(left: &Value, right: &Value) -> Result<Value, String> {
    let at = |value: &Value, index: usize| value.part(index).one().and_then(Number::float);

    let turned = |first: usize, second: usize| -> Result<f32, String> {
        Ok(at(left, first)? * at(right, second)? - at(left, second)? * at(right, first)?)
    };

    Ok(Value::floats(&[
        turned(1, 2)?,
        turned(2, 0)?,
        turned(0, 1)?,
    ]))
}

fn by_sign(
    value: &Value,
    on_float: fn(f32) -> f32,
    on_int: fn(i32) -> i32,
) -> Result<Value, String> {
    value.each(|number| match number {
        Number::Float(value) => Ok(Number::Float(on_float(value))),
        Number::Int(value) => Ok(Number::Int(on_int(value))),
        Number::Whole(value) => Ok(Number::Whole(value)),
        Number::Flag(_) => Err(MIXED.to_owned()),
    })
}

fn sign(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value.signum() }
}

fn of_one(function: MathFunction) -> Option<fn(f32) -> f32> {
    Some(match function {
        MathFunction::Saturate => |value| value.clamp(0.0, 1.0),
        MathFunction::Cos => f32::cos,
        MathFunction::Cosh => f32::cosh,
        MathFunction::Sin => f32::sin,
        MathFunction::Sinh => f32::sinh,
        MathFunction::Tan => f32::tan,
        MathFunction::Tanh => f32::tanh,
        MathFunction::Acos => f32::acos,
        MathFunction::Asin => f32::asin,
        MathFunction::Atan => f32::atan,
        MathFunction::Asinh => f32::asinh,
        MathFunction::Acosh => f32::acosh,
        MathFunction::Atanh => f32::atanh,
        MathFunction::Radians => f32::to_radians,
        MathFunction::Degrees => f32::to_degrees,
        MathFunction::Ceil => f32::ceil,
        MathFunction::Floor => f32::floor,
        MathFunction::Round => f32::round_ties_even,
        MathFunction::Fract => |value| value - value.floor(),
        MathFunction::Trunc => f32::trunc,
        MathFunction::Exp => f32::exp,
        MathFunction::Exp2 => f32::exp2,
        MathFunction::Log => f32::ln,
        MathFunction::Log2 => f32::log2,
        MathFunction::Sqrt => f32::sqrt,
        MathFunction::InverseSqrt => |value| 1.0 / value.sqrt(),
        _ => return None,
    })
}

fn of_two(function: MathFunction) -> Option<fn(f32, f32) -> f32> {
    Some(match function {
        MathFunction::Atan2 => f32::atan2,
        MathFunction::Pow => f32::powf,
        MathFunction::Step => |edge, value| f32::from(u8::from(value >= edge)),
        _ => return None,
    })
}

pub fn call(function: MathFunction, arguments: &[Value]) -> Result<Value, String> {
    let first = &arguments[0];

    if let Some(change) = of_one(function) {
        return first.each(float(change));
    }

    if let Some(join) = of_two(function) {
        return first.with(&arguments[1], &floats(join));
    }

    match function {
        MathFunction::Abs => by_sign(first, f32::abs, i32::wrapping_abs),
        MathFunction::Sign => by_sign(first, sign, i32::signum),
        MathFunction::Min => first.with(&arguments[1], &least),
        MathFunction::Max => first.with(&arguments[1], &most),
        MathFunction::Clamp => between(first, &arguments[1], &arguments[2]),
        MathFunction::Dot => dot(first, &arguments[1]).map(Value::from),
        MathFunction::Cross => cross(first, &arguments[1]),
        MathFunction::Length => length(first).map(Value::from),
        MathFunction::Distance => {
            length(&first.with(&arguments[1], &floats(|left, right| left - right))?)
                .map(Value::from)
        }
        MathFunction::Normalize => scaled(first, 1.0 / length(first)?),
        MathFunction::Reflect => {
            let twice = -2.0 * dot(&arguments[1], first)?;

            added(first, &scaled(&arguments[1], twice)?)
        }
        MathFunction::Fma => added(
            &first.with(&arguments[1], &floats(|left, right| left * right))?,
            &arguments[2],
        ),
        MathFunction::Mix => mixed(first, &arguments[1], &arguments[2]),
        MathFunction::SmoothStep => smooth_step(first, &arguments[1], &arguments[2]),
        MathFunction::Transpose => match first {
            Value::Many(columns) => transposed(columns),
            _ => Err(MIXED.to_owned()),
        },
        other => Err(format!("{other:?} cannot be checked for flashes yet")),
    }
}

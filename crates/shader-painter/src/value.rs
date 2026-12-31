use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Float(f32),
    Int(i32),
    Whole(u32),
    Flag(bool),
}

/// What a WGSL expression gives: a number, a vector, or a matrix, array or struct by its parts.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    One(Number),
    Few([Number; 4], usize),
    Many(Rc<Vec<Value>>),
}

pub const MIXED: &str = "the shader mixes kinds of numbers in a way that cannot be checked";

impl Number {
    pub fn float(self) -> Result<f32, String> {
        match self {
            Number::Float(value) => Ok(value),
            _ => Err(MIXED.to_owned()),
        }
    }

    pub fn flag(self) -> Result<bool, String> {
        match self {
            Number::Flag(value) => Ok(value),
            _ => Err(MIXED.to_owned()),
        }
    }

    pub fn place(self) -> Result<usize, String> {
        match self {
            Number::Int(value) => Ok(usize::try_from(value).unwrap_or(0)),
            Number::Whole(value) => Ok(value as usize),
            _ => Err(MIXED.to_owned()),
        }
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Value::One(Number::Float(value))
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::One(Number::Flag(value))
    }
}

impl Value {
    pub fn few(numbers: &[Number]) -> Value {
        let mut held = [Number::Float(0.0); 4];
        held[..numbers.len()].copy_from_slice(numbers);

        Value::Few(held, numbers.len())
    }

    pub fn floats(numbers: &[f32]) -> Value {
        let mut held = [Number::Float(0.0); 4];

        for (held, number) in held.iter_mut().zip(numbers) {
            *held = Number::Float(*number);
        }

        Value::Few(held, numbers.len())
    }

    pub fn numbers(&self) -> Result<&[Number], String> {
        match self {
            Value::One(number) => Ok(std::slice::from_ref(number)),
            Value::Few(held, length) => Ok(&held[..*length]),
            Value::Many(_) => Err(MIXED.to_owned()),
        }
    }

    pub fn one(&self) -> Result<Number, String> {
        match self {
            Value::One(number) => Ok(*number),
            _ => Err(MIXED.to_owned()),
        }
    }

    pub fn part(&self, index: usize) -> Value {
        match self {
            Value::One(_) => self.clone(),
            Value::Few(held, length) => Value::One(held[index.min(length - 1)]),
            Value::Many(parts) => parts[index.min(parts.len() - 1)].clone(),
        }
    }

    pub fn put(&mut self, path: &[usize], value: Value) -> Result<(), String> {
        let Some((first, rest)) = path.split_first() else {
            *self = value;
            return Ok(());
        };

        match self {
            Value::One(_) => Err(MIXED.to_owned()),
            Value::Few(held, length) => {
                held[(*first).min(*length - 1)] = value.one()?;
                Ok(())
            }
            Value::Many(parts) => {
                let last = parts.len() - 1;
                Rc::make_mut(parts)[(*first).min(last)].put(rest, value)
            }
        }
    }

    pub fn each(&self, change: impl Fn(Number) -> Result<Number, String>) -> Result<Value, String> {
        match self {
            Value::One(number) => change(*number).map(Value::One),
            Value::Few(held, length) => {
                let mut changed = *held;

                for number in &mut changed[..*length] {
                    *number = change(*number)?;
                }

                Ok(Value::Few(changed, *length))
            }
            Value::Many(parts) => {
                let parts: Result<Vec<Value>, String> = parts
                    .iter()
                    .map(|part| part.each(&change as &dyn Fn(Number) -> Result<Number, String>))
                    .collect();

                parts.map(|parts| Value::Many(Rc::new(parts)))
            }
        }
    }

    /// Joins two values number by number; a single number goes with every one of the other's.
    pub fn with(
        &self,
        other: &Value,
        join: &dyn Fn(Number, Number) -> Result<Number, String>,
    ) -> Result<Value, String> {
        match (self, other) {
            (Value::One(left), _) => other.each(|right| join(*left, right)),
            (_, Value::One(right)) => self.each(|left| join(left, *right)),
            (Value::Few(left, length), Value::Few(right, _)) => {
                let mut joined = *left;

                for (joined, right) in joined[..*length].iter_mut().zip(right) {
                    *joined = join(*joined, *right)?;
                }

                Ok(Value::Few(joined, *length))
            }
            (Value::Many(left), Value::Many(right)) => {
                let parts: Result<Vec<Value>, String> = left
                    .iter()
                    .zip(right.iter())
                    .map(|(left, right)| left.with(right, join))
                    .collect();

                parts.map(|parts| Value::Many(Rc::new(parts)))
            }
            _ => Err(MIXED.to_owned()),
        }
    }
}

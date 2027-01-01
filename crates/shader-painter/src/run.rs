use std::rc::Rc;

use naga::{
    ArraySize, Block, Expression, Function, GlobalVariable, Handle, Literal, LocalVariable, Module,
    Scalar, ScalarKind, Statement, SwitchValue, Type, TypeInner,
};

use crate::math;
use crate::value::{Number, Value};

const MOST_TURNS: usize = 20_000;
const COLORS: usize = 4;

enum Next {
    On,
    Break,
    Continue,
    Return(Option<Value>),
}

enum Root {
    Local(Handle<LocalVariable>),
    Global(Handle<GlobalVariable>),
}

struct Held {
    arguments: Vec<Value>,
    locals: Vec<Value>,
    known: Vec<Option<Value>>,
}

/// Runs the functions of a shader for one point after another.
pub struct Runner<'m> {
    module: &'m Module,
    constants: Vec<Option<Value>>,
    inputs: Value,
    turns: usize,
}

fn unsupported(what: &str) -> String {
    format!("{what} cannot be checked for flashes yet")
}

fn literal(literal: Literal) -> Result<Number, String> {
    Ok(match literal {
        Literal::F32(value) => Number::Float(value),
        Literal::F64(value) | Literal::AbstractFloat(value) => Number::Float(value as f32),
        Literal::U32(value) => Number::Whole(value),
        Literal::I32(value) => Number::Int(value),
        Literal::AbstractInt(value) => Number::Int(value as i32),
        Literal::Bool(value) => Number::Flag(value),
        _ => return Err(unsupported("this kind of number")),
    })
}

fn zero(scalar: Scalar) -> Result<Number, String> {
    Ok(match scalar.kind {
        ScalarKind::Float | ScalarKind::AbstractFloat => Number::Float(0.0),
        ScalarKind::Sint | ScalarKind::AbstractInt => Number::Int(0),
        ScalarKind::Uint => Number::Whole(0),
        ScalarKind::Bool => Number::Flag(false),
    })
}

impl<'m> Runner<'m> {
    pub fn new(module: &'m Module, inputs: &[f32]) -> Result<Runner<'m>, String> {
        let four = |at: usize| Value::floats(&inputs[at * 4..at * 4 + 4]);
        let colors = (1..=COLORS).map(four).collect();

        let mut runner = Runner {
            module,
            constants: vec![None; module.global_expressions.len()],
            inputs: Value::Many(Rc::new(vec![
                four(0),
                Value::Many(Rc::new(colors)),
                four(COLORS + 1),
            ])),
            turns: 0,
        };

        for (handle, _) in module.global_expressions.iter() {
            let value = runner.constant(handle)?;
            runner.constants[handle.index()] = Some(value);
        }

        Ok(runner)
    }

    fn zero_of(&self, ty: Handle<Type>) -> Result<Value, String> {
        let many = |parts: Result<Vec<Value>, String>| Ok(Value::Many(Rc::new(parts?)));

        match &self.module.types[ty].inner {
            TypeInner::Scalar(scalar) => zero(*scalar).map(Value::One),
            TypeInner::Vector { size, scalar } => {
                Ok(Value::few(&vec![zero(*scalar)?; *size as usize]))
            }
            TypeInner::Matrix { columns, rows, .. } => Ok(Value::Many(Rc::new(vec![
                Value::floats(
                    &vec![0.0; *rows as usize]
                );
                *columns
                    as usize
            ]))),
            TypeInner::Array {
                base,
                size: ArraySize::Constant(length),
                ..
            } => {
                let one = self.zero_of(*base)?;

                Ok(Value::Many(Rc::new(vec![one; length.get() as usize])))
            }
            TypeInner::Struct { members, .. } => many(
                members
                    .iter()
                    .map(|member| self.zero_of(member.ty))
                    .collect(),
            ),
            _ => Err(unsupported("this type")),
        }
    }

    fn composed(&self, ty: Handle<Type>, parts: Vec<Value>) -> Result<Value, String> {
        if !matches!(self.module.types[ty].inner, TypeInner::Vector { .. }) {
            return Ok(Value::Many(Rc::new(parts)));
        }

        let mut numbers = Vec::with_capacity(4);

        for part in &parts {
            numbers.extend_from_slice(part.numbers()?);
        }

        Ok(Value::few(&numbers))
    }

    fn constant(&self, handle: Handle<Expression>) -> Result<Value, String> {
        if let Some(value) = &self.constants[handle.index()] {
            return Ok(value.clone());
        }

        match &self.module.global_expressions[handle] {
            Expression::Literal(value) => literal(*value).map(Value::One),
            Expression::Constant(constant) => self.constant(self.module.constants[*constant].init),
            Expression::ZeroValue(ty) => self.zero_of(*ty),
            Expression::Splat { size, value } => {
                let number = self.constant(*value)?.one()?;

                Ok(Value::few(&vec![number; *size as usize]))
            }
            Expression::Compose { ty, components } => {
                let parts: Result<Vec<Value>, String> =
                    components.iter().map(|part| self.constant(*part)).collect();

                self.composed(*ty, parts?)
            }
            _ => Err(unsupported("this constant")),
        }
    }

    /// Lets the loops of the next point run for as long as those of the last one.
    pub fn begin(&mut self) {
        self.turns = 0;
    }

    pub fn call(
        &mut self,
        function: Handle<Function>,
        arguments: Vec<Value>,
    ) -> Result<Value, String> {
        let module = self.module;
        let function = &module.functions[function];

        let mut held = Held {
            arguments,
            locals: Vec::with_capacity(function.local_variables.len()),
            known: vec![None; function.expressions.len()],
        };

        for (_, local) in function.local_variables.iter() {
            let value = match local.init {
                Some(init) => self.evaluated(function, &mut held, init)?,
                None => self.zero_of(local.ty)?,
            };

            held.locals.push(value);
        }

        match self.block(function, &mut held, &function.body)? {
            Next::Return(Some(value)) => Ok(value),
            _ => Ok(Value::from(0.0)),
        }
    }

    fn block(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        block: &'m Block,
    ) -> Result<Next, String> {
        for statement in block {
            match self.statement(function, held, statement)? {
                Next::On => {}
                other => return Ok(other),
            }
        }

        Ok(Next::On)
    }

    fn turn(&mut self) -> Result<(), String> {
        self.turns += 1;

        if self.turns > MOST_TURNS {
            return Err("a loop runs too long".to_owned());
        }

        Ok(())
    }

    fn repeat(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        body: &'m Block,
        continuing: &'m Block,
        break_if: Option<Handle<Expression>>,
    ) -> Result<Next, String> {
        loop {
            self.turn()?;

            match self.block(function, held, body)? {
                Next::Break => return Ok(Next::On),
                Next::Return(value) => return Ok(Next::Return(value)),
                Next::On | Next::Continue => {}
            }

            self.block(function, held, continuing)?;

            if let Some(condition) = break_if
                && self.evaluated(function, held, condition)?.one()?.flag()?
            {
                return Ok(Next::On);
            }
        }
    }

    fn statement(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        statement: &'m Statement,
    ) -> Result<Next, String> {
        match statement {
            Statement::Emit(range) => {
                for handle in range.clone() {
                    if self.points_to(function, handle) {
                        continue;
                    }

                    held.known[handle.index()] = None;
                    let value = self.evaluated(function, held, handle)?;
                    held.known[handle.index()] = Some(value);
                }

                Ok(Next::On)
            }
            Statement::Block(block) => self.block(function, held, block),
            Statement::If {
                condition,
                accept,
                reject,
            } => {
                let holds = self.evaluated(function, held, *condition)?.one()?.flag()?;

                self.block(function, held, if holds { accept } else { reject })
            }
            Statement::Switch { selector, cases } => {
                let chosen = self.evaluated(function, held, *selector)?.one()?;

                let is_chosen = |value: &SwitchValue| match (value, chosen) {
                    (SwitchValue::I32(value), Number::Int(chosen)) => *value == chosen,
                    (SwitchValue::U32(value), Number::Whole(chosen)) => *value == chosen,
                    _ => false,
                };

                let start = cases
                    .iter()
                    .position(|case| is_chosen(&case.value))
                    .or_else(|| {
                        cases
                            .iter()
                            .position(|case| case.value == SwitchValue::Default)
                    });

                for case in cases.iter().skip(start.unwrap_or(cases.len())) {
                    match self.block(function, held, &case.body)? {
                        Next::On if case.fall_through => {}
                        Next::On | Next::Break => return Ok(Next::On),
                        other => return Ok(other),
                    }
                }

                Ok(Next::On)
            }
            Statement::Loop {
                body,
                continuing,
                break_if,
            } => self.repeat(function, held, body, continuing, *break_if),
            Statement::Break => Ok(Next::Break),
            Statement::Continue => Ok(Next::Continue),
            Statement::Return { value } => value
                .map(|value| self.evaluated(function, held, value))
                .transpose()
                .map(Next::Return),
            Statement::Store { pointer, value } => {
                let value = self.evaluated(function, held, *value)?;
                let mut path = Vec::new();

                match self.place(function, held, *pointer, &mut path)? {
                    Root::Local(local) => held.locals[local.index()].put(&path, value)?,
                    Root::Global(_) => return Err(unsupported("writing outside a function")),
                }

                Ok(Next::On)
            }
            Statement::Call {
                function: called,
                arguments,
                result,
            } => {
                let given: Result<Vec<Value>, String> = arguments
                    .iter()
                    .map(|argument| self.evaluated(function, held, *argument))
                    .collect();
                let value = self.call(*called, given?)?;

                if let Some(result) = result {
                    held.known[result.index()] = Some(value);
                }

                Ok(Next::On)
            }
            _ => Err(unsupported("this statement")),
        }
    }

    fn points_to(&self, function: &Function, handle: Handle<Expression>) -> bool {
        match &function.expressions[handle] {
            Expression::LocalVariable(_) | Expression::GlobalVariable(_) => true,
            Expression::Access { base, .. } | Expression::AccessIndex { base, .. } => {
                self.points_to(function, *base)
            }
            _ => false,
        }
    }

    fn place(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        handle: Handle<Expression>,
        path: &mut Vec<usize>,
    ) -> Result<Root, String> {
        match &function.expressions[handle] {
            Expression::LocalVariable(local) => Ok(Root::Local(*local)),
            Expression::GlobalVariable(global) => Ok(Root::Global(*global)),
            Expression::AccessIndex { base, index } => {
                let root = self.place(function, held, *base, path)?;
                path.push(*index as usize);

                Ok(root)
            }
            Expression::Access { base, index } => {
                let root = self.place(function, held, *base, path)?;
                path.push(self.evaluated(function, held, *index)?.one()?.place()?);

                Ok(root)
            }
            _ => Err(unsupported("a pointer given to a function")),
        }
    }

    fn loaded(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        pointer: Handle<Expression>,
    ) -> Result<Value, String> {
        let mut path = Vec::new();
        let root = self.place(function, held, pointer, &mut path)?;

        let whole = match root {
            Root::Local(local) => &held.locals[local.index()],
            Root::Global(global) if self.module.global_variables[global].binding.is_some() => {
                &self.inputs
            }
            Root::Global(_) => return Err(unsupported("a variable outside a function")),
        };

        let mut path = path.into_iter();

        let Some(first) = path.next() else {
            return Ok(whole.clone());
        };

        Ok(path.fold(whole.part(first), |value, index| value.part(index)))
    }

    fn evaluated(
        &mut self,
        function: &'m Function,
        held: &mut Held,
        handle: Handle<Expression>,
    ) -> Result<Value, String> {
        if let Some(value) = &held.known[handle.index()] {
            return Ok(value.clone());
        }

        match &function.expressions[handle] {
            Expression::Literal(value) => literal(*value).map(Value::One),
            Expression::Constant(constant) => self.constant(self.module.constants[*constant].init),
            Expression::ZeroValue(ty) => self.zero_of(*ty),
            Expression::FunctionArgument(index) => Ok(held.arguments[*index as usize].clone()),
            Expression::Load { pointer } => self.loaded(function, held, *pointer),
            Expression::Compose { ty, components } => {
                let parts: Result<Vec<Value>, String> = components
                    .iter()
                    .map(|part| self.evaluated(function, held, *part))
                    .collect();

                self.composed(*ty, parts?)
            }
            Expression::Access { base, index } => {
                let index = self.evaluated(function, held, *index)?.one()?.place()?;

                Ok(self.evaluated(function, held, *base)?.part(index))
            }
            Expression::AccessIndex { base, index } => {
                Ok(self.evaluated(function, held, *base)?.part(*index as usize))
            }
            Expression::Splat { size, value } => {
                let number = self.evaluated(function, held, *value)?.one()?;

                Ok(Value::few(&[number; 4][..*size as usize]))
            }
            Expression::Swizzle {
                size,
                vector,
                pattern,
            } => {
                let vector = self.evaluated(function, held, *vector)?;
                let numbers = vector.numbers()?;
                let picked = pattern.map(|part| numbers.get(part as usize).copied());

                Ok(Value::few(
                    &picked[..*size as usize]
                        .iter()
                        .map(|number| number.ok_or_else(|| unsupported("this swizzle")))
                        .collect::<Result<Vec<Number>, String>>()?,
                ))
            }
            Expression::Unary { op, expr } => {
                math::unary(*op, &self.evaluated(function, held, *expr)?)
            }
            Expression::Binary { op, left, right } => {
                let left = self.evaluated(function, held, *left)?;

                math::binary(*op, &left, &self.evaluated(function, held, *right)?)
            }
            Expression::Select {
                condition,
                accept,
                reject,
            } => {
                let condition = self.evaluated(function, held, *condition)?;
                let accept = self.evaluated(function, held, *accept)?;
                let reject = self.evaluated(function, held, *reject)?;

                if let Value::One(flag) = condition {
                    return Ok(if flag.flag()? { accept } else { reject });
                }

                let picked: Result<Vec<Number>, String> = condition
                    .numbers()?
                    .iter()
                    .zip(accept.numbers()?.iter().zip(reject.numbers()?))
                    .map(|(flag, (accept, reject))| {
                        Ok(if flag.flag()? { *accept } else { *reject })
                    })
                    .collect();

                picked.map(|picked| Value::few(&picked))
            }
            Expression::Relational { fun, argument } => {
                math::relational(*fun, &self.evaluated(function, held, *argument)?)
            }
            Expression::Math {
                fun,
                arg,
                arg1,
                arg2,
                arg3,
            } => {
                let given: Result<Vec<Value>, String> = [Some(*arg), *arg1, *arg2, *arg3]
                    .into_iter()
                    .flatten()
                    .map(|argument| self.evaluated(function, held, argument))
                    .collect();

                math::call(*fun, &given?)
            }
            Expression::As { expr, target } => {
                math::converted(&self.evaluated(function, held, *expr)?, target.kind)
            }
            Expression::Bitcast { expr, ty } => {
                let kind = self.module.types[*ty].inner.scalar_kind();
                let value = self.evaluated(function, held, *expr)?;

                math::reread(&value, kind.ok_or_else(|| unsupported("this bitcast"))?)
            }
            Expression::Derivative { .. } => Err(unsupported("dpdx, dpdy or fwidth")),
            _ => Err(unsupported("this expression")),
        }
    }
}

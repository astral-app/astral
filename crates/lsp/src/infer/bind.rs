use std::collections::HashMap;
use std::rc::Rc;

use super::model::{Function, Given, Part, Type};
use super::walk::Walker;

/// What each `T` in the notes of a function is in one call.
#[derive(Default)]
pub(super) struct Bound(HashMap<Rc<str>, Type>);

impl Bound {
    fn learn(&mut self, name: &Rc<str>, value: Type) {
        let known = self.0.entry(name.clone()).or_default();
        *known = std::mem::take(known).join(&value);
    }

    /// The type of `value` in this call, where a `T` that nothing tells about is unknown.
    pub(super) fn apply(&self, value: &Type) -> Type {
        value.filled(&|given| match given {
            Given::Named(name) => Some(self.0.get(name).cloned().unwrap_or_else(Type::unknown)),
            Given::Parameter(..) => None,
        })
    }

    pub(super) fn returns(&self, function: &Function) -> Vec<Type> {
        function
            .returns
            .iter()
            .map(|value| self.apply(value))
            .collect()
    }

    /// Compares what a function asks for with what it gets.
    pub(super) fn bind(&mut self, wanted: &Type, found: &Type, walker: &Walker) {
        if let Some(Given::Named(name)) = &wanted.given {
            let found = if wanted.has_nil() {
                found.without_nil()
            } else {
                found.clone()
            };

            self.learn(name, found);
            return;
        }

        let found = walker.library.opened(&found.without_nil());

        for part in &wanted.parts {
            match part {
                Part::List(item) => self.bind(item, &items_of(&found).1, walker),
                Part::Map(key, value) => {
                    let (keys, values) = items_of(&found);
                    self.bind(key, &keys, walker);
                    self.bind(value, &values, walker);
                }
                Part::Function(wanted) => {
                    let returns = walker.returns_of(&found);

                    for (index, wanted) in wanted.returns.iter().enumerate() {
                        let found = returns.get(index).cloned().unwrap_or_else(Type::unknown);
                        self.bind(wanted, &found, walker);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The keys and the values that a table has.
fn items_of(table: &Type) -> (Type, Type) {
    let unknown = || (Type::unknown(), Type::unknown());

    if table.is_open {
        return unknown();
    }

    match table.parts.as_slice() {
        [Part::List(item)] => (Part::Integer.into(), item.without_nil()),
        [Part::Map(key, value)] => ((**key).clone(), value.without_nil()),
        [Part::Shape(fields)] => (
            Part::String.into(),
            fields
                .values()
                .fold(Type::default(), |found, value| found.join(value))
                .without_nil(),
        ),
        _ => unknown(),
    }
}

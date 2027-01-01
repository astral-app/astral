//! The rules an addon's phone tests state with `phone.always` and `phone.soon`, checked while the bug finder
//! tries things.

use astral_pluto_vm::{Error, Kind, Value as LuaValue, Vm};
use serde_json::Value;

use super::values::{from_json, text_of, to_json};
use super::{Bench, LOOKS, Loaded, TICK, act, message_of};
use crate::simulator::Simulator;

const MOST_LOOKS: usize = 10_000;

/// How the rules are doing.
#[derive(Debug, PartialEq)]
pub enum Standing {
    Kept,
    /// Something that has to come soon is not there yet.
    Waiting,
    Broken(String),
}

/// The rules of one test file.
pub struct Rules {
    vm: Vm,
    check: LuaValue,
    forget: LuaValue,
    bench: Bench,
}

/// How a piece of the file's code ended.
enum Ended {
    Returned(Vec<LuaValue>),
    /// It wanted to do something to the phone.
    Acted,
}

impl Rules {
    /// Reads the rules `source` states before it does anything to the phone; nothing when there are none.
    pub fn read(
        simulator: &mut Simulator,
        identifier: &str,
        file: &str,
        source: &str,
    ) -> Result<Option<Rules>, String> {
        let Loaded { vm, test, library } = Loaded::new(file, source)?;
        let mut library = library.into_iter().skip(1);

        let (Some(check), Some(forget)) = (library.next(), library.next()) else {
            return Ok(None);
        };

        let mut rules = Rules {
            vm,
            check,
            forget,
            bench: Bench::of(identifier),
        };

        rules
            .call(simulator, test)
            .map_err(|error| message_of(&error))?;

        Ok((rules.forget() > 0).then_some(rules))
    }

    /// Starts over, for the next try. Answers how many rules there are.
    pub fn forget(&mut self) -> i64 {
        self.vm
            .call(self.forget.clone(), Vec::new())
            .ok()
            .and_then(|answer| answer.first()?.to_integer())
            .unwrap_or_default()
    }

    /// Looks whether every rule holds right now.
    pub fn check(&mut self, simulator: &mut Simulator) -> Standing {
        match self.call(simulator, self.check.clone()) {
            Ok(Ended::Returned(answer)) => match answer.first().map(LuaValue::kind) {
                Some(Kind::Bool(true)) => Standing::Waiting,
                _ => Standing::Kept,
            },
            Ok(Ended::Acted) => Standing::Broken("A rule may only look at the phone".to_owned()),
            Err(error) => Standing::Broken(message_of(&error)),
        }
    }

    fn call(&mut self, simulator: &mut Simulator, code: LuaValue) -> Result<Ended, Error> {
        let body = self.vm.create_coroutine(code);

        let Kind::Thread(thread) = body.kind() else {
            return Ok(Ended::Returned(Vec::new()));
        };

        let mut reply = Vec::new();

        for _ in 0..MOST_LOOKS {
            let asked = self.vm.resume(&thread, reply)?;

            let name = match asked.first().map(LuaValue::kind) {
                Some(Kind::Str(_)) => text_of(&asked[0]),
                _ => return Ok(Ended::Returned(asked)),
            };

            if name == TICK || !LOOKS.contains(&name.as_str()) {
                return Ok(Ended::Acted);
            }

            let answer = asked
                .get(2)
                .map_or(Ok(Value::Null), to_json)
                .and_then(|arguments| {
                    let arguments = arguments.as_array().map(Vec::as_slice).unwrap_or_default();

                    act(&mut self.bench, simulator, &name, arguments)
                });

            reply = match answer {
                Ok(answer) => vec![LuaValue::Bool(true), from_json(&mut self.vm, &answer)],
                Err(problem) => vec![LuaValue::Bool(false), LuaValue::str(&problem)],
            };
        }

        Ok(Ended::Acted)
    }
}

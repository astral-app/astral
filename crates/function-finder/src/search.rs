use core::ffi::c_int;

use astral_lua::api::Mode;
use astral_lua::host::standalone;
use astral_lua::sandbox::Sandbox;
use serde::Serialize;

use crate::arrangement::{Argument, Arrangement, Constants, arrangements};
use crate::catalog::{Function, functions};
use crate::question::{Example, examples};

const HARNESS: &str = include_str!("finder.lua");
const MEMORY: usize = 16 << 20;
const BUDGET_SLICES: c_int = 4;
const SLICE_INSTRUCTIONS: c_int = 5_000;
const MOST_FOUND: usize = 20;
const CALLS_PER_CHUNK: usize = 200;

/// Whether the answers are the same or only hold what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Exact,
    Partial,
}

/// A call that gives the wanted answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub path: String,
    /// The call with the inputs of the first example.
    pub call: String,
    pub detail: String,
    pub doc: String,
    pub fit: Fit,
}

struct Finder {
    sandbox: Sandbox,
    matches: c_int,
    examples: c_int,
}

fn chunk(examples: &[Example]) -> String {
    let rows: Vec<String> = examples
        .iter()
        .map(|example| {
            format!(
                "{{ arguments = table.pack({}), wanted = table.pack({}) }}",
                example.arguments.join(", "),
                example.wanted.join(", ")
            )
        })
        .collect();

    format!("return {{ {} }}", rows.join(", "))
}

fn text(error: Vec<u8>) -> String {
    String::from_utf8_lossy(&error).into_owned()
}

fn evaluated(sandbox: &mut Sandbox, source: &str) -> Result<c_int, String> {
    if let Some(error) = sandbox
        .load(source.as_bytes(), b"example", Mode::Text)
        .or_else(|| sandbox.call(0, 1))
    {
        return Err(text(error));
    }

    Ok(sandbox.lua().reference())
}

fn parameter_name(index: usize) -> String {
    format!("input{index}")
}

fn call_with(function: &Function, arrangement: &Arrangement, inputs: &[String]) -> String {
    let arguments: Vec<&str> = arrangement
        .arguments
        .iter()
        .map(|argument| match argument {
            Argument::Input(index) => inputs[*index].as_str(),
            Argument::Constant(value) => value.as_str(),
        })
        .collect();

    format!("{}({})", function.path, arguments.join(", "))
}

impl Finder {
    fn new(examples: &[Example]) -> Result<Self, String> {
        let mut sandbox = standalone::sandbox(MEMORY, BUDGET_SLICES, SLICE_INSTRUCTIONS)?;
        let matches = evaluated(&mut sandbox, HARNESS)?;
        let examples = evaluated(&mut sandbox, &chunk(examples))?;

        Ok(Self {
            sandbox,
            matches,
            examples,
        })
    }

    fn fit(&mut self, calls: c_int, position: usize) -> Option<Fit> {
        let lua = self.sandbox.lua();
        lua.push_reference(self.matches);
        lua.push_reference(self.examples);
        lua.push_reference(calls);
        lua.raw_get_index(-1, position as i64);
        lua.remove(-2);

        if self.sandbox.call(2, 1).is_some() {
            return None;
        }

        let lua = self.sandbox.lua();
        let answer = lua.text(-1);
        lua.pop(1);

        match answer.as_deref() {
            Some("exact") => Some(Fit::Exact),
            Some("partial") => Some(Fit::Partial),
            _ => None,
        }
    }

    /// The first ways to call the function that fit, the simplest at the start.
    fn best(
        &mut self,
        function: &Function,
        ways: &[Arrangement],
        names: &[String],
    ) -> Option<(Fit, usize)> {
        let mut best = None;

        for (offset, some) in ways.chunks(CALLS_PER_CHUNK).enumerate() {
            let calls: Vec<String> = some
                .iter()
                .map(|way| {
                    format!(
                        "|{}| -> {}",
                        names.join(", "),
                        call_with(function, way, names)
                    )
                })
                .collect();

            let source = format!("return {{ {} }}", calls.join(", "));

            let Ok(calls) = evaluated(&mut self.sandbox, &source) else {
                continue;
            };

            for position in 0..some.len() {
                let Some(fit) = self.fit(calls, position + 1) else {
                    continue;
                };

                let index = offset * CALLS_PER_CHUNK + position;

                if best.is_none_or(|(known, _)| fit < known) {
                    best = Some((fit, index));
                }

                if fit == Fit::Exact {
                    break;
                }
            }

            self.sandbox.lua().release(calls);

            if matches!(best, Some((Fit::Exact, _))) {
                break;
            }
        }

        best
    }
}

fn cost(way: &Arrangement) -> (usize, bool, usize) {
    (way.constants(), way.is_reordered(), way.arguments.len())
}

/// Calls that turn the inputs into the answers, the simplest first. The question has one
/// example per line, such as `"a,b", "," -> { "a", "b" }`.
pub fn find(question: &str) -> Result<Vec<Found>, String> {
    let examples = examples(question)?;
    let first = &examples[0];
    let constants = Constants::suggested_by(&examples);
    let names: Vec<String> = (0..first.arguments.len()).map(parameter_name).collect();
    let mut finder = Finder::new(&examples)?;
    let mut found = Vec::new();

    for function in functions() {
        let mut ways = arrangements(function, first, &constants);
        ways.sort_by_key(cost);

        if let Some((fit, index)) = finder.best(function, &ways, &names) {
            let way = &ways[index];

            found.push((
                (fit, cost(way), function.is_alias(), function.path.len()),
                Found {
                    path: function.path.clone(),
                    call: call_with(function, way, &first.arguments),
                    detail: function.detail.clone(),
                    doc: function.doc.clone(),
                    fit,
                },
            ));
        }
    }

    found.sort_by(|left, right| left.0.cmp(&right.0));

    Ok(found
        .into_iter()
        .take(MOST_FOUND)
        .map(|(_, found)| found)
        .collect())
}

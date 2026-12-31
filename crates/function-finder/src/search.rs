use core::ffi::c_int;

use serde::Serialize;

use crate::arrangement::{Argument, Arrangement, Constants, arrangements};
use crate::catalog::{Function, functions};
use crate::question::{Example, examples};
use crate::sandboxed::Finder;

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

pub(crate) fn parameter_name(index: usize) -> String {
    format!("input{index}")
}

pub(crate) fn call_with(
    function: &Function,
    arrangement: &Arrangement,
    inputs: &[String],
) -> String {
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
    /// The first ways to call the function that fit, the simplest at the start.
    pub(crate) fn best(
        &mut self,
        examples: c_int,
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

            let Ok(calls) = self.evaluated(&source) else {
                continue;
            };

            for position in 0..some.len() {
                let Some(fit) = self.fit(examples, calls, position + 1) else {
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

            self.release(calls);

            if matches!(best, Some((Fit::Exact, _))) {
                break;
            }
        }

        best
    }
}

pub(crate) fn cost(way: &Arrangement) -> (usize, bool, usize) {
    (way.constants(), way.is_reordered(), way.arguments.len())
}

/// Calls that turn the inputs into the answers, the simplest first. The question has one
/// example per line, such as `"a,b", "," -> { "a", "b" }`.
pub fn find(question: &str) -> Result<Vec<Found>, String> {
    let examples = examples(question)?;
    let first = &examples[0];
    let constants = Constants::suggested_by(&examples);
    let names: Vec<String> = (0..first.arguments.len()).map(parameter_name).collect();
    let mut finder = Finder::new()?;
    let rows = finder.evaluated(&chunk(&examples))?;
    let mut found = Vec::new();

    for function in functions() {
        let mut ways = arrangements(function, first, &constants);
        ways.sort_by_key(cost);

        if let Some((fit, index)) = finder.best(rows, function, &ways, &names) {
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

use std::collections::BTreeSet;

use crate::catalog::{Function, Parameter};
use crate::question::Example;

const MOST_CONSTANTS: usize = 2;
const MOST_CHARACTERS: usize = 6;
const MOST_DOC_WORDS: usize = 40;
const COMMON_TEXTS: [&str; 7] = [" ", ",", "", "\n", "-", "/", "."];
const COMMON_NUMBERS: [&str; 6] = ["1", "2", "3", "10", "16", "-1"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    Truth,
    Table,
    Unknown,
}

fn kind_of(value: &str) -> Kind {
    match value.chars().next() {
        Some('"' | '\'' | '[') => Kind::Text,
        Some('{') => Kind::Table,
        Some('0'..='9' | '-' | '.') => Kind::Number,
        _ if value == "true" || value == "false" => Kind::Truth,
        _ => Kind::Unknown,
    }
}

/// How to call a function with the inputs of the examples and perhaps values of our own.
pub struct Arrangement {
    pub arguments: Vec<Argument>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argument {
    Input(usize),
    Constant(String),
}

impl Arrangement {
    pub fn constants(&self) -> usize {
        self.arguments
            .iter()
            .filter(|argument| matches!(argument, Argument::Constant(_)))
            .count()
    }

    pub fn is_reordered(&self) -> bool {
        !self
            .arguments
            .iter()
            .filter_map(|argument| match argument {
                Argument::Input(index) => Some(*index),
                Argument::Constant(_) => None,
            })
            .is_sorted()
    }
}

fn quoted(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");

    format!("\"{escaped}\"")
}

fn alternatives(kind: &str) -> impl Iterator<Item = &str> {
    kind.split('|').map(str::trim)
}

fn takes(kind: &str, value: Kind) -> bool {
    alternatives(kind).any(|kind| match kind {
        "any" | "T" | "K" | "V" | "R" => true,
        "string" => matches!(value, Kind::Text | Kind::Unknown),
        "integer" | "number" => matches!(value, Kind::Number | Kind::Unknown),
        "boolean" => matches!(value, Kind::Truth | Kind::Unknown),
        _ if kind.starts_with('"') => value == Kind::Text,
        _ if kind.starts_with("fun(") || kind == "function" || kind == "thread" => false,
        _ => matches!(value, Kind::Table | Kind::Unknown),
    })
}

fn characters(values: &[String]) -> BTreeSet<char> {
    values
        .iter()
        .flat_map(|value| value.trim_matches(['"', '\'']).chars())
        .collect()
}

/// Characters that only the inputs or only the answers have, which is what a function that
/// replaces or splits is told about.
fn changed_characters(examples: &[Example]) -> Vec<String> {
    let mut changed: BTreeSet<char> = BTreeSet::new();

    for example in examples {
        let inputs = characters(&example.arguments);
        let answers = characters(&example.wanted);
        changed.extend(inputs.symmetric_difference(&answers));
    }

    changed
        .into_iter()
        .filter(|letter| !letter.is_alphanumeric())
        .take(MOST_CHARACTERS)
        .map(String::from)
        .collect()
}

/// Values worth trying for inputs that the examples leave out.
pub struct Constants {
    texts: Vec<String>,
    numbers: Vec<String>,
    tries_documented_words: bool,
}

impl Constants {
    pub fn suggested_by(examples: &[Example]) -> Self {
        let mut texts: Vec<String> = COMMON_TEXTS.iter().map(ToString::to_string).collect();

        for text in changed_characters(examples) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }

        Self {
            texts: texts.iter().map(|text| quoted(text)).collect(),
            numbers: COMMON_NUMBERS.map(str::to_owned).to_vec(),
            tries_documented_words: true,
        }
    }

    /// Only values that somebody wrote in the function whose twin is looked for.
    pub fn written(texts: Vec<String>, numbers: Vec<String>) -> Self {
        Self {
            texts,
            numbers,
            tries_documented_words: false,
        }
    }

    fn for_parameter(&self, function: &Function, parameter: &Parameter) -> Vec<String> {
        let kinds: Vec<&str> = alternatives(&parameter.kind).collect();
        let mut values: Vec<String> = kinds
            .iter()
            .filter(|kind| kind.starts_with('"'))
            .map(ToString::to_string)
            .collect();

        if kinds.contains(&"string") {
            values.extend(self.texts.iter().cloned());

            if self.tries_documented_words {
                values.extend(named_in(&function.doc));
            }
        }

        if kinds.contains(&"integer") || kinds.contains(&"number") {
            values.extend(self.numbers.iter().cloned());
        }

        if kinds.contains(&"boolean") {
            values.push("true".to_owned());
        }

        values
    }
}

/// The plain words of a function's description, such as the units that `astral.time.start_of` takes.
fn named_in(doc: &str) -> Vec<String> {
    let words: BTreeSet<&str> = doc
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .filter(|word| word.len() > 2 && word.chars().all(|letter| letter.is_ascii_lowercase()))
        .collect();

    words.into_iter().take(MOST_DOC_WORDS).map(quoted).collect()
}

struct Search<'a> {
    function: &'a Function,
    inputs: Vec<Kind>,
    constants: &'a Constants,
    found: Vec<Arrangement>,
}

impl<'a> Search<'a> {
    fn parameter(&self, position: usize) -> Option<&'a Parameter> {
        self.function.parameters.get(position).or_else(|| {
            self.function
                .parameters
                .last()
                .filter(|parameter| parameter.is_rest)
        })
    }

    fn fill(&mut self, so_far: &mut Vec<Argument>, constants: usize) {
        let position = so_far.len();

        let uses_every_input =
            (0..self.inputs.len()).all(|index| so_far.contains(&Argument::Input(index)));

        let parameter = self.parameter(position);

        if uses_every_input
            && parameter.is_none_or(|parameter| parameter.is_optional || parameter.is_rest)
        {
            self.found.push(Arrangement {
                arguments: so_far.clone(),
            });
        }

        let Some(parameter) = parameter else {
            return;
        };

        let mut choices: Vec<Argument> = (0..self.inputs.len())
            .filter(|index| takes(&parameter.kind, self.inputs[*index]))
            .map(Argument::Input)
            .filter(|input| !so_far.contains(input))
            .collect();

        if constants < MOST_CONSTANTS && !parameter.is_rest {
            choices.extend(
                self.constants
                    .for_parameter(self.function, parameter)
                    .into_iter()
                    .map(Argument::Constant),
            );
        }

        for choice in choices {
            let more = usize::from(matches!(choice, Argument::Constant(_)));
            so_far.push(choice);
            self.fill(so_far, constants + more);
            so_far.pop();
        }
    }
}

/// Every way to call the function that uses each input once.
pub fn arrangements(
    function: &Function,
    example: &Example,
    constants: &Constants,
) -> Vec<Arrangement> {
    let mut search = Search {
        function,
        inputs: example
            .arguments
            .iter()
            .map(|value| kind_of(value))
            .collect(),
        constants,
        found: Vec::new(),
    };

    search.fill(&mut Vec::new(), 0);

    search.found
}

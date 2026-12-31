use std::cell::RefCell;
use std::collections::BTreeMap;

use core::ffi::c_int;

use astral_lint::analysis::{Analysis, OutlineItem, OutlineKind, Value, analyse};
use astral_lint::lint::{Problem, Severity};

use crate::arrangement::{Constants, arrangements};
use crate::catalog::{Function, functions};
use crate::question::{Example, quoted_length};
use crate::sandboxed::{Answers, Finder, LANGUAGE};
use crate::search::{Fit, call_with, cost, parameter_name};

const MOST_PARAMETERS: usize = 2;
const LONGEST_HELPER: usize = 1_200;
const MOST_ROWS: usize = 1_000;

/// How many rows show whether a function takes values of these kinds at all.
const FIRST_ROWS: usize = 60;

const MOST_WRITTEN: usize = 6;

const TEXTS: [&str; 41] = [
    r#""a-b-c""#,
    r#""  spam ""#,
    r#""Hello World""#,
    r#""hello world""#,
    r#""a,b,,c""#,
    r#""175928847299117063""#,
    r#""""#,
    r#"" ""#,
    r#"",""#,
    r#""-""#,
    r#""a""#,
    r#""b""#,
    r#""x\ny\n""#,
    r#""\tkey \r\n""#,
    r#""é ü ß""#,
    r#""😀 hi""#,
    r#""100""#,
    r#""-7.5""#,
    r#""ff8800""#,
    r#""1234567""#,
    r#""100% (sure) [ok].*""#,
    r#""{\"a\":1}""#,
    r#""[1,2]""#,
    r#""https://discord.com/a b?c=1&d=%20#e""#,
    r#""a%20b+c""#,
    r#""\"quoted\" \\ back""#,
    r#""UPPER lower""#,
    r#""613425648685547541""#,
    r#""aGk=""#,
    r#""true""#,
    r#""false""#,
    r#""null""#,
    r#""0""#,
    r#""42""#,
    r#""81384788765712384""#,
    r#""1090370300313452634""#,
    r#""749054660769218631""#,
    r#""1323802873036800000""#,
    r#""1456074443980800000""#,
    r#"string.rep("long words ", 60)"#,
    r#"string.rep("x", 700)"#,
];

const NUMBERS: [&str; 17] = [
    "7",
    "0",
    "1",
    "-1",
    "2",
    "3",
    "-5",
    "12",
    "255",
    "360",
    "1234567",
    "1735689600000",
    "0.5",
    "-2.75",
    "99.999",
    "1e15",
    "175928847299117063",
];

const LISTS: [&str; 10] = [
    r#"{ "a", "b", "c" }"#,
    "{}",
    "{ 3, 1, 2 }",
    "{ 1, 1, 2 }",
    r#"{ "b" }"#,
    r#"{ "x", " ", "" }"#,
    r#"{ "b", "a" }"#,
    "{ 7 }",
    r#"{ "42", "0" }"#,
    r#"{ { id = "1" }, { id = "2" } }"#,
];

const RECORDS: [&str; 10] = [
    r#"{ name = "x", count = 2 }"#,
    "{}",
    "{ a = true, b = true, c = true }",
    "{ a = 1 }",
    r#"{ a = "b", b = "a" }"#,
    "{ b = { a = 1 } }",
    "{ a = false, b = 0 }",
    r#"{ x = "", y = " " }"#,
    "{ a = 3, b = 2, c = 1, d = 0 }",
    r#"{ ["42"] = 7 }"#,
];

/// A function of an addon and the built-in call that gives the same answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Twin {
    pub name: String,
    /// Where the function's name stands.
    pub start: usize,
    pub end: usize,
    /// The built-in call, with the parameters of the function.
    pub call: String,
}

impl Twin {
    pub fn problem(&self, source: &str) -> Problem {
        let Self { name, call, .. } = self;

        Problem::marking(
            source,
            self.start,
            self.end,
            Severity::Info,
            format!("{call} gave the same answers as {name}() for everything that was tried"),
        )
    }
}

struct Helper<'a> {
    name: &'a str,
    parameters: &'a [String],
    source: &'a str,
}

fn is_literal(text: &str) -> bool {
    let is_quoted = quoted_length(text) == Some(text.len());

    is_quoted || text.parse::<f64>().is_ok()
}

/// The top-level locals that only name a text or a number.
fn literals(source: &str, analysis: &Analysis) -> String {
    analysis
        .outline
        .iter()
        .filter(|item| item.kind == OutlineKind::Variable)
        .map(|item| &source[item.span.start..item.span.end])
        .filter(|line| {
            line.starts_with("local ")
                && line
                    .split_once('=')
                    .is_some_and(|(_, value)| is_literal(value.trim()))
        })
        .fold(String::new(), |all, line| all + line + "\n")
}

fn parameters<'a>(analysis: &'a Analysis, item: &OutlineItem) -> Option<&'a [String]> {
    let symbol = analysis
        .symbols
        .iter()
        .find(|symbol| symbol.definition == item.selection)?;

    match &symbol.value {
        Value::Function(names) => Some(names),
        _ => None,
    }
}

/// The texts and numbers in a function, which its twin may need as well.
fn written_in(source: &str) -> (Vec<String>, Vec<String>) {
    let (mut texts, mut numbers, mut index) = (Vec::new(), Vec::new(), 0);
    let mut is_in_name = false;

    while let Some(letter) = source[index..].chars().next() {
        let rest = &source[index..];

        if let Some(length) = quoted_length(rest).filter(|_| letter != '[') {
            texts.push(rest[..length].to_owned());
            index += length;
            continue;
        }

        if letter.is_ascii_digit() && !is_in_name {
            let length = rest
                .find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '.')
                .unwrap_or(rest.len());
            numbers.push(rest[..length].trim_end_matches('.').to_owned());
            index += length;
            continue;
        }

        is_in_name = letter.is_alphanumeric() || letter == '_';
        index += letter.len_utf8();
    }

    for found in [&mut texts, &mut numbers] {
        found.sort();
        found.dedup();
        found.truncate(MOST_WRITTEN);
    }

    (texts, numbers)
}

fn calls_already(helper: &str, function: &Function) -> bool {
    let name = function.path.rsplit('.').next().unwrap_or_default();

    [".", ":"]
        .iter()
        .any(|joint| helper.contains(&format!("{joint}{name}(")))
        || helper.contains(&format!("{}(", function.path))
}

/// Whether it takes something named out of a table, which no built-in function does.
fn reads_fields(helper: &str) -> bool {
    let code = LANGUAGE
        .iter()
        .fold(helper.to_owned(), |code, name| code.replace(name, ""));

    code.match_indices('.').any(|(at, _)| {
        let is_after_value = code[..at].ends_with(|letter: char| {
            letter.is_ascii_alphanumeric() || matches!(letter, '_' | ')' | ']' | '?')
        });

        let name = code[at + 1..]
            .trim_start_matches(|letter: char| letter.is_ascii_alphanumeric() || letter == '_');

        let is_name = code[at + 1..].starts_with(|letter: char| letter.is_ascii_alphabetic());

        is_after_value && is_name && !name.starts_with(['(', '.', ',', ')'])
    })
}

/// What each kind of parameter is given. Texts that the function looks for are in it too.
fn values_of_each_kind(written: &[String]) -> [Vec<String>; 4] {
    let owned = |values: &[&str]| values.iter().map(ToString::to_string).collect::<Vec<_>>();

    let mut texts = owned(&TEXTS);
    texts.extend_from_slice(written);
    texts.extend(written.iter().flat_map(|text| {
        [
            format!("\"a\" .. {text} .. \"b\""),
            format!("\"a \" .. {text} .. \" b \" .. {text} .. \" c\""),
        ]
    }));

    [texts, owned(&NUMBERS), owned(&LISTS), owned(&RECORDS)]
}

/// Every way to give each parameter values of one kind.
fn suites(kinds: &[Vec<String>], parameters: usize) -> Vec<Vec<&[String]>> {
    (0..parameters).fold(vec![Vec::new()], |suites, _| {
        suites
            .iter()
            .flat_map(|suite| {
                kinds.iter().map(move |kind| {
                    let mut longer = suite.clone();
                    longer.push(kind.as_slice());
                    longer
                })
            })
            .collect()
    })
}

/// Values for each parameter, so that every pair of them comes together.
fn rows(suite: &[&[String]]) -> Vec<Vec<String>> {
    let count: usize = suite.iter().map(|values| values.len()).product();
    let round = suite[0].len();

    (0..count.min(MOST_ROWS))
        .map(|row| {
            suite
                .iter()
                .enumerate()
                .map(|(position, values)| {
                    values[(row + row / round * position) % values.len()].clone()
                })
                .collect()
        })
        .collect()
}

struct Suite {
    first: Example,
    examples: c_int,
}

fn answered(finder: &mut Finder, function: c_int, rows: &[Vec<String>]) -> Option<c_int> {
    let packed: Vec<String> = rows
        .iter()
        .map(|row| format!("{{ {}, n = {} }}", row.join(", "), row.len()))
        .collect();

    let given = finder
        .evaluated(&format!("return {{ {} }}", packed.join(", ")))
        .ok()?;

    let examples = finder.answered(given, function);
    finder.release(given);

    examples.ok()
}

/// The examples of a function that has several answers to these kinds of values.
fn tried(
    finder: &mut Finder,
    function: c_int,
    suite: &[&[String]],
) -> Option<(Answers, Option<Suite>)> {
    let rows = rows(suite);
    let first = answered(finder, function, &rows[..rows.len().min(FIRST_ROWS)])?;
    let answers = finder.answers(first);
    finder.release(first);

    if matches!(answers, Answers::None) {
        return Some((answers, None));
    }

    let examples = answered(finder, function, &rows)?;
    let answers = finder.answers(examples);

    if !matches!(answers, Answers::Several) {
        finder.release(examples);
        return Some((answers, None));
    }

    let first = Example {
        arguments: rows[0].clone(),
        wanted: Vec::new(),
    };

    Some((answers, Some(Suite { first, examples })))
}

fn agrees(finder: &mut Finder, call: &str, names: &[String], suites: &[Suite]) -> bool {
    let source = format!("return {{ |{}| -> {call} }}", names.join(", "));

    let Ok(calls) = finder.evaluated(&source) else {
        return false;
    };

    let agrees = suites
        .iter()
        .all(|suite| finder.fit(suite.examples, calls, 1) == Some(Fit::Exact));
    finder.release(calls);

    agrees
}

fn best_call(
    finder: &mut Finder,
    helper: &Helper,
    constants: &Constants,
    suite: &Suite,
) -> Option<String> {
    let names: Vec<String> = (0..helper.parameters.len()).map(parameter_name).collect();
    let mut best = None;

    for function in functions() {
        if calls_already(helper.source, function) {
            continue;
        }

        let mut ways = arrangements(function, &suite.first, constants);
        ways.sort_by_key(cost);

        let Some((Fit::Exact, index)) = finder.best(suite.examples, function, &ways, &names) else {
            continue;
        };

        let way = &ways[index];
        let rank = (cost(way), function.is_alias(), function.path.len());

        if best.as_ref().is_none_or(|(known, _)| rank < *known) {
            best = Some((rank, call_with(function, way, helper.parameters)));
        }
    }

    best.map(|(_, call)| call)
}

fn twin_call(literals: &str, helper: &Helper) -> Option<String> {
    let mut finder = Finder::new().ok()?;
    let Helper { name, source, .. } = helper;
    let function = finder
        .evaluated(&format!("{literals}{source}\nreturn {name}"))
        .ok()?;

    let (texts, numbers) = written_in(source);
    let kinds = values_of_each_kind(&texts);
    let suites = suites(&kinds, helper.parameters.len());
    let constants = Constants::written(texts, numbers);
    let mut known = Vec::new();

    for suite in suites {
        let (answers, suite) = tried(&mut finder, function, &suite)?;

        if matches!(answers, Answers::GivenBack) {
            return None;
        }

        let Some(suite) = suite else {
            continue;
        };

        if let Some(call) = best_call(&mut finder, helper, &constants, &suite) {
            return agrees(&mut finder, &call, helper.parameters, &known).then_some(call);
        }

        known.push(suite);
    }

    None
}

thread_local! {
    static KNOWN: RefCell<BTreeMap<String, Option<String>>> = const { RefCell::new(BTreeMap::new()) };
}

fn known_twin_call(literals: &str, helper: &Helper) -> Option<String> {
    let key = format!("{literals}{}", helper.source);

    if let Some(known) = KNOWN.with_borrow(|known| known.get(&key).cloned()) {
        return known;
    }

    let call = twin_call(literals, helper);
    KNOWN.with_borrow_mut(|known| known.insert(key, call.clone()));

    call
}

/// The small functions of an addon that a built-in one can stand in for. Only functions that work
/// on nothing but their inputs are tried.
pub fn twins(source: &str) -> Vec<Twin> {
    let analysis = analyse(source);
    let literals = literals(source, &analysis);

    analysis
        .outline
        .iter()
        .filter(|item| item.kind == OutlineKind::Function)
        .filter_map(|item| {
            let helper = Helper {
                name: &item.name,
                parameters: parameters(&analysis, item)?,
                source: &source[item.span.start..item.span.end],
            };

            let is_small = helper.source.len() <= LONGEST_HELPER
                && (1..=MOST_PARAMETERS).contains(&helper.parameters.len())
                && !reads_fields(helper.source);

            if !is_small || !helper.source.starts_with("local ") {
                return None;
            }

            Some(Twin {
                name: item.name.clone(),
                start: item.selection.start,
                end: item.selection.end,
                call: known_twin_call(&literals, &helper)?,
            })
        })
        .collect()
}

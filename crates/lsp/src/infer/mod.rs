mod bind;
mod certain;
mod library;
mod model;
mod modules;
mod uses;
mod walk;

use std::cell::OnceCell;
use std::rc::Rc;

use astral_lint::lint::{Fix, Problem, Severity};

use crate::analysis::Span;
use library::Library;
pub use model::{Function, Part, Type};
use modules::Modules;
pub use modules::{Module, ReadModule};
pub(crate) use walk::targets;

thread_local! {
    static LIBRARY: OnceCell<Rc<Library>> = const { OnceCell::new() };
}

fn sdk() -> Rc<Library> {
    LIBRARY.with(|library| {
        library
            .get_or_init(|| {
                Rc::new(Library::read(&[
                    crate::sdk_source(),
                    crate::library::source(),
                ]))
            })
            .clone()
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub span: Span,
    pub name: String,
    pub value: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InferredHint {
    pub offset: usize,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doubt {
    pub offset: usize,
    pub message: String,
}

/// Code that never does what it says, whatever it is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub span: Span,
    pub message: String,
    pub fix: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Inference {
    pub seen: Vec<Seen>,
    pub hints: Vec<InferredHint>,
    pub certain: Vec<Doubt>,
    pub possible: Vec<Doubt>,
    pub mistakes: Vec<Mistake>,
    pub record_fields: Vec<RecordField>,
    pub patterns: Vec<PatternUse>,
}

/// A place that writes or names the pattern of a text search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternUse {
    pub span: Span,
    pub pattern: String,
    /// `gmatch` takes a `^` at the start for the character itself.
    pub is_repeated: bool,
}

impl PatternUse {
    /// The pattern as the other searches read it.
    pub fn searched(&self) -> Vec<u8> {
        if self.is_repeated && self.pattern.starts_with('^') {
            format!("%{}", self.pattern).into_bytes()
        } else {
            self.pattern.clone().into_bytes()
        }
    }
}

/// A place that names a field of a record that the file declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordField {
    pub span: Span,
    pub record: String,
}

pub fn infer(source: &str, modules: ReadModule) -> Inference {
    walk::infer(source, &sdk(), &Modules::new(modules))
}

/// The files of an addon that is only one file.
pub fn alone(_module: &str) -> Option<String> {
    None
}

/// What the expression that ends at `end` is, also in a file with syntax errors.
pub fn type_at(source: &str, modules: ReadModule, end: usize) -> Option<Type> {
    walk::type_at(source, &sdk(), &Modules::new(modules), end)
}

/// Whether the call that ends at `end` gives exactly one value, as far as that is known.
pub fn gives_one_value(source: &str, modules: ReadModule, end: usize) -> bool {
    walk::gives_one_value(source, &sdk(), &Modules::new(modules), end)
}

pub fn class_members(class: &str) -> impl Iterator<Item = (String, Type)> {
    sdk().class_members(class).into_iter()
}

/// One of Pluto's own functions, such as `string.strip`.
pub fn builtin(path: &str) -> Option<Rc<Function>> {
    sdk().builtin(path).cloned()
}

/// What a file of the addon gives to the files that load it.
pub fn module(name: &str, modules: ReadModule) -> Option<Rc<Module>> {
    Modules::new(modules).load(name, &sdk())
}

/// The fields of a record that the file declares or that a file it loads shares.
pub fn record_fields(
    source: &str,
    record: &str,
    modules: ReadModule,
) -> impl Iterator<Item = (String, Type)> {
    walk::all_records(source, &sdk(), &Modules::new(modules))
        .remove(record)
        .unwrap_or_default()
        .into_iter()
}

impl Inference {
    pub fn at(&self, offset: usize) -> Option<String> {
        self.seen
            .iter()
            .find(|seen| seen.span.contains(offset))
            .and_then(|seen| Some((&seen.name, seen.value.label()?)))
            .filter(|(_, label)| label != "function")
            .map(|(name, label)| format!("{name}: {label}"))
    }
}

fn problems(source: &str, doubts: &[Doubt], severity: Severity) -> Vec<Problem> {
    doubts
        .iter()
        .map(|doubt| {
            let line = source[..doubt.offset].matches('\n').count() + 1;
            Problem::new(line, severity, doubt.message.clone())
        })
        .collect()
}

fn marked(source: &str, mistake: Mistake) -> Problem {
    let Span { start, end } = mistake.span;
    let problem = Problem::marking(source, start, end, Severity::Warning, mistake.message);

    match mistake.fix {
        Some(replacement) => problem.with_fix(Fix {
            start,
            end,
            replacement,
            title: None,
        }),
        None => problem,
    }
}

pub fn certain_problems(source: &str, modules: ReadModule) -> Vec<Problem> {
    let found = infer(source, modules);

    problems(source, &found.certain, Severity::Warning)
        .into_iter()
        .chain(
            found
                .mistakes
                .into_iter()
                .map(|mistake| marked(source, mistake)),
        )
        .collect()
}

pub fn possible_problems(source: &str, modules: ReadModule) -> Vec<Problem> {
    problems(source, &infer(source, modules).possible, Severity::Info)
}

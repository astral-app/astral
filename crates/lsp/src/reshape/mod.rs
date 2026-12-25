mod function;
mod matches;
mod moved;
mod place;
mod reader;
mod value;

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::Compile;
use crate::infer::ReadModule;
use crate::navigation::{Context, Edit};
use crate::reshape::reader::{Reader, apply};

pub const EXTRACT: &str = "refactor.extract";
pub const INLINE: &str = "refactor.inline";
pub const MOVE: &str = "refactor.move";
pub const REWRITE: &str = "refactor.rewrite";

/// What a change does to the files of an addon.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub edits: BTreeMap<PathBuf, Vec<Edit>>,
    /// A file that doesn't exist yet, with its text.
    pub created: Option<(PathBuf, String)>,
    /// Where the open file has a new name after the change, for the author to choose a better one.
    pub name: Option<usize>,
}

/// A change to the shape of the code, or why it can't be made here.
#[derive(Clone, Debug)]
pub struct Proposal {
    pub title: String,
    pub kind: &'static str,
    pub outcome: Result<Change, String>,
}

/// The part of the open file that the author selected.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub start: usize,
    pub end: usize,
}

impl Selection {
    fn trimmed(self, text: &str) -> Self {
        let selected = &text[self.start..self.end];
        let start = self.start + selected.len() - selected.trim_start().len();

        Self {
            start,
            end: start + selected.trim().len(),
        }
    }

    fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// The open file with a change made to it.
pub fn text_after(context: &Context, change: &Change) -> Option<String> {
    Some(apply(context.text, change.edits.get(&context.path)?))
}

/// A name that `after` uses more often without declaring it than `before`.
fn lost_name(before: &str, after: &str) -> Option<String> {
    let known = Reader::of(before).free_names();

    Reader::of(after)
        .free_names()
        .into_iter()
        .find(|(name, count)| known.get(name).is_none_or(|known| known < count))
        .map(|(name, _)| name)
}

/// Refuses a change to the open file after which it wouldn't compile or would lose a variable.
fn checked(
    before: &str,
    change: Change,
    path: &PathBuf,
    compile: Compile,
) -> Result<Change, String> {
    let Some(edits) = change.edits.get(path) else {
        return Ok(change);
    };

    let after = apply(before, edits);

    if let Some(problem) = compile(&after) {
        return Err(format!("the result wouldn't compile: {problem}"));
    }

    if let Some(name) = lost_name(before, &after) {
        return Err(format!("the new place doesn't know '{name}'"));
    }

    Ok(change)
}

/// Every change of shape that fits the selection.
pub fn proposals(
    context: &Context,
    modules: ReadModule,
    compile: Compile,
    selection: Selection,
    can_create: bool,
) -> Vec<Proposal> {
    if compile(context.text).is_some() {
        return Vec::new();
    }

    let reader = Reader::of(context.text);

    let in_file = |edits: Vec<Edit>, name: Option<usize>| Change {
        edits: BTreeMap::from([(context.path.clone(), edits)]),
        created: None,
        name,
    };

    let here = [
        value::extracted(&reader, modules, selection)
            .map(|found| ("Give this value a name", EXTRACT, found)),
        function::extracted(&reader, selection)
            .map(|found| ("Move the selected lines into a function", EXTRACT, found)),
        value::inlined(&reader, modules, selection)
            .map(|found| ("Put the value in place of this variable", INLINE, found)),
        matches::rewritten(&reader, selection)
            .map(|found| ("Turn this if into a match", REWRITE, found)),
    ];

    here.into_iter()
        .flatten()
        .map(|(title, kind, found)| Proposal {
            title: title.to_owned(),
            kind,
            outcome: found.and_then(|(edits, name)| {
                checked(context.text, in_file(edits, name), &context.path, compile)
            }),
        })
        .chain(moved::proposals(
            context, &reader, compile, selection, can_create,
        ))
        .collect()
}

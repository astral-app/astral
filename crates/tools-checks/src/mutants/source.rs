use std::collections::BTreeMap;

use serde_json::Value;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// One deliberate mistake, as `cargo mutants --list --json` names it.
#[derive(Clone, Debug)]
pub struct Mutant {
    pub id: u32,
    pub name: String,
    pub file: String,
    start: Place,
    end: Place,
    replacement: String,
}

/// A line counted from one and a column counted from zero, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    line: usize,
    column: usize,
}

impl Place {
    fn read(value: &Value) -> Option<Self> {
        let number = |key: &str| usize::try_from(value[key].as_u64()?).ok();

        Some(Self {
            line: number("line")?,
            column: number("column")?.checked_sub(1)?,
        })
    }
}

impl From<proc_macro2::LineColumn> for Place {
    fn from(place: proc_macro2::LineColumn) -> Self {
        Self {
            line: place.line,
            column: place.column,
        }
    }
}

/// Reads cargo-mutants' list. The numbers start at one; zero stands for the code as it is.
pub fn read_list(list: &str) -> Result<Vec<Mutant>, String> {
    let listed: Vec<Value> = serde_json::from_str(list).map_err(|error| error.to_string())?;

    listed
        .iter()
        .zip(1..)
        .map(|(mutant, id)| {
            let text = |key: &str| mutant[key].as_str().map(str::to_owned);

            Some(Mutant {
                id,
                name: text("name")?,
                file: text("file")?,
                start: Place::read(&mutant["span"]["start"])?,
                end: Place::read(&mutant["span"]["end"])?,
                replacement: text("replacement")?,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "cargo mutants lists its mutants in a way this does not read".to_owned())
}

#[derive(Default)]
struct Bodies {
    found: Vec<(Place, Place)>,
}

fn returns_opaque(signature: &syn::Signature) -> bool {
    struct Opaque(bool);

    impl Visit<'_> for Opaque {
        fn visit_type_impl_trait(&mut self, _: &syn::TypeImplTrait) {
            self.0 = true;
        }
    }

    let mut opaque = Opaque(false);
    opaque.visit_return_type(&signature.output);

    opaque.0
}

impl Bodies {
    fn add(&mut self, signature: &syn::Signature, block: &syn::Block) {
        if signature.constness.is_none() && !returns_opaque(signature) {
            let span = block.span();
            self.found.push((span.start().into(), span.end().into()));
        }
    }
}

impl<'ast> Visit<'ast> for Bodies {
    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        self.add(&function.sig, &function.block);
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        self.add(&function.sig, &function.block);
    }

    fn visit_trait_item_fn(&mut self, function: &'ast syn::TraitItemFn) {
        if let Some(block) = &function.default {
            self.add(&function.sig, block);
        }
    }
}

struct Offsets {
    lines: Vec<usize>,
}

impl Offsets {
    fn of(text: &str) -> Self {
        let breaks = text.match_indices('\n').map(|(index, _)| index + 1);

        Self {
            lines: std::iter::once(0).chain(breaks).collect(),
        }
    }

    fn byte(&self, text: &str, place: Place) -> Option<usize> {
        let line = *self.lines.get(place.line.checked_sub(1)?)?;

        text[line..]
            .char_indices()
            .map(|(index, _)| index)
            .chain([text.len() - line])
            .nth(place.column)
            .map(|column| line + column)
    }
}

/// Where the code of a mistake, or of a whole function with its mistakes, ended up. Lines count from one.
#[derive(Debug, PartialEq, Eq)]
pub struct Written {
    pub ids: Vec<u32>,
    pub first_line: usize,
    pub last_line: usize,
}

/// A source file that holds every mistake at once, each behind its number.
#[derive(Debug)]
pub struct Switched {
    pub text: String,
    /// Each mistake's own copy of the function.
    pub copies: Vec<Written>,
    /// Each function with all its copies.
    pub functions: Vec<Written>,
}

struct Edit {
    start: usize,
    end: usize,
    arms: Vec<(u32, String)>,
}

fn edits(text: &str, mutants: &[&Mutant]) -> Result<Vec<Edit>, String> {
    let parsed = syn::parse_file(text).map_err(|error| error.to_string())?;
    let mut bodies = Bodies::default();
    bodies.visit_file(&parsed);
    let offsets = Offsets::of(text);
    let mut edits = Vec::new();

    for (start, end) in bodies.found {
        let (Some(from), Some(to)) = (offsets.byte(text, start), offsets.byte(text, end)) else {
            continue;
        };
        let arms: Vec<(u32, String)> = mutants
            .iter()
            .filter(|mutant| mutant.start >= start && mutant.end <= end)
            .filter_map(|mutant| {
                let first = offsets.byte(text, mutant.start)?;
                let last = offsets.byte(text, mutant.end)?;

                Some((
                    mutant.id,
                    format!(
                        "{}{}{}",
                        &text[from..first],
                        mutant.replacement,
                        &text[last..to]
                    ),
                ))
            })
            .collect();

        if !arms.is_empty() {
            edits.push(Edit {
                start: from,
                end: to,
                arms,
            });
        }
    }

    edits.sort_by_key(|edit| edit.start);

    Ok(edits)
}

/// Writes all mistakes of one file into it. Each function asks which of its copies to run.
pub fn switch(text: &str, mutants: &[&Mutant]) -> Result<Switched, String> {
    let mut switched = Switched {
        text: String::with_capacity(text.len() * 2),
        copies: Vec::new(),
        functions: Vec::new(),
    };
    let mut done = 0;

    for edit in edits(text, mutants)? {
        let ids: Vec<u32> = edit.arms.iter().map(|(id, _)| *id).collect();
        let (first, last) = (ids[0], ids[ids.len() - 1]);
        let out = &mut switched.text;
        out.push_str(&text[done..edit.start]);
        let function_line = line_of(out);
        out.push_str(&format!(
            "{{ match crate::mutant_switch::active({first}, {last}) {{\n"
        ));

        for (id, body) in &edit.arms {
            out.push_str(&format!("{id} => "));
            let first_line = line_of(out);
            out.push_str(body);
            switched.copies.push(Written {
                ids: vec![*id],
                first_line,
                last_line: line_of(out),
            });
            out.push_str(",\n");
        }

        out.push_str("_ => ");
        out.push_str(&text[edit.start..edit.end]);
        out.push_str(",\n} }");
        switched.functions.push(Written {
            ids,
            first_line: function_line,
            last_line: line_of(out),
        });
        done = edit.end;
    }

    switched.text.push_str(&text[done..]);

    Ok(switched)
}

fn line_of(text: &str) -> usize {
    text.matches('\n').count() + 1
}

/// Groups mutants by the file they are in.
pub fn by_file(mutants: &[Mutant]) -> BTreeMap<String, Vec<&Mutant>> {
    let mut files: BTreeMap<String, Vec<&Mutant>> = BTreeMap::new();

    for mutant in mutants {
        files.entry(mutant.file.clone()).or_default().push(mutant);
    }

    files
}

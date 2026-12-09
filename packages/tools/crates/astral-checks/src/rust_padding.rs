use std::collections::BTreeSet;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, File, ImplItem, Item, ItemImpl, ItemMod, ItemTrait, Stmt, TraitItem};

use astral_tools_support::problems;

const GENERATED_MARKERS: [&str; 3] = ["@generated", "do not edit", "automatically generated"];
const HEADER_LINES: usize = 5;

/// One statement or item: its first line (attributes included), its last
/// line, and whether it needs a blank line between it and its neighbours.
struct Entry {
    start: usize,
    end: usize,
    apart: bool,
}

impl Entry {
    fn new(node: &impl Spanned, apart: impl FnOnce(bool) -> bool) -> Entry {
        let span = node.span();
        let (start, end) = (span.start().line, span.end().line);

        Entry {
            start,
            end,
            apart: apart(end > start),
        }
    }
}

struct Collector<'source> {
    text: Vec<&'source str>,
    missing: BTreeSet<usize>,
}

impl Collector<'_> {
    /// Lines between two neighbours are comments that belong to the one
    /// below, so the blank line goes right under the one above, unless one
    /// already separates them anywhere in that gap.
    fn sequence(&mut self, entries: &[Entry]) {
        for pair in entries.windows(2) {
            let (above, below) = (&pair[0], &pair[1]);
            let separated = (above.end..below.start - 1).any(|index| {
                self.text
                    .get(index)
                    .is_some_and(|line| line.trim().is_empty())
            });

            if (above.apart || below.apart) && below.start > above.end && !separated {
                self.missing.insert(above.end + 1);
            }
        }
    }
}

fn ends_in_block(expr: &Expr) -> bool {
    match expr {
        Expr::If(_)
        | Expr::ForLoop(_)
        | Expr::While(_)
        | Expr::Loop(_)
        | Expr::Match(_)
        | Expr::Unsafe(_)
        | Expr::Block(_)
        | Expr::Const(_)
        | Expr::Async(_)
        | Expr::TryBlock(_)
        | Expr::Closure(_)
        | Expr::Struct(_) => true,
        Expr::Assign(assign) => ends_in_block(&assign.right),
        _ => false,
    }
}

fn statement_ends_in_block(statement: &Stmt) -> bool {
    match statement {
        Stmt::Local(local) => local
            .init
            .as_ref()
            .is_some_and(|init| init.diverge.is_some() || ends_in_block(&init.expr)),
        Stmt::Expr(expr, _) => ends_in_block(expr),
        Stmt::Item(_) => true,
        Stmt::Macro(_) => false,
    }
}

fn item_groups(item: &Item) -> bool {
    match item {
        Item::Use(_)
        | Item::Const(_)
        | Item::Static(_)
        | Item::Type(_)
        | Item::ExternCrate(_)
        | Item::Macro(_) => true,
        Item::Mod(module) => module.content.is_none(),
        _ => false,
    }
}

fn impl_item_groups(item: &ImplItem) -> bool {
    matches!(
        item,
        ImplItem::Const(_) | ImplItem::Type(_) | ImplItem::Macro(_)
    )
}

fn trait_item_groups(item: &TraitItem) -> bool {
    match item {
        TraitItem::Const(_) | TraitItem::Type(_) | TraitItem::Macro(_) => true,
        TraitItem::Fn(function) => function.default.is_none(),
        _ => false,
    }
}

fn entries<T: Spanned>(nodes: &[T], groups: impl Fn(&T) -> bool) -> Vec<Entry> {
    nodes
        .iter()
        .map(|node| Entry::new(node, |multiline| multiline || !groups(node)))
        .collect()
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_file(&mut self, file: &'ast File) {
        self.sequence(&entries(&file.items, item_groups));
        visit::visit_file(self, file);
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if let Some((_, items)) = &module.content {
            self.sequence(&entries(items, item_groups));
        }

        visit::visit_item_mod(self, module);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        self.sequence(&entries(&block.items, impl_item_groups));
        visit::visit_item_impl(self, block);
    }

    fn visit_item_trait(&mut self, block: &'ast ItemTrait) {
        self.sequence(&entries(&block.items, trait_item_groups));
        visit::visit_item_trait(self, block);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let statements: Vec<Entry> = block
            .stmts
            .iter()
            .map(|statement| {
                Entry::new(statement, |multiline| {
                    multiline && statement_ends_in_block(statement)
                })
            })
            .collect();
        self.sequence(&statements);
        visit::visit_block(self, block);
    }
}

fn generated(source: &str) -> bool {
    source
        .lines()
        .take(HEADER_LINES)
        .take_while(|line| line.trim_start().starts_with("//"))
        .any(|line| {
            let lower = line.to_lowercase();
            GENERATED_MARKERS
                .iter()
                .any(|marker| lower.contains(marker))
        })
}

/// The 1-based lines that need a blank line inserted above them.
pub fn missing(source: &str) -> Vec<usize> {
    if generated(source) {
        return Vec::new();
    }

    let Ok(file) = syn::parse_file(source) else {
        return Vec::new();
    };

    let mut collector = Collector {
        text: source.lines().collect(),
        missing: BTreeSet::new(),
    };

    collector.visit_file(&file);
    collector.missing.into_iter().collect()
}

pub fn fix(source: &str) -> String {
    let lines = missing(source);

    if lines.is_empty() {
        return source.to_owned();
    }

    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    let mut fixed = String::with_capacity(source.len() + lines.len() * newline.len());
    let mut pending = lines.iter().peekable();

    for (index, text) in source.split_inclusive('\n').enumerate() {
        if pending.next_if(|&&line| line == index + 1).is_some() {
            fixed.push_str(newline);
        }

        fixed.push_str(text);
    }

    if syn::parse_file(&fixed).is_ok() {
        fixed
    } else {
        source.to_owned()
    }
}

pub fn check(files: &[String]) -> Result<(), String> {
    problems::check_files("rust padding lines", files, |source| {
        missing(source)
            .into_iter()
            .map(|line| {
                (
                    line,
                    "add a blank line above; multi-line blocks and items stand apart (`astral check --fix`)"
                        .to_owned(),
                )
            })
            .collect()
    })
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    problems::rewrite_files(files, fix)
}

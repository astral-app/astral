//! Tells a bug hunt which way every condition in a plugin went, and what it compared.

use core::ffi::{CStr, c_int};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_lint::syntax::concrete::{Node, parse};
use serde::Serialize;

use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::origins::Insertion;

const BRANCH: &str = "__astral_branch";
const BRANCH_GLOBAL: &CStr = c"__astral_branch";
const SEEN: &str = "__astral_seen";
const SEEN_GLOBAL: &CStr = c"__astral_seen";
const LONGEST_TEXT: usize = 256;
const MOST_PAIRS: usize = 32;
const COMPARISONS: [&str; 7] = ["==", "~=", "!=", "<", "<=", ">", ">="];
const SEARCHES: [&str; 5] = ["find", "match", "gmatch", "startswith", "contains"];
const UNWRAPPABLE: [&str; 4] = [
    "variable_declaration",
    "implicit_variable_declaration",
    "assignment_statement",
    "vararg_expression",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BranchKind {
    If,
    While,
    Repeat,
    And,
    Or,
    Ternary,
    Comparison,
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Site {
    pub chunk: String,
    pub line: usize,
    pub kind: BranchKind,
    pub text: String,
}

impl Site {
    /// Whether this site chooses between two ways, rather than only comparing values.
    pub fn is_branch(&self) -> bool {
        !matches!(self.kind, BranchKind::Comparison | BranchKind::Search)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Operand {
    Number(f64),
    Text(String),
}

impl Eq for Operand {}

impl PartialOrd for Operand {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Operand {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        match (self, other) {
            (Self::Number(left), Self::Number(right)) => left.total_cmp(right),
            (Self::Text(left), Self::Text(right)) => left.cmp(right),
            (Self::Number(_), Self::Text(_)) => core::cmp::Ordering::Less,
            (Self::Text(_), Self::Number(_)) => core::cmp::Ordering::Greater,
        }
    }
}

/// What ran since the last [`drain`]: sides of branches never taken before, and values compared.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Reached {
    pub sides: Vec<(usize, bool)>,
    pub pairs: Vec<(usize, Operand, Operand)>,
}

#[derive(Default)]
struct Hunt {
    sites: Vec<Site>,
    chunks: BTreeMap<String, (String, usize)>,
    runs: BTreeMap<usize, [u64; 2]>,
    left: BTreeMap<usize, Operand>,
    pairs: BTreeMap<usize, BTreeSet<(Operand, Operand)>>,
    fresh: Reached,
}

static HUNTING: AtomicBool = AtomicBool::new(false);
static HUNT: Mutex<Option<Hunt>> = Mutex::new(None);

fn hunt() -> MutexGuard<'static, Option<Hunt>> {
    HUNT.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn hunting() -> bool {
    HUNTING.load(Ordering::Relaxed)
}

/// Marks the branches of every plugin loaded from now on, or stops and forgets what was seen.
pub fn set_hunting(on: bool) {
    *hunt() = on.then(Hunt::default);
    HUNTING.store(on, Ordering::Relaxed);
}

pub fn sites() -> Vec<Site> {
    hunt()
        .as_ref()
        .map_or_else(Vec::new, |hunt| hunt.sites.clone())
}

pub fn drain() -> Reached {
    hunt()
        .as_mut()
        .map_or_else(Reached::default, |hunt| core::mem::take(&mut hunt.fresh))
}

struct Marker<'a> {
    source: &'a str,
    chunk: &'a str,
    line_starts: Vec<usize>,
    first: usize,
    sites: Vec<Site>,
    insertions: Vec<Insertion>,
}

impl Marker<'_> {
    fn site(&mut self, node: Node, kind: BranchKind) -> usize {
        let text = &self.source[node.start_byte()..node.end_byte()];
        self.sites.push(Site {
            chunk: self.chunk.to_owned(),
            line: self
                .line_starts
                .partition_point(|start| *start <= node.start_byte()),
            kind,
            text: clipped(text).to_owned(),
        });

        self.first + self.sites.len() - 1
    }

    fn wrap(&mut self, node: Node, opening: String) {
        self.insertions.push(Insertion {
            at: node.start_byte(),
            text: opening,
        });
        self.insertions.push(Insertion {
            at: node.end_byte(),
            text: ")".to_owned(),
        });
    }

    fn branch(&mut self, condition: Option<Node>, kind: BranchKind) {
        let Some(condition) = condition.filter(wrappable) else {
            return;
        };
        let id = self.site(condition, kind);
        self.wrap(condition, format!("{BRANCH}({id},"));
    }

    fn compared(&mut self, whole: Node, left: Node, right: Node, kind: BranchKind) {
        if !wrappable(&left) || !wrappable(&right) {
            return;
        }

        let id = self.site(whole, kind);
        self.wrap(left, format!("{SEEN}({id},0,"));
        self.wrap(right, format!("{SEEN}({id},1,"));
    }

    fn operator(&mut self, node: Node) {
        let sides = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        );
        let (Some(left), Some(right)) = sides else {
            return;
        };

        match self.source[left.end_byte()..right.start_byte()].trim() {
            "and" => self.branch(Some(left), BranchKind::And),
            "or" => self.branch(Some(left), BranchKind::Or),
            operator if COMPARISONS.contains(&operator) => {
                self.compared(node, left, right, BranchKind::Comparison);
            }
            _ => {}
        }
    }

    fn call(&mut self, node: Node) -> Option<()> {
        let name = node
            .child_by_field_name("name")
            .filter(|name| name.kind() == "method_index_expression")?;
        let receiver = name.child_by_field_name("table")?;
        let method = name.child_by_field_name("method")?;
        let arguments = node.child_by_field_name("arguments")?;
        let searched = &self.source[method.start_byte()..method.end_byte()];
        let given = arguments.named_children();
        let needle = *given.first()?;
        let bare = !self.source[arguments.start_byte()..].starts_with('(');
        let may_be_several = given.len() == 1 && needle.kind() == "function_call";

        if SEARCHES.contains(&searched) && !bare && !may_be_several {
            self.compared(node, receiver, needle, BranchKind::Search);
        }

        Some(())
    }

    fn visit(&mut self, node: Node) {
        let condition = node.child_by_field_name("condition");

        match node.kind() {
            "if_statement" | "elseif_statement" => self.branch(condition, BranchKind::If),
            "while_statement" => self.branch(condition, BranchKind::While),
            "repeat_statement" => self.branch(condition, BranchKind::Repeat),
            "ternary_expression" => self.branch(condition, BranchKind::Ternary),
            "binary_expression" => self.operator(node),
            "function_call" => {
                self.call(node);
            }
            _ => {}
        }

        for child in node.children() {
            self.visit(child);
        }
    }
}

fn wrappable(node: &Node) -> bool {
    !UNWRAPPABLE.contains(&node.kind())
}

fn clipped(text: &str) -> &str {
    &text[..text.floor_char_boundary(LONGEST_TEXT)]
}

/// Where `source` must report to [`install`]ed functions, or nothing when it does not parse.
/// Loading the same chunk again keeps its numbers.
pub(crate) fn insertions(chunk: &str, source: &str) -> Vec<Insertion> {
    let mut guard = hunt();
    let Some(hunt) = guard.as_mut() else {
        return Vec::new();
    };
    let tree = parse(source);

    if tree.root_node().has_error() {
        return Vec::new();
    }

    let known = hunt
        .chunks
        .get(chunk)
        .filter(|(seen, _)| seen == source)
        .map(|(_, first)| *first);
    let mut marker = Marker {
        source,
        chunk,
        line_starts: core::iter::once(0)
            .chain(source.match_indices('\n').map(|(at, _)| at + 1))
            .collect(),
        first: known.unwrap_or(hunt.sites.len()),
        sites: Vec::new(),
        insertions: Vec::new(),
    };
    marker.visit(tree.root_node());

    if known.is_none() {
        hunt.chunks
            .insert(chunk.to_owned(), (source.to_owned(), marker.first));
        hunt.sites.append(&mut marker.sites);
    }

    marker.insertions
}

/// `source` reporting every branch it takes. Lines stay the same.
pub fn mark(chunk: &str, source: &str) -> String {
    crate::origins::splice(source, insertions(chunk, source))
}

fn operand(lua: &mut Lua, index: c_int) -> Option<Operand> {
    match lua.kind(index) {
        lua::TNUMBER => Some(Operand::Number(lua.to_number(index))),
        lua::TSTRING => lua
            .text(index)
            .map(|text| Operand::Text(clipped(&text).to_owned())),
        _ => None,
    }
}

unsafe extern "C" fn branch(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    lua.set_top(2);
    let id = lua.to_integer(1) as usize;
    let side = lua.to_bool(2);

    if let Some(hunt) = hunt().as_mut() {
        let runs = &mut hunt.runs.entry(id).or_default()[usize::from(side)];
        *runs += 1;

        if *runs == 1 {
            hunt.fresh.sides.push((id, side));
        }
    }

    1
}

unsafe extern "C" fn seen(state: *mut LuaState) -> c_int {
    let mut lua = unsafe { Lua::from_raw(state) };
    lua.set_top(3);
    let id = lua.to_integer(1) as usize;
    let is_right = lua.to_integer(2) == 1;
    let value = operand(&mut lua, 3);

    if let Some(hunt) = hunt().as_mut() {
        if is_right {
            if let (Some(left), Some(right)) = (hunt.left.remove(&id), value) {
                let pairs = hunt.pairs.entry(id).or_default();

                if pairs.len() < MOST_PAIRS && pairs.insert((left.clone(), right.clone())) {
                    hunt.fresh.pairs.push((id, left, right));
                }
            }
        } else if let Some(value) = value {
            hunt.left.insert(id, value);
        } else {
            hunt.left.remove(&id);
        }
    }

    1
}

/// Lets marked source run in this state.
pub fn install(lua: &mut Lua) {
    lua.push_function(branch);
    lua.set_global(BRANCH_GLOBAL);
    lua.push_function(seen);
    lua.set_global(SEEN_GLOBAL);
}

//! Tells the studio which way every condition in a plugin went, and what it compared: a bug hunt
//! once for each way, and a question about one handler in the order it happened.

use core::ffi::c_int;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_lint::syntax::concrete::{Node, parse};
use serde::Serialize;

use crate::api::{self as lua, Outcome};
use crate::callbacks;
use crate::debugger::{HIDDEN, defined_at, described};
use crate::handle::Lua;
use crate::live_values::is_private;
use crate::origins::Insertion;

const BRANCH: &str = "__astral_branch";
const BRANCH_GLOBAL: &str = "__astral_branch";
const SEEN: &str = "__astral_seen";
const SEEN_GLOBAL: &str = "__astral_seen";
const ENTERED: &str = "__astral_entered";
const ENTERED_GLOBAL: &str = "__astral_entered";
const HANDED: &str = "__astral_handed";
const HANDED_GLOBAL: &str = "__astral_handed";
const LONGEST_TEXT: usize = 256;
const LONGEST_TRAIL: usize = 1 << 16;
const MOST_PAIRS: usize = 32;
const COMPARISONS: [&str; 7] = ["==", "~=", "!=", "<", "<=", ">", ">="];
const SEARCHES: [&str; 5] = ["find", "match", "gmatch", "startswith", "contains"];

const UNWRAPPABLE: [&str; 5] = [
    "named_condition",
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
    Function,
    Return,
    Callback,
    Statement,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Site {
    pub chunk: String,
    pub at: usize,
    pub end: usize,
    pub line: usize,
    pub kind: BranchKind,
    pub text: String,
    /// The function this is written in, which is a site itself. Only known while following.
    pub function: Option<usize>,
    /// The condition around this and the way it has to go to get here. Only known while following.
    pub guard: Option<(usize, bool)>,
}

impl Site {
    /// Whether this site chooses between two ways, rather than only comparing values.
    pub fn is_branch(&self) -> bool {
        !matches!(
            self.kind,
            BranchKind::Comparison
                | BranchKind::Search
                | BranchKind::Function
                | BranchKind::Return
                | BranchKind::Callback
                | BranchKind::Statement
        )
    }
}

/// One thing a followed plugin did, by the number of the [`Site`] where it did it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passed {
    Entered(usize),
    Returned(usize),
    Went(usize, bool),
    /// What a condition that compares nothing itself came to.
    Was(usize, String),
    Compared(usize, String, String),
}

/// A callback a plugin gave to an API, and what it had registered just before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub site: usize,
    pub chunk: String,
    pub line: usize,
    pub patches: usize,
    pub inserts: usize,
    pub last_event: u64,
}

#[derive(Default)]
struct Follow {
    trail: Vec<Passed>,
    left: BTreeMap<usize, String>,
    stepped: BTreeMap<usize, usize>,
    handed: Vec<Handed>,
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
    follow: Option<Follow>,
}

static HUNTING: AtomicBool = AtomicBool::new(false);
static FOLLOWING: AtomicBool = AtomicBool::new(false);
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
    FOLLOWING.store(false, Ordering::Relaxed);
    HUNTING.store(on, Ordering::Relaxed);
}

/// Marks every plugin loaded from now on so that [`trail`] tells what it did, in order.
pub fn set_following(on: bool) {
    *hunt() = on.then(|| Hunt {
        follow: Some(Follow::default()),
        ..Hunt::default()
    });
    FOLLOWING.store(on, Ordering::Relaxed);
    HUNTING.store(on, Ordering::Relaxed);
}

/// What followed plugins did since the last call.
pub fn trail() -> Vec<Passed> {
    hunt()
        .as_mut()
        .and_then(|hunt| hunt.follow.as_mut())
        .map_or_else(Vec::new, |follow| core::mem::take(&mut follow.trail))
}

/// How often each statement of followed plugins started since the last call.
pub fn stepped() -> BTreeMap<usize, usize> {
    hunt()
        .as_mut()
        .and_then(|hunt| hunt.follow.as_mut())
        .map_or_else(BTreeMap::new, |follow| core::mem::take(&mut follow.stepped))
}

/// The callbacks followed plugins gave to an API so far.
pub fn handed() -> Vec<Handed> {
    hunt()
        .as_ref()
        .and_then(|hunt| hunt.follow.as_ref())
        .map_or_else(Vec::new, |follow| follow.handed.clone())
}

fn pass(hunt: &mut Hunt, passed: Passed) {
    if let Some(follow) = &mut hunt.follow
        && follow.trail.len() < LONGEST_TRAIL
    {
        follow.trail.push(passed);
    }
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
    follows: bool,
    function: Option<usize>,
    guard: Option<(usize, bool)>,
}

impl Marker<'_> {
    fn site(&mut self, node: Node, kind: BranchKind) -> usize {
        let text = &self.source[node.start_byte()..node.end_byte()];
        self.sites.push(Site {
            chunk: self.chunk.to_owned(),
            at: node.start_byte(),
            end: node.end_byte(),
            line: self
                .line_starts
                .partition_point(|start| *start <= node.start_byte()),
            kind,
            text: clipped(text).to_owned(),
            function: self.function,
            guard: self.guard,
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

    fn branch(&mut self, condition: Option<Node>, kind: BranchKind) -> Option<usize> {
        let condition = condition.filter(wrappable)?;
        let id = self.site(condition, kind);
        self.wrap(condition, format!("{BRANCH}({id},"));

        Some(id)
    }

    fn insert(&mut self, at: usize, text: String) {
        self.insertions.push(Insertion { at, text });
    }

    fn enter(&mut self, node: Node) {
        let id = self.site(node, BranchKind::Function);
        self.function = Some(id);
        self.guard = None;

        if node.kind() == "lambda_expression" {
            if let Some(body) = node.child_by_field_name("body") {
                if body.kind() == "block" {
                    self.insert(body.start_byte(), format!("{ENTERED}({id});"));
                    return;
                }

                self.insert(body.start_byte(), format!("({ENTERED}({id}) or ("));
                self.insert(body.end_byte(), "))".to_owned());
            }

            return;
        }

        let start = if node.kind() == "chunk" {
            Some(0)
        } else {
            node.child_by_field_name("body")
                .or_else(|| node.children().last())
                .map(|body| body.start_byte())
        };

        if let Some(at) = start {
            self.insert(at, format!("{ENTERED}({id});"));
        }
    }

    fn step(&mut self, parent: Node, node: Node) {
        let is_statement = matches!(parent.kind(), "block" | "chunk")
            && node.is_named()
            && !matches!(
                node.kind(),
                "comment" | "return_statement" | "empty_statement"
            );

        if self.follows && is_statement {
            let id = self.site(node, BranchKind::Statement);
            self.insert(node.start_byte(), format!(" {ENTERED}({id});"));
        }
    }

    fn leave(&mut self, node: Node) {
        let id = self.site(node, BranchKind::Return);
        self.insert(node.start_byte(), format!("{ENTERED}({id});"));
    }

    fn hand_over(&mut self, node: Node) {
        for argument in callbacks::given(self.source, &node) {
            let id = self.site(argument, BranchKind::Callback);
            self.wrap(argument, format!("{HANDED}({id},"));
        }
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
            "and" => {
                self.branch(Some(left), BranchKind::And);
            }
            "or" => {
                self.branch(Some(left), BranchKind::Or);
            }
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
        if node.is_constant() {
            return;
        }

        let around = (self.function, self.guard);
        let condition = node.child_by_field_name("condition");
        let mut chosen = None;

        match node.kind() {
            "if_statement" | "elseif_statement" => {
                chosen = self.branch(condition, BranchKind::If);
            }
            "while_statement" => chosen = self.branch(condition, BranchKind::While),
            "repeat_statement" => {
                self.branch(condition, BranchKind::Repeat);
            }
            "ternary_expression" => {
                self.branch(condition, BranchKind::Ternary);
            }
            "binary_expression" => self.operator(node),
            "return_statement" if self.follows => self.leave(node),
            "chunk" | "function_declaration" | "function_definition" | "lambda_expression"
                if self.follows =>
            {
                self.enter(node);
            }
            "function_call" => {
                if self.follows {
                    self.hand_over(node);
                }

                self.call(node);
            }
            _ => {}
        }

        let inside = self.guard;

        for child in node.children() {
            self.guard = match (chosen, child.field_name()) {
                (Some(id), Some("consequence" | "body")) => Some((id, true)),
                (Some(id), Some("alternative")) => Some((id, false)),
                _ => inside,
            };

            self.step(node, child);
            self.visit(child);
        }

        (self.function, self.guard) = around;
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
        follows: hunt.follow.is_some(),
        function: None,
        guard: None,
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
        lua::Type::Number => Some(Operand::Number(lua.to_number(index))),
        lua::Type::String => lua
            .text(index)
            .map(|text| Operand::Text(clipped(&text).to_owned())),
        _ => None,
    }
}

fn branch(lua: &mut Lua) -> Outcome {
    lua.set_top(2);
    let id = lua.to_integer(1) as usize;
    let side = lua.to_bool(2);
    let shown = FOLLOWING.load(Ordering::Relaxed).then(|| described(lua, 2));

    if let Some(hunt) = hunt().as_mut() {
        let runs = &mut hunt.runs.entry(id).or_default()[usize::from(side)];
        *runs += 1;

        if *runs == 1 {
            hunt.fresh.sides.push((id, side));
        }

        pass(hunt, Passed::Went(id, side));

        if let Some(shown) = shown {
            let shown = if hunt
                .sites
                .get(id)
                .is_some_and(|site| is_private(&site.text))
            {
                HIDDEN.to_owned()
            } else {
                shown
            };

            pass(hunt, Passed::Was(id, shown));
        }
    }

    Ok(1)
}

fn seen(lua: &mut Lua) -> Outcome {
    lua.set_top(3);
    let id = lua.to_integer(1) as usize;
    let is_right = lua.to_integer(2) == 1;
    let value = operand(lua, 3);
    let shown = FOLLOWING.load(Ordering::Relaxed).then(|| described(lua, 3));

    if let Some(hunt) = hunt().as_mut() {
        if let (Some(follow), Some(shown)) = (&mut hunt.follow, shown) {
            if !is_right {
                follow.left.insert(id, shown);
            } else if let Some(left) = follow.left.remove(&id) {
                pass(hunt, Passed::Compared(id, left, shown));
            }
        }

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

    Ok(1)
}

fn entered(lua: &mut Lua) -> Outcome {
    let id = lua.to_integer(1) as usize;

    if let Some(hunt) = hunt().as_mut() {
        let kind = hunt.sites.get(id).map(|site| site.kind);

        if matches!(kind, Some(BranchKind::Statement | BranchKind::Return))
            && let Some(follow) = &mut hunt.follow
        {
            *follow.stepped.entry(id).or_default() += 1;
        }

        match kind {
            Some(BranchKind::Statement) => {}
            Some(BranchKind::Return) => pass(hunt, Passed::Returned(id)),
            _ => pass(hunt, Passed::Entered(id)),
        }
    }

    Ok(0)
}

fn hand(lua: &mut Lua) -> Outcome {
    lua.set_top(2);
    let site = lua.to_integer(1) as usize;
    let registered = lua.plugin().map_or((0, 0, 0), |plugin| {
        (
            plugin.node_patches.len(),
            plugin.node_inserts.len(),
            plugin
                .event_callbacks
                .last_key_value()
                .map_or(0, |(id, _)| *id),
        )
    });

    if let Some((chunk, line)) = defined_at(lua, 2)
        && let Some(follow) = hunt().as_mut().and_then(|hunt| hunt.follow.as_mut())
        && follow.handed.len() < LONGEST_TRAIL
    {
        let (patches, inserts, last_event) = registered;
        follow.handed.push(Handed {
            site,
            chunk,
            line,
            patches,
            inserts,
            last_event,
        });
    }

    Ok(1)
}

/// Lets marked source run in this state without reporting anything.
pub fn ignore(lua: &mut Lua) {
    for name in [ENTERED_GLOBAL, HANDED_GLOBAL, BRANCH_GLOBAL, SEEN_GLOBAL] {
        lua.push_function(crate::origins::last_argument);
        lua.set_global(name);
    }
}

/// Lets marked source run in this state.
pub fn install(lua: &mut Lua) {
    lua.push_function(entered);
    lua.set_global(ENTERED_GLOBAL);
    lua.push_function(hand);
    lua.set_global(HANDED_GLOBAL);
    lua.push_function(branch);
    lua.set_global(BRANCH_GLOBAL);
    lua.push_function(seen);
    lua.set_global(SEEN_GLOBAL);
}

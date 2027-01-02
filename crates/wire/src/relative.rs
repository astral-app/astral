use super::children::{NodeRecord, created_record, node_record, wire_discord_parent};
use super::format::{Span, batch_of, wire_creation, wire_parent_of};
use super::insert::{known_children, list_children};

pub const NEAREST: u8 = b'N';
pub const AROUND: u8 = b'A';
pub const AFTER: u8 = b'F';
const END: u8 = 0x1d;
const NEXT_CONDITION: u8 = 0x1f;
const NEXT_FIELD: u8 = 0x1c;
const HIGHEST_CLIMB: usize = 8;
const MOST_SEARCHED: usize = 256;
const MOST_CONDITIONS: usize = 4;

/// What an element has to be. An empty field is not asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Condition<'a> {
    kind: &'a [u8],
    identifier: &'a [u8],
    label: &'a [u8],
    text: &'a [u8],
    source: &'a [u8],
}

/// Where an element is, told from the elements near it instead of counted steps.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Relative<'a> {
    way: u8,
    conditions: Vec<Condition<'a>>,
    steps: &'a [u8],
}

/// The elements of a batch and those drawn before it.
#[derive(Clone, Copy)]
pub struct Elements<'a> {
    pub bytes: *const u8,
    pub spans: &'a [Span],
}

fn condition(text: &[u8]) -> Option<Condition<'_>> {
    let mut read = Condition::default();

    for field in text.split(|byte| *byte == NEXT_FIELD) {
        let (name, value) = field.split_first()?;

        if value.is_empty() {
            return None;
        }

        match name {
            b't' => read.kind = value,
            b'i' => read.identifier = value,
            b'l' => read.label = value,
            b'x' => read.text = value,
            b's' => read.source = value,
            _ => return None,
        }
    }

    Some(read)
}

fn parse(steps: &[u8]) -> Option<Relative<'_>> {
    let (way, rest) = steps.split_first()?;
    let end = rest.iter().position(|byte| *byte == END)?;
    let conditions: Vec<Condition<'_>> = rest[..end]
        .split(|byte| *byte == NEXT_CONDITION)
        .map(condition)
        .collect::<Option<_>>()?;
    let steps = &rest[end + 1..];

    let fits = match *way {
        NEAREST | AFTER => conditions.len() == 1,
        AROUND => conditions.len() <= MOST_CONDITIONS,
        _ => false,
    };

    (fits && steps.iter().all(|step| is_step(*step))).then_some(Relative {
        way: *way,
        conditions,
        steps,
    })
}

pub fn is_step(step: u8) -> bool {
    matches!(step, b'>' | b'^' | b'+')
}

/// Whether a text may be an element's id followed by steps from it.
pub(crate) fn may_end_in_steps(text: &[u8]) -> bool {
    text.last()
        .is_some_and(|last| *last == END || is_step(*last))
}

pub fn is_relative(steps: &[u8]) -> bool {
    parse(steps).is_some()
}

impl Condition<'_> {
    fn meets(&self, record: &NodeRecord) -> bool {
        (self.kind.is_empty() || record.kind.as_bytes() == self.kind)
            && record.identifier.as_bytes().starts_with(self.identifier)
            && (self.label.is_empty() || record.label.as_bytes() == self.label)
            && (self.text.is_empty() || record.text.as_bytes() == self.text)
            && record.source.as_bytes().starts_with(self.source)
    }
}

impl Elements<'_> {
    /// The elements as they are on screen, without a batch that changes them.
    pub const DRAWN: Self = Elements {
        bytes: core::ptr::null(),
        spans: &[],
    };

    pub fn parent(&self, node: i32) -> i32 {
        let parent =
            unsafe { wire_parent_of(self.bytes, self.spans.as_ptr(), self.spans.len(), node) };

        if parent > 0 {
            parent
        } else {
            wire_discord_parent(node)
        }
    }

    pub fn children(&self, node: i32) -> Vec<i32> {
        list_children(self.bytes, self.spans, node).unwrap_or_else(|| known_children(node))
    }

    fn record(&self, node: i32) -> NodeRecord {
        let created =
            unsafe { wire_creation(self.spans.as_ptr(), self.spans.len(), node).as_ref() };

        match created {
            Some(created) => created_record(batch_of(self.bytes, created), created),
            None => node_record(node).unwrap_or_default(),
        }
    }

    fn step(&self, node: i32, step: u8) -> i32 {
        match step {
            b'^' => self.parent(node),
            b'+' => {
                let siblings = self.children(self.parent(node));

                siblings
                    .iter()
                    .position(|sibling| *sibling == node)
                    .and_then(|place| siblings.get(place + 1))
                    .copied()
                    .unwrap_or(0)
            }
            _ => self.children(node).first().copied().unwrap_or(0),
        }
    }

    pub fn follow(&self, node: i32, steps: &[u8]) -> i32 {
        steps.iter().fold(
            node,
            |node, step| {
                if node > 0 { self.step(node, *step) } else { 0 }
            },
        )
    }

    /// The elements whose children `steps` go through, as what they lead to changes with those.
    pub fn listed_by(&self, mut node: i32, steps: &[u8]) -> Vec<i32> {
        let mut listed = Vec::new();

        if is_relative(steps) {
            find(*self, node, steps, &mut listed);
            return listed;
        }

        for step in steps {
            let list = match *step {
                b'^' => 0,
                b'+' => self.parent(node),
                _ => node,
            };

            if list > 0 {
                listed.push(list);
            }

            node = self.step(node, *step);

            if node <= 0 {
                break;
            }
        }

        listed
    }

    fn above(&self, node: i32) -> Vec<i32> {
        std::iter::successors(Some(node), |node| Some(self.parent(*node)))
            .take_while(|node| *node > 0)
            .take(MOST_SEARCHED)
            .collect()
    }

    fn smallest_holding(&self, nodes: &[i32]) -> i32 {
        let Some((first, others)) = nodes.split_first() else {
            return 0;
        };

        let others: Vec<Vec<i32>> = others.iter().map(|node| self.above(*node)).collect();

        self.above(*first)
            .into_iter()
            .skip(1)
            .find(|holder| {
                others
                    .iter()
                    .all(|above| above.iter().skip(1).any(|node| node == holder))
            })
            .unwrap_or(0)
    }
}

fn after(
    elements: Elements,
    anchor: i32,
    condition: &Condition,
    searched: &mut Vec<i32>,
) -> Option<i32> {
    let parent = elements.parent(anchor);
    let siblings = elements.children(parent);
    let place = siblings.iter().position(|sibling| *sibling == anchor)?;
    let following = siblings.iter().skip(place + 1).take(MOST_SEARCHED);
    searched.push(parent);

    following.copied().find(|sibling| {
        searched.push(*sibling);
        condition.meets(&elements.record(*sibling))
    })
}

struct Search<'a, 'b> {
    elements: Elements<'a>,
    conditions: &'b [Condition<'b>],
    found: Vec<Option<i32>>,
    searched: &'b mut Vec<i32>,
}

impl Search<'_, '_> {
    fn is_done(&self) -> bool {
        self.found.iter().all(Option::is_some) || self.searched.len() >= MOST_SEARCHED
    }

    fn below(&mut self, scope: i32, seen: i32) {
        let mut waiting = vec![scope];

        while let Some(node) = waiting.pop() {
            if self.is_done() {
                return;
            }

            self.searched.push(node);

            if node != scope {
                self.note(node);
            }

            let children = self.elements.children(node);
            waiting.extend(children.into_iter().rev().filter(|child| *child != seen));
        }
    }

    fn note(&mut self, node: i32) {
        let record = self.elements.record(node);

        for (condition, found) in self.conditions.iter().zip(&mut self.found) {
            if found.is_none() && condition.meets(&record) {
                *found = Some(node);
            }
        }
    }
}

/// The element the steps describe, or 0. `searched` gets every element whose change can change
/// the answer.
pub fn find(elements: Elements, anchor: i32, steps: &[u8], searched: &mut Vec<i32>) -> i32 {
    let Some(relative) = parse(steps) else {
        return 0;
    };

    if relative.way == AFTER {
        let sibling = after(elements, anchor, &relative.conditions[0], searched);

        return sibling.map_or(0, |sibling| elements.follow(sibling, relative.steps));
    }

    let mut search = Search {
        elements,
        conditions: &relative.conditions,
        found: vec![None; relative.conditions.len()],
        searched,
    };

    let (mut scope, mut seen) = (anchor, 0);

    for _ in 0..=HIGHEST_CLIMB {
        search.below(scope, seen);
        seen = scope;
        scope = elements.parent(scope);

        if search.is_done() || scope <= 0 {
            break;
        }
    }

    let Some(mut nodes) = search.found.into_iter().collect::<Option<Vec<i32>>>() else {
        return 0;
    };

    let target = if relative.way == NEAREST {
        nodes[0]
    } else {
        if seen != anchor {
            nodes.push(anchor);
        }

        elements.smallest_holding(&nodes)
    };

    if target > 0 {
        elements.follow(target, relative.steps)
    } else {
        0
    }
}

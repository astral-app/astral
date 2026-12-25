use std::collections::BTreeMap;
use std::ops::Range;

use crate::mask::masked;
use crate::syntax::concrete::{Node, Tree, parse, tokens};

use super::{TAB_WIDTH, layout::layout};

const MOST_ROUNDS: usize = 24;
const WIDE_OPERAND: usize = 60;
const SHORT_VALUES: [&str; 6] = ["number", "string", "true", "false", "nil", "identifier"];
const CHOICES: [&str; 2] = ["and", "or"];
const CONCATENATION: [&str; 1] = [".."];

const BLOCKS: [&str; 7] = [
    "function_definition",
    "function_declaration",
    "if_statement",
    "for_statement",
    "while_statement",
    "do_statement",
    "method_declaration",
];

const BLOCK_WORDS: [&str; 3] = ["else_statement", "elseif_statement", "end"];
const WITH_FIELDS: [&str; 2] = ["table_constructor", "function_definition"];

const UNBREAKABLE: [&str; 4] = [
    "interpolated_string",
    "string",
    "preprocessor_statement",
    "define_statement",
];

/// New text for the blanks between two tokens, by where they are.
type Breaks = BTreeMap<usize, (usize, &'static str)>;

struct Page<'a> {
    source: &'a str,
    most: usize,
    /// The start and end of each token, comments too.
    tokens: Vec<[usize; 2]>,
}

fn width(text: &str) -> usize {
    text.chars()
        .map(|character| if character == '\t' { TAB_WIDTH } else { 1 })
        .sum()
}

impl Page<'_> {
    fn before(&self, place: usize) -> Option<[usize; 2]> {
        let index = self.tokens.partition_point(|token| token[0] < place);

        index.checked_sub(1).map(|index| self.tokens[index])
    }

    fn after(&self, place: usize) -> Option<[usize; 2]> {
        let index = self.tokens.partition_point(|token| token[0] < place);

        self.tokens.get(index).copied()
    }

    fn ends_line(&self, [start, end]: [usize; 2]) -> bool {
        self.source[start..end].starts_with("--") && self.source[end..].starts_with('\n')
    }

    /// Breaks the line in front of the token at a place, unless it is broken there.
    fn break_before(&self, place: usize, text: &'static str, breaks: &mut Breaks) {
        let (Some([_, end]), Some(next)) = (self.before(place), self.after(place)) else {
            return;
        };

        if !self.source[end..next[0]].contains('\n') && !self.ends_line(next) {
            breaks.insert(end, (next[0], text));
        }
    }

    fn line_of(&self, place: usize) -> Range<usize> {
        let start = self.source[..place]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        let end = self.source[place..]
            .find('\n')
            .map_or(self.source.len(), |newline| place + newline);

        start..end
    }

    fn column(&self, place: usize) -> usize {
        width(&self.source[self.line_of(place).start..place])
    }

    fn is_on_one_line(&self, node: Node) -> bool {
        !self.source[node.start_byte()..node.end_byte()].contains('\n')
    }
}

fn group_breaks(page: &Page, node: Node) -> Breaks {
    let mut breaks = Breaks::new();
    let children: Vec<Node> = node.children().collect();
    let elements = node.named_children();
    let holds_chain = elements.iter().any(|element| {
        is_whole_chain(*element, &CHOICES) || is_whole_chain(*element, &CONCATENATION)
    });

    let least = if node.kind() == "table_constructor" || holds_chain {
        1
    } else {
        2
    };

    let ([open, .., close], Some(last)) = (children.as_slice(), elements.last()) else {
        return breaks;
    };

    if elements.len() < least || !["(", "{"].contains(&open.kind()) {
        return breaks;
    }

    page.break_before(open.end_byte(), "\n", &mut breaks);

    for comma in children
        .iter()
        .filter(|child| [",", ";"].contains(&child.kind()))
    {
        page.break_before(comma.end_byte(), "\n", &mut breaks);
    }

    let has_comma = children[children.len() - 2].kind() == ",";

    let ending = if node.kind() == "table_constructor" && !has_comma {
        ",\n"
    } else {
        "\n"
    };

    let follows_value = page
        .before(close.start_byte())
        .is_some_and(|token| token[0] < last.end_byte() || has_comma);

    if follows_value {
        page.break_before(close.start_byte(), ending, &mut breaks);
    }

    breaks
}

fn is_short_field(node: Node) -> bool {
    node.kind() == "field"
        && node
            .child_by_field_name("value")
            .is_some_and(|value| SHORT_VALUES.contains(&value.kind()))
}

/// Only breaks where a line is full, for a table that already holds rows of short values.
fn row_breaks(page: &Page, node: Node) -> Option<Breaks> {
    let children: Vec<Node> = node.children().collect();

    let [open, first, ..] = children.as_slice() else {
        return None;
    };

    let in_rows = page.source[open.end_byte()..first.start_byte()].contains('\n')
        && node.named_children().into_iter().all(is_short_field);

    if !in_rows {
        return None;
    }

    let mut breaks = Breaks::new();

    for pair in children[1..].windows(2) {
        if pair[0].kind() == ","
            && page.column(pair[1].end_byte()) < page.most
            && children
                .iter()
                .find(|child| child.is_named() && child.start_byte() > pair[1].start_byte())
                .is_some_and(|next| page.column(next.end_byte()) >= page.most)
        {
            page.break_before(pair[1].end_byte() + 1, "\n", &mut breaks);
        }
    }

    Some(breaks)
}

fn argument_breaks(page: &Page, node: Node) -> Breaks {
    let elements = node.named_children();

    if let Some((last, others)) = elements.split_last()
        && WITH_FIELDS.contains(&last.kind())
        && !others
            .iter()
            .any(|other| WITH_FIELDS.contains(&other.kind()))
        && page.is_on_one_line(node)
    {
        let head = last
            .child_by_field_name("parameters")
            .map_or(last.start_byte() + 1, |parameters| parameters.end_byte());

        let breaks = if last.kind() == "table_constructor" {
            group_breaks(page, *last)
        } else {
            block_breaks(page, *last)
        };

        if page.column(head) <= page.most && !breaks.is_empty() {
            return breaks;
        }
    }

    group_breaks(page, node)
}

fn block_breaks(page: &Page, node: Node) -> Breaks {
    let mut breaks = Breaks::new();

    if !page.is_on_one_line(node) {
        return breaks;
    }

    let mut waiting = vec![node];
    let mut statements = 0;

    while let Some(node) = waiting.pop() {
        for child in node.children() {
            if child.kind() == "block" {
                for statement in child.named_children() {
                    if page.source[statement.start_byte()..].starts_with('(') {
                        return Breaks::new();
                    }

                    statements += 1;
                    page.break_before(statement.start_byte(), "\n", &mut breaks);
                }
            } else if BLOCK_WORDS.contains(&child.kind()) {
                page.break_before(child.start_byte(), "\n", &mut breaks);

                if child.is_named() {
                    waiting.push(child);
                }
            }
        }
    }

    if statements == 0 {
        Breaks::new()
    } else {
        breaks
    }
}

fn operator<'t>(node: Node<'t>, wanted: &[&str]) -> Option<Node<'t>> {
    node.child_by_field_name("operator")
        .filter(|operator| node.kind() == "binary_expression" && wanted.contains(&operator.kind()))
}

/// The operators and operands of `a and b or c`, from left to right.
fn chain<'t>(node: Node<'t>, wanted: &[&str], found: &mut Vec<(Option<Node<'t>>, Node<'t>)>) {
    let mut waiting = vec![(None, node)];

    while let Some((before, node)) = waiting.pop() {
        let sides = operator(node, wanted).and_then(|operator| {
            Some((
                operator,
                node.child_by_field_name("left")?,
                node.child_by_field_name("right")?,
            ))
        });

        match sides {
            Some((operator, left, right)) => {
                waiting.push((Some(operator), right));
                waiting.push((before, left));
            }
            None => found.push((before, node)),
        }
    }
}

fn is_whole_chain(node: Node, wanted: &[&str]) -> bool {
    operator(node, wanted).is_some()
        && !node
            .parent()
            .is_some_and(|parent| operator(parent, wanted).is_some())
}

/// Whether a table or a function at the end of an operand is the better place to break.
fn ends_with_fields(node: Node) -> bool {
    let mut last = node;

    while let Some(inner) = last.named_children().pop() {
        if WITH_FIELDS.contains(&last.kind()) || inner.end_byte() < last.end_byte() - 1 {
            break;
        }

        last = inner;
    }

    WITH_FIELDS.contains(&last.kind())
}

fn choice_breaks(page: &Page, node: Node) -> Breaks {
    let mut parts = Vec::new();
    let mut breaks = Breaks::new();
    chain(node, &CHOICES, &mut parts);

    let has_wide_fields = parts.iter().any(|(_, part)| {
        ends_with_fields(*part)
            && width(&page.source[part.start_byte()..part.end_byte()]) > WIDE_OPERAND
    });

    if has_wide_fields {
        return breaks;
    }

    for operator in parts.iter().filter_map(|(operator, _)| *operator) {
        page.break_before(operator.start_byte(), "\n", &mut breaks);
    }

    let header_word = node
        .parent()
        .filter(|_| node.field_name() == Some("condition"))
        .and_then(|parent| {
            parent
                .children()
                .find(|child| ["then", "do"].contains(&child.kind()))
        });

    if let Some(word) = header_word {
        page.break_before(word.start_byte(), "\n", &mut breaks);
    }

    breaks
}

fn text_breaks(page: &Page, node: Node, indent: usize) -> Breaks {
    let mut parts = Vec::new();
    let mut breaks = Breaks::new();
    chain(node, &CONCATENATION, &mut parts);

    let mut moved = 0isize;

    if !page.is_on_one_line(node)
        || parts
            .iter()
            .any(|(_, part)| part.end_byte() == node.start_byte())
    {
        return breaks;
    }

    for (operator, part) in parts {
        let Some(operator) = operator else {
            continue;
        };

        if page.column(part.end_byte()) as isize - moved > page.most as isize {
            page.break_before(operator.start_byte(), "\n", &mut breaks);
            moved = page.column(operator.start_byte()) as isize - (indent + TAB_WIDTH) as isize;
        }
    }

    breaks
}

fn breaks_of(page: &Page, node: Node, indent: usize) -> Breaks {
    match node.kind() {
        "arguments" => argument_breaks(page, node),
        "table_constructor" => row_breaks(page, node).unwrap_or_else(|| group_breaks(page, node)),
        "parameters" => group_breaks(page, node),
        "binary_expression" if is_whole_chain(node, &CHOICES) => choice_breaks(page, node),
        "binary_expression" if is_whole_chain(node, &CONCATENATION) => {
            text_breaks(page, node, indent)
        }
        kind if BLOCKS.contains(&kind) => block_breaks(page, node),
        _ => Breaks::new(),
    }
}

fn long_lines(source: &str, most: usize) -> Vec<Range<usize>> {
    let masks = masked(source);
    let mut start = 0;

    source
        .split('\n')
        .zip(masks.values.split('\n'))
        .enumerate()
        .filter_map(|(index, (line, code))| {
            let place = start..start + line.len();
            let code = line.get(..code.trim_end().len()).unwrap_or(line);
            start += line.len() + 1;

            (width(code) > most && !masks.verbatim_lines.contains(&(index + 1))).then_some(place)
        })
        .collect()
}

/// The first way to break each line that is too long, from the outside of its code inwards.
fn find_breaks(page: &Page, tree: &Tree, lines: &[Range<usize>]) -> Breaks {
    let mut breaks = Breaks::new();
    let mut done = vec![false; lines.len()];
    let mut waiting = vec![tree.root_node()];

    while let Some(node) = waiting.pop() {
        let index = lines.partition_point(|line| line.end <= node.start_byte());

        let Some(line) = lines.get(index).filter(|line| line.start < node.end_byte()) else {
            continue;
        };

        if UNBREAKABLE.contains(&node.kind()) || node.is_constant() {
            continue;
        }

        let text = &page.source[line.clone()];
        let indent = width(&text[..text.len() - text.trim_start().len()]);
        let mut found = breaks_of(page, node, indent);
        let broken: Vec<usize> = (index..lines.len())
            .take_while(|&index| lines[index].start < node.end_byte())
            .filter(|&index| !done[index] && found.range(lines[index].clone()).next().is_some())
            .collect();

        if node.start_byte() < line.start {
            found.retain(|place, _| broken.iter().any(|&index| lines[index].contains(place)));
        }

        if !broken.is_empty() {
            breaks.extend(found);
        }

        for index in broken {
            done[index] = true;
        }

        let children: Vec<Node> = node.children().collect();
        waiting.extend(children.into_iter().rev());
    }

    breaks
}

fn applied(source: &str, breaks: &Breaks) -> String {
    let mut output = String::with_capacity(source.len() + breaks.len() * 2);
    let mut place = 0;

    for (&start, &(end, text)) in breaks {
        output.push_str(&source[place..start]);
        output.push_str(text);
        place = end;
    }

    output.push_str(&source[place..]);
    output
}

/// Breaks the lines that are too long at the brackets, blocks and operators in them.
pub fn wrapped(mut source: String, most: usize) -> String {
    for _ in 0..MOST_ROUNDS {
        let lines = long_lines(&source, most);

        if lines.is_empty() {
            break;
        }

        let page = Page {
            source: &source,
            most,
            tokens: tokens(&source)
                .iter()
                .filter(|token| token.end > token.start)
                .map(|token| [token.start, token.end])
                .collect(),
        };

        let breaks = find_breaks(&page, &parse(&source), &lines);

        if breaks.is_empty() {
            break;
        }

        source = layout(&applied(&source, &breaks), false);
    }

    source
}

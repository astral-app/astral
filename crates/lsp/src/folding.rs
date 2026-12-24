use astral_lint::syntax::concrete::{Node, Token, TokenKind, parse, tokens};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    pub first: usize,
    pub last: usize,
    pub is_comment: bool,
}

struct Folds<'s> {
    source: &'s str,
    line_starts: Vec<usize>,
    tokens: Vec<Token>,
    found: Vec<Fold>,
}

impl Folds<'_> {
    fn line(&self, offset: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= offset) - 1
    }

    fn starts_line(&self, offset: usize) -> bool {
        self.source[self.line_starts[self.line(offset)]..offset]
            .trim()
            .is_empty()
    }

    fn add(&mut self, first: usize, last: usize, is_comment: bool) {
        if last > first {
            self.found.push(Fold {
                first,
                last,
                is_comment,
            });
        }
    }

    /// Folds from the line that ends at `open` up to `close`, which stays visible on its own line.
    fn between(&mut self, open: usize, close: usize) {
        let first = self.line(open.saturating_sub(1));
        let last = self.line(close);

        self.add(
            first,
            last.saturating_sub(usize::from(self.starts_line(close))),
            false,
        );
    }

    /// Folds what stands between the tokens before `start` and after `end`.
    fn around(&mut self, start: usize, end: usize) {
        let before = self.tokens.partition_point(|token| token.end <= start);
        let after = self.tokens.partition_point(|token| token.start < end);
        let open = before.checked_sub(1).map(|index| self.tokens[index].end);

        if let (Some(open), Some(close)) = (open, self.tokens.get(after)) {
            self.between(open, close.start);
        }
    }

    fn brackets(&mut self, node: Node) {
        let bracket = |text: &str| node.children().find(|child| child.kind() == text);
        let pair = bracket("{")
            .zip(bracket("}"))
            .or_else(|| bracket("(").zip(bracket(")")));

        if let Some((open, close)) = pair
            && self.starts_line(close.start_byte())
        {
            self.between(open.end_byte(), close.start_byte());
        }
    }

    fn walk(&mut self, node: Node) {
        let members = node.children_by_field_name("member");

        if let (Some(first), Some(last)) = (members.first(), members.last()) {
            self.around(first.start_byte(), last.end_byte());
        }

        match node.kind() {
            "block" => self.around(node.start_byte(), node.end_byte()),
            "table_constructor" | "arguments" => self.brackets(node),
            _ => {}
        }

        for child in node.children() {
            self.walk(child);
        }
    }

    fn comments(&mut self, comments: &[[usize; 2]]) {
        let mut run: Option<(usize, usize)> = None;

        for [start, end] in comments {
            let first = self.line(*start);
            let last = self.line(end.saturating_sub(1));
            let before = run.filter(|(_, end)| self.starts_line(*start) && first == end + 1);

            if before.is_none() {
                self.finish_comments(run);
            }

            run = Some((before.map_or(first, |(start, _)| start), last));
        }

        self.finish_comments(run);
    }

    fn finish_comments(&mut self, run: Option<(usize, usize)>) {
        if let Some((first, last)) = run {
            self.add(first, last, true);
        }
    }
}

/// The parts of a file an editor can fold, one for each line that starts one.
pub fn folds(source: &str) -> Vec<Fold> {
    let line_starts = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let tree = parse(source);

    let mut folds = Folds {
        source,
        line_starts,
        tokens: tokens(source)
            .into_iter()
            .filter(|token| token.kind != TokenKind::Comment)
            .collect(),
        found: Vec::new(),
    };

    folds.walk(tree.root_node());
    folds.comments(tree.comments());

    let mut found = folds.found;
    found.sort_by_key(|fold| (fold.first, std::cmp::Reverse(fold.last)));
    found.dedup_by_key(|fold| fold.first);
    found
}

pub fn folds_json(source: &str) -> Vec<Value> {
    folds(source)
        .into_iter()
        .map(|fold| {
            let mut range = json!({ "startLine": fold.first, "endLine": fold.last });

            if fold.is_comment {
                range["kind"] = json!("comment");
            }

            range
        })
        .collect()
}

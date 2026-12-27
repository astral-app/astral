use std::ops::Range;

use crate::node::{Node, Prop};

/// A chat opens with this many rows, as every recorded one does.
const OPENS_WITH: usize = 24;
/// Rows come and go in groups, so a slow scroll doesn't change the list with every row.
const GROUP: usize = 8;

/// Which rows of a chat are in view.
#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub enum InView {
    /// The newest ones, where a chat rests.
    #[default]
    Newest,
    /// Those from one row to another, by their keys.
    Between(String, String),
    /// Nobody can tell, so the list has to hold them all.
    Unknown,
}

pub fn key(row: &Node) -> Option<&str> {
    row.props.iter().find_map(|(name, value)| match value {
        Prop::Text(text) if *name == "key" => Some(text.as_str()),
        _ => None,
    })
}

/// The rows a phone holds: those in view and about a screen more on either side.
fn span(keys: &[Option<&str>], in_view: &InView) -> Range<usize> {
    let position = |wanted: &str| keys.iter().position(|key| *key == Some(wanted));
    let found = match in_view {
        InView::Unknown => return 0..keys.len(),
        InView::Newest => None,
        InView::Between(top, bottom) => position(top).zip(position(bottom)),
    };
    let Some((top, bottom)) = found else {
        return keys.len().saturating_sub(OPENS_WITH)..keys.len();
    };

    let margin = (bottom.abs_diff(top) + 1).max(GROUP);
    let first = top.min(bottom).saturating_sub(margin) / GROUP * GROUP;
    let last = (top.max(bottom) + 1 + margin)
        .next_multiple_of(GROUP)
        .min(keys.len());

    first..last
}

/// A chat's rows by their keys, and which of them the phone holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldRows {
    keys: Vec<Option<String>>,
    pub held: Range<usize>,
}

impl HeldRows {
    pub fn new(rows: &[Node], in_view: &InView) -> HeldRows {
        let mut rows = HeldRows {
            keys: rows.iter().map(|row| key(row).map(str::to_owned)).collect(),
            held: 0..0,
        };
        rows.held = rows.wanted(in_view);
        rows
    }

    fn wanted(&self, in_view: &InView) -> Range<usize> {
        let keys: Vec<Option<&str>> = self.keys.iter().map(Option::as_deref).collect();

        span(&keys, in_view)
    }

    /// Whether the held rows are also the ones to hold when others are in view.
    pub fn suit(&self, in_view: &InView) -> bool {
        self.held == self.wanted(in_view)
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldRows, InView};

    const ROWS: usize = 60;

    fn between(top: usize, bottom: usize) -> InView {
        InView::Between(top.to_string(), bottom.to_string())
    }

    fn held(in_view: &InView) -> HeldRows {
        let mut rows = HeldRows {
            keys: (0..ROWS).map(|row| Some(row.to_string())).collect(),
            held: 0..0,
        };
        rows.held = rows.wanted(in_view);
        rows
    }

    #[test]
    fn a_short_scroll_keeps_the_same_rows_and_a_long_one_does_not() {
        let rows = held(&between(26, 30));

        assert_eq!(rows.held, 16..40);
        assert!(rows.suit(&between(27, 31)));
        assert!(!rows.suit(&between(20, 24)));
        assert!(!rows.suit(&InView::Newest));
    }
}

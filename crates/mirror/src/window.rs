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
pub fn window(rows: &[Node], in_view: &InView) -> Range<usize> {
    let position = |wanted: &str| rows.iter().position(|row| key(row) == Some(wanted));
    let found = match in_view {
        InView::Unknown => return 0..rows.len(),
        InView::Newest => None,
        InView::Between(top, bottom) => position(top).zip(position(bottom)),
    };
    let Some((top, bottom)) = found else {
        return rows.len().saturating_sub(OPENS_WITH)..rows.len();
    };

    let margin = (bottom.abs_diff(top) + 1).max(GROUP);
    let first = top.min(bottom).saturating_sub(margin) / GROUP * GROUP;
    let last = (top.max(bottom) + 1 + margin)
        .next_multiple_of(GROUP)
        .min(rows.len());

    first..last
}

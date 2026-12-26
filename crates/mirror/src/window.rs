use std::ops::Range;

use crate::node::{Node, Prop};

/// A chat opens with this many rows, as every recorded one does.
const OPENS_WITH: usize = 24;
/// Rows come and go in groups, so a slow scroll doesn't change the list with every row.
const GROUP: usize = 8;

/// The first and last row in view, by their keys. Nothing for a chat that rests on its newest message.
pub type InView = Option<(String, String)>;

pub fn key(row: &Node) -> Option<&str> {
    row.props.iter().find_map(|(name, value)| match value {
        Prop::Text(text) if *name == "key" => Some(text.as_str()),
        _ => None,
    })
}

/// The rows a phone holds: those in view and about a screen more on either side.
pub fn window(rows: &[Node], in_view: &InView) -> Range<usize> {
    let position = |wanted: &str| rows.iter().position(|row| key(row) == Some(wanted));
    let latest = rows.len().saturating_sub(OPENS_WITH)..rows.len();
    let Some((top, bottom)) = in_view
        .as_ref()
        .and_then(|(top, bottom)| Some((position(top)?, position(bottom)?)))
    else {
        return latest;
    };

    let margin = (bottom.abs_diff(top) + 1).max(GROUP);
    let first = top.min(bottom).saturating_sub(margin) / GROUP * GROUP;
    let last = (top.max(bottom) + 1 + margin)
        .next_multiple_of(GROUP)
        .min(rows.len());

    first..last
}

use crate::ink;
use crate::node::{Node, node};

const AVATAR: f64 = 40.0;
const NAME_HEIGHT: f64 = 16.0;
const LINE_HEIGHT: f64 = 14.0;
const NAME_WIDTHS: [f64; 4] = [96.0, 72.0, 120.0, 84.0];
const LINE_WIDTHS: [&[f64]; 4] = [&[220.0, 140.0], &[180.0], &[240.0, 200.0, 90.0], &[130.0]];
const ROWS: usize = 12;

fn bar(width: f64, height: f64) -> Node {
    node("view")
        .set("width", width)
        .set("height", height)
        .set("radius", height / 2.0)
        .set("background", ink::TILE_FAINT)
}

fn row(place: usize) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("margin", [16.0, 0.0, 0.0, 0.0])
        .set("spacing", 8.0)
        .with(bar(NAME_WIDTHS[place % NAME_WIDTHS.len()], NAME_HEIGHT));
    let words = LINE_WIDTHS[place % LINE_WIDTHS.len()]
        .iter()
        .fold(words, |words, width| words.with(bar(*width, LINE_HEIGHT)));

    node("view")
        .set("key", format!("loading-{place}"))
        .set("direction", "row")
        .set("padding", [16.0, 16.0, 16.0, 0.0])
        .set("width", "fill")
        .set("accessibilityHidden", true)
        .with(bar(AVATAR, AVATAR))
        .with(words)
}

/// Grey shapes in the place of messages that are still on their way.
pub fn rows() -> Vec<Node> {
    (0..ROWS).map(row).collect()
}

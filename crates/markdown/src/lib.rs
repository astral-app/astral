mod blocks;
mod inline;
mod spans;

pub use blocks::{Block, BlockKind, parse};
pub use inline::{Emoji, Mention, MentionKind, Run, Span, SpanStyle, Style, Timestamp, inline};
pub use spans::spans;

pub fn to_json(source: &str) -> String {
    serde_json::to_string(&parse(source)).unwrap_or_else(|_| "[]".to_owned())
}

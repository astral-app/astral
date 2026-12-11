mod blocks;
mod inline;

pub use blocks::{Block, BlockKind, parse};
pub use inline::{Emoji, Mention, MentionKind, Run, Style, Timestamp, inline};

pub fn to_json(source: &str) -> String {
    serde_json::to_string(&parse(source)).unwrap_or_else(|_| "[]".to_owned())
}

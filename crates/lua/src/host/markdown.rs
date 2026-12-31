use astral_markdown::{Span, spans};
use serde_json::json;

use super::api::Outcome;
use crate::handle::Lua;

const LONGEST_TEXT: usize = 16 * 1024;

fn counted_from_one(span: Span) -> Span {
    Span {
        start: span.start + 1,
        ..span
    }
}

/// The runs of a message's text as addons get them, counted from one.
pub fn runs(text: &str) -> serde_json::Value {
    let runs: Vec<Span> = if text.len() > LONGEST_TEXT {
        Vec::new()
    } else {
        spans(text).into_iter().map(counted_from_one).collect()
    };

    json!(runs)
}

pub fn markdown(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    lua.push_json(&runs(&text), 0);

    Ok(1)
}

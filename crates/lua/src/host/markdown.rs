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

pub fn markdown(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;

    let runs: Vec<Span> = if text.len() > LONGEST_TEXT {
        Vec::new()
    } else {
        spans(&text).into_iter().map(counted_from_one).collect()
    };

    lua.push_json(&json!(runs), 0);

    Ok(1)
}

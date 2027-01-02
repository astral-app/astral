use crate::handle::Lua;
use core::ffi::c_int;

use unicode_segmentation::UnicodeSegmentation;

use super::api::Outcome;
use crate::api as lua;

const MAX_TEXT: usize = 1 << 20;
const DEFAULT_SUFFIX: &str = "…";
const FIRST_STRONG_ISOLATE: char = '\u{2068}';
const POP_ISOLATE: char = '\u{2069}';

fn bounded_text(lua: &Lua, function: &str) -> Result<String, String> {
    let text = lua.check_text(1)?;

    if text.len() > MAX_TEXT {
        return Err(format!("{function}: text exceeds 1 MB"));
    }

    Ok(text)
}

pub fn truncated(text: &str, limit: usize, suffix: &str) -> String {
    if text.graphemes(true).nth(limit).is_none() {
        return text.to_owned();
    }

    let kept = limit.saturating_sub(suffix.graphemes(true).count());
    let end = text
        .grapheme_indices(true)
        .nth(kept)
        .map_or(text.len(), |(index, _)| index);

    format!("{}{suffix}", &text[..end])
}

pub fn graphemes(lua: &mut Lua) -> Outcome {
    let text = bounded_text(lua, "astral.text.graphemes")?;
    let clusters: Vec<&str> = text.graphemes(true).collect();
    lua.create_table(clusters.len() as c_int, 0);

    for (position, cluster) in clusters.iter().enumerate() {
        lua.push_str(cluster);
        lua.raw_set_index(-2, position as lua::Integer + 1);
    }

    Ok(1)
}

pub fn length(lua: &mut Lua) -> Outcome {
    let text = bounded_text(lua, "astral.text.length")?;
    lua.push_integer(text.graphemes(true).count() as lua::Integer);

    Ok(1)
}

pub fn isolate(lua: &mut Lua) -> Outcome {
    let text = bounded_text(lua, "astral.text.isolate")?;
    lua.push_str(&format!("{FIRST_STRONG_ISOLATE}{text}{POP_ISOLATE}"));

    Ok(1)
}

pub fn truncate(lua: &mut Lua) -> Outcome {
    let text = bounded_text(lua, "astral.text.truncate")?;
    let limit = lua.check_integer(2)?;

    let Ok(limit) = usize::try_from(limit) else {
        return Err("astral.text.truncate: limit must be 0 or more".into());
    };

    let suffix = lua.opt_text(3, DEFAULT_SUFFIX)?;
    lua.push_str(&truncated(&text, limit, &suffix));

    Ok(1)
}

pub fn lower(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    lua.push_str(&text.to_lowercase());

    Ok(1)
}

pub fn upper(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    lua.push_str(&text.to_uppercase());

    Ok(1)
}

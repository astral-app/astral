use crate::mask::code_mask;

pub const GUARD: &str = "is always there: min_api_version and the manifest's permissions guarantee it, so call it without checking";
pub const UTF8_LENGTH: &str = "count and cut text with astral.text.length and astral.text.truncate, which keep emoji and flags whole; astral.ui.text_width measures it";
pub const UNBOUNDED_CACHE: &str =
    "this cache grows with every key; keep it bounded with astral.cache.lru(capacity)";

const CACHE_WORDS: [&str; 4] = ["cache", "cached", "memo", "resolved"];

#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub message: String,
}

fn is_path_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.'
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn path_at(text: &str, start: usize) -> &str {
    let end = text[start..]
        .bytes()
        .position(|byte| !is_path_byte(byte))
        .map_or(text.len(), |offset| start + offset);

    text[start..end].trim_end_matches('.')
}

fn starts_word(text: &str, index: usize) -> bool {
    index == 0 || !is_word_byte(text.as_bytes()[index - 1])
}

fn astral_paths(line: &str) -> Vec<(usize, &str)> {
    line.match_indices("astral.")
        .filter(|(index, _)| starts_word(line, *index))
        .map(|(index, _)| (index, path_at(line, index)))
        .collect()
}

fn checked_by_if(line: &str, path: &str) -> bool {
    let trimmed = line.trim_start();
    let condition = trimmed
        .strip_prefix("if ")
        .or_else(|| trimmed.strip_prefix("elseif "))
        .map(str::trim_start);
    let condition = condition.map(|rest| rest.strip_prefix("not ").unwrap_or(rest).trim_start());

    condition
        .and_then(|rest| rest.strip_prefix(path))
        .is_some_and(|rest| rest.trim_start().starts_with("then"))
}

fn checked_before_call(after: &str, path: &str) -> bool {
    after
        .trim_start()
        .strip_prefix("and ")
        .map(str::trim_start)
        .and_then(|rest| rest.strip_prefix(path))
        .is_some_and(|rest| rest.trim_start().starts_with('('))
}

fn compared_with_nil(after: &str) -> bool {
    let after = after.trim_start();

    ["==", "~=", "!="]
        .iter()
        .filter_map(|operator| after.strip_prefix(operator))
        .any(|rest| rest.trim_start().starts_with("nil"))
}

fn type_checked(before: &str) -> bool {
    before.trim_end().ends_with("type(")
}

fn guards(line: &str, is_function: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut guarded = Vec::new();

    for (index, path) in astral_paths(line) {
        if !is_function(path) || guarded.iter().any(|seen| seen == path) {
            continue;
        }

        let after = &line[index + path.len()..];
        let before = &line[..index];

        if checked_by_if(line, path)
            || checked_before_call(after, path)
            || compared_with_nil(after)
            || type_checked(before)
        {
            guarded.push(path.to_owned());
        }
    }

    guarded
}

fn measures_utf8(line: &str) -> bool {
    ["utf8.len(", "utf8.offset("].iter().any(|call| {
        line.match_indices(call)
            .any(|(index, _)| starts_word(line, index))
    })
}

fn unbounded_cache(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("local ") else {
        return false;
    };
    let name_end = rest
        .bytes()
        .position(|byte| !is_word_byte(byte))
        .unwrap_or(rest.len());
    let (name, value) = rest.split_at(name_end);
    let value: String = value
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();

    value == "={}"
        && CACHE_WORDS
            .iter()
            .any(|word| name.split('_').any(|part| part == *word))
}

pub fn findings(source: &str, is_function: &dyn Fn(&str) -> bool) -> Vec<Finding> {
    let mask = code_mask(source);
    let mut found = Vec::new();

    for (index, line) in mask.lines().enumerate() {
        let number = index + 1;

        for path in guards(line, is_function) {
            found.push(Finding {
                line: number,
                message: format!("`{path}` {GUARD}"),
            });
        }

        if measures_utf8(line) {
            found.push(Finding {
                line: number,
                message: UTF8_LENGTH.to_owned(),
            });
        }

        if unbounded_cache(line) {
            found.push(Finding {
                line: number,
                message: UNBOUNDED_CACHE.to_owned(),
            });
        }
    }

    found
}

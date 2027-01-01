use crate::mask::code_mask;

pub const GUARD: &str = "is always there: min_api_version and the manifest's permissions guarantee it, so call it without checking";
pub const UTF8_LENGTH: &str = "count and cut text with astral.text.length and astral.text.truncate, which keep emoji and flags whole; astral.ui.text_width measures it";
pub const BYTE_CUT: &str = "`sub` counts bytes and can cut a letter or emoji in half; shorten text with astral.text.truncate(text, limit, \"\")";

pub const UNBOUNDED_CACHE: &str =
    "this cache grows with every key; keep it bounded with astral.cache.lru(capacity)";

pub const LOOP_CONCAT: &str = "joining text with `..` inside a loop copies the whole string each pass; collect it with Pluto's buffer.new(), buffer.append and buffer.tostring";

pub const PICTURE_ADDRESS: &str = "astral.discord.image_url builds the addresses of Discord's pictures, also the animated ones and those of a server";

const PICTURES: &str = "\"https://cdn.discordapp.com/";

const PICTURE_FOLDERS: [&str; 6] = [
    "avatars",
    "banners",
    "emojis",
    "icons",
    "role-icons",
    "stickers",
];

const LIMIT_WORDS: [&str; 5] = ["limit", "length", "max", "maximum", "longest"];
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

fn names_a_limit(argument: &str) -> bool {
    let name = argument
        .split(|character: char| character.is_whitespace() || character == '-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    name.bytes().all(is_word_byte) && name.split('_').any(|word| LIMIT_WORDS.contains(&word))
}

fn cuts_bytes(line: &str) -> bool {
    line.match_indices("sub(1, ")
        .filter(|(index, _)| line[..*index].ends_with([':', '.']))
        .filter_map(|(index, call)| line[index + call.len()..].split_once(')'))
        .any(|(argument, _)| names_a_limit(argument))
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Loop,
    Function,
    Other,
}

struct Block {
    kind: Kind,
    appends: Vec<(String, usize)>,
    resets: Vec<String>,
}

impl Block {
    fn new(kind: Kind) -> Self {
        Block {
            kind,
            appends: Vec::new(),
            resets: Vec::new(),
        }
    }
}

fn words(line: &str) -> Vec<&str> {
    line.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .filter(|word| !word.is_empty())
        .collect()
}

fn assignment(line: &str) -> Option<(&str, bool)> {
    let trimmed = line.trim();
    let name_end = trimmed
        .bytes()
        .position(|byte| !is_word_byte(byte))
        .unwrap_or(trimmed.len());
    let (name, rest) = trimmed.split_at(name_end);

    if name.is_empty() || name == "local" {
        return None;
    }

    let rest = rest.trim_start();

    if rest.starts_with("..=") {
        return Some((name, true));
    }

    let value = rest.strip_prefix('=')?;

    if value.starts_with('=') {
        return None;
    }

    let appends = value
        .trim_start()
        .strip_prefix(name)
        .is_some_and(|after| after.trim_start().starts_with(".."));
    Some((name, appends))
}

fn declared(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix("local ")?;
    let end = rest
        .bytes()
        .position(|byte| !is_word_byte(byte))
        .unwrap_or(rest.len());
    Some(&rest[..end]).filter(|name| !name.is_empty())
}

fn innermost_loop(blocks: &mut [Block]) -> Option<&mut Block> {
    blocks
        .iter_mut()
        .rev()
        .take_while(|block| block.kind != Kind::Function)
        .find(|block| block.kind == Kind::Loop)
}

fn close(block: Block, declarations: &[(String, usize)], depth: usize, found: &mut Vec<Finding>) {
    if block.kind != Kind::Loop {
        return;
    }

    for (name, line) in block.appends {
        let outside = declarations
            .iter()
            .rev()
            .find(|(declared, _)| *declared == name)
            .is_some_and(|(_, level)| *level < depth);

        if outside && !block.resets.contains(&name) {
            found.push(Finding {
                line,
                message: LOOP_CONCAT.to_owned(),
            });
        }
    }
}

fn track(
    blocks: &mut Vec<Block>,
    declarations: &mut Vec<(String, usize)>,
    line: &str,
    number: usize,
    found: &mut Vec<Finding>,
) {
    if let Some(name) = declared(line) {
        declarations.push((name.to_owned(), blocks.len()));
    } else if let Some((name, appends)) = assignment(line) {
        if let Some(block) = innermost_loop(blocks) {
            if appends {
                if !block.appends.iter().any(|(seen, _)| seen == name) {
                    block.appends.push((name.to_owned(), number));
                }
            } else {
                block.resets.push(name.to_owned());
            }
        }
    }

    let trimmed = line.trim();
    let first = words(trimmed).first().copied().unwrap_or_default();

    for word in words(trimmed) {
        let opened = match word {
            "function" | "fn" => Some(Kind::Function),
            "if" => Some(Kind::Other),
            "repeat" => Some(Kind::Loop),
            "do" if first == "for" || first == "while" => Some(Kind::Loop),
            "do" if first == "do" => Some(Kind::Other),
            _ => None,
        };

        if let Some(kind) = opened {
            blocks.push(Block::new(kind));
        } else if word == "end" || word == "until" {
            let depth = blocks.len();

            if let Some(block) = blocks.pop() {
                close(block, declarations, depth, found);
            }

            declarations.retain(|(_, level)| *level < depth);
        }
    }
}

/// What follows a picture folder's address in quotes, such as ` .. id` after `"…/emojis/"` or `{id}"`.
fn after_folder(line: &str) -> Option<&str> {
    let (_, path) = line.split_once(PICTURES)?;
    let (folder, rest) = path.split_once('/')?;

    PICTURE_FOLDERS.contains(&folder).then_some(rest)
}

/// A link that shows an emoji's name to people without astral, which `image_url` does not write.
const NAMED_LINK: &str = "&name=";

/// Whether a line puts something behind the address of a picture folder, or behind a name that holds it.
fn writes_picture_address(line: &str, folders: &[String]) -> bool {
    let joins = |rest: &str| {
        rest.strip_prefix('"')
            .is_some_and(|rest| rest.trim_start().starts_with(".."))
    };

    let named = folders.iter().any(|name| {
        line.match_indices(name.as_str()).any(|(index, _)| {
            let after = line[index + name.len()..].trim_start();

            starts_word(line, index)
                && (after.starts_with("..")
                    || (line[..index].ends_with('{')
                        && after.starts_with('}')
                        && !after.starts_with("}\"")))
        })
    });

    !line.contains(NAMED_LINK)
        && (named
            || after_folder(line)
                .is_some_and(|rest| joins(rest) || (rest.starts_with('{') && line.contains("$\""))))
}

/// The name a line gives to the address of a picture folder.
fn folder_name(line: &str) -> Option<String> {
    let (name, _) = line
        .trim_start()
        .strip_prefix("local ")?
        .split_once(" = ")?;

    (after_folder(line)?.trim_end() == "\"").then(|| name.to_owned())
}

pub fn findings(source: &str, is_function: &dyn Fn(&str) -> bool) -> Vec<Finding> {
    let mask = code_mask(source);
    let mut found = Vec::new();
    let mut blocks = Vec::new();
    let mut declarations = Vec::new();

    let folders: Vec<String> = source.lines().filter_map(folder_name).collect();

    for (index, line) in source.lines().enumerate() {
        if writes_picture_address(line, &folders) {
            found.push(Finding {
                line: index + 1,
                message: PICTURE_ADDRESS.to_owned(),
            });
        }
    }

    for (index, line) in mask.lines().enumerate() {
        let number = index + 1;
        track(&mut blocks, &mut declarations, line, number, &mut found);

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

        if cuts_bytes(line) {
            found.push(Finding {
                line: number,
                message: BYTE_CUT.to_owned(),
            });
        }

        if unbounded_cache(line) {
            found.push(Finding {
                line: number,
                message: UNBOUNDED_CACHE.to_owned(),
            });
        }
    }

    found.sort_by_key(|finding| finding.line);
    found
}

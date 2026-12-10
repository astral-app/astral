use std::sync::LazyLock;

use regex::Regex;

use astral_tools_build::repo;

static UI_CALLS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"astral\.(?:toasts\.(?:success|error|info|warning)|",
        r"ui\.(?:toast|alert|notify|tooltip|announce|confirm|prompt)|",
        r"settings\.(?:section|switch|choice|text|number|color|button|notice))\s*\(",
    ))
    .expect("ui call pattern")
});

static SETTING_METHODS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r":(?:switch|choice|text|number|color|button|notice|section)\s*\(")
        .expect("setting method pattern")
});

static UI_FIELDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:title|subtitle|content|placeholder|description|label|text|hint|header|footer)\s*=\s*$")
        .expect("ui field pattern")
});

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z]*[a-z][A-Za-z]*").expect("word pattern"));

static INTERPOLATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{[^}]*\}").expect("interpolation pattern"));

#[derive(Debug, PartialEq, Eq)]
pub struct Literal {
    pub line: usize,
    pub text: String,
}

struct Scanner<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Scanner<'_> {
    fn long_bracket(&self, at: usize) -> Option<usize> {
        let rest = &self.bytes[at..];

        if rest.first() != Some(&b'[') {
            return None;
        }

        let level = rest[1..].iter().take_while(|byte| **byte == b'=').count();
        (rest.get(level + 1) == Some(&b'[')).then_some(level)
    }

    fn skip_long(&mut self, level: usize) {
        let close = format!("]{}]", "=".repeat(level));
        self.position += level + 2;
        let rest = &self.bytes[self.position..];
        self.position += rest
            .windows(close.len())
            .position(|window| window == close.as_bytes())
            .map_or(rest.len(), |found| found + close.len());
    }

    fn quoted(&mut self) -> usize {
        let quote = self.bytes[self.position];
        let start = self.position;
        self.position += 1;

        while let Some(&byte) = self.bytes.get(self.position) {
            self.position += 1;

            if byte == b'\\' {
                self.position += 1;
            } else if byte == quote || byte == b'\n' {
                break;
            }
        }

        start
    }
}

fn mask_comments(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut masked = bytes.to_vec();
    let mut scanner = Scanner { bytes, position: 0 };

    while scanner.position < bytes.len() {
        let at = scanner.position;

        match bytes[at] {
            b'"' | b'\'' => {
                scanner.quoted();
            }
            b'[' if scanner.long_bracket(at).is_some() => {
                let level = scanner.long_bracket(at).unwrap_or_default();
                scanner.skip_long(level);
            }
            b'-' if bytes.get(at + 1) == Some(&b'-') => {
                scanner.position += 2;

                if let Some(level) = scanner.long_bracket(scanner.position) {
                    scanner.skip_long(level);
                } else {
                    while scanner.position < bytes.len() && bytes[scanner.position] != b'\n' {
                        scanner.position += 1;
                    }
                }

                for byte in &mut masked[at..scanner.position] {
                    if *byte != b'\n' {
                        *byte = b' ';
                    }
                }
            }
            _ => scanner.position += 1,
        }
    }

    String::from_utf8(masked).unwrap_or_default()
}

fn arguments(code: &str, open: usize) -> Vec<(usize, usize)> {
    let bytes = code.as_bytes();

    let mut scanner = Scanner {
        bytes,
        position: open + 1,
    };

    let mut depth = 0usize;
    let mut start = scanner.position;
    let mut spans = Vec::new();

    while scanner.position < bytes.len() {
        let at = scanner.position;

        match bytes[at] {
            b'"' | b'\'' => {
                scanner.quoted();
                continue;
            }
            b'[' if scanner.long_bracket(at).is_some() => {
                let level = scanner.long_bracket(at).unwrap_or_default();
                scanner.skip_long(level);
                continue;
            }
            b'(' | b'{' | b'[' => depth += 1,
            b')' | b'}' | b']' if depth > 0 => depth -= 1,
            b')' => {
                spans.push((start, at));
                return spans;
            }
            b',' if depth == 0 => {
                spans.push((start, at));
                start = at + 1;
            }
            _ => {}
        }

        scanner.position += 1;
    }

    spans
}

fn literal_at(code: &str, start: usize) -> Option<(usize, String)> {
    let trimmed = code[start..].trim_start();
    let offset = start + code[start..].len() - trimmed.len();
    let body = trimmed.strip_prefix('$').unwrap_or(trimmed);
    let quote = body
        .chars()
        .next()
        .filter(|quote| *quote == '"' || *quote == '\'')?;
    let bytes = body.as_bytes();
    let mut end = 1;

    while end < bytes.len() && bytes[end] != quote as u8 && bytes[end] != b'\n' {
        end += if bytes[end] == b'\\' { 2 } else { 1 };
    }

    let text = body.get(1..end.min(body.len()))?.to_owned();
    let rest = body.get(end + 1..).unwrap_or_default().trim_start();
    let whole =
        rest.is_empty() || rest.starts_with(',') || rest.starts_with(')') || rest.starts_with('}');
    whole.then_some((offset, text))
}

pub fn is_user_text(text: &str) -> bool {
    let plain = INTERPOLATION.replace_all(text, "");
    let plain = plain.trim();

    if plain.contains("://") || plain.starts_with("res://") {
        return false;
    }

    let words: Vec<&str> = WORD.find_iter(plain).map(|word| word.as_str()).collect();

    if !plain.contains(' ') {
        return words.len() == 1
            && plain == words[0]
            && words[0].len() > 2
            && words[0].chars().next().is_some_and(char::is_uppercase)
            && words[0].chars().skip(1).all(char::is_lowercase);
    }

    words.iter().any(|word| word.len() > 1)
}

fn line_of(code: &str, at: usize) -> usize {
    code[..at].matches('\n').count() + 1
}

fn shown_arguments(code: &str, call: &str, open: usize) -> Vec<(usize, usize)> {
    let setting = call.contains("settings.") || call.starts_with(':');
    let first_shown = usize::from(setting && !call.contains("section"));
    let default_value = call.contains("text").then_some(2);
    arguments(code, open)
        .into_iter()
        .enumerate()
        .filter(|(index, _)| *index >= first_shown && Some(*index) != default_value)
        .map(|(_, span)| span)
        .collect()
}

pub fn untranslated(source: &str) -> Vec<Literal> {
    let code = mask_comments(source);
    let mut found = Vec::new();

    let mut push = |at: usize, text: String| {
        if is_user_text(&text) {
            found.push(Literal {
                line: line_of(&code, at),
                text,
            });
        }
    };

    for call in UI_CALLS
        .find_iter(&code)
        .chain(SETTING_METHODS.find_iter(&code))
    {
        for (start, _) in shown_arguments(&code, call.as_str(), call.end() - 1) {
            if let Some((at, text)) = literal_at(&code, start) {
                push(at, text);
            }
        }
    }

    let mut line_start = 0;

    for line in code.split_inclusive('\n') {
        for (index, _) in line.match_indices('=') {
            let before = &line[..index + 1];

            if UI_FIELDS.is_match(before)
                && !line[index + 1..].starts_with('=')
                && !before.ends_with("==")
                && let Some((at, text)) = literal_at(&code, line_start + index + 1)
            {
                push(at, text);
            }
        }

        line_start += line.len();
    }

    found.sort_by(|left, right| (left.line, &left.text).cmp(&(right.line, &right.text)));
    found.dedup();
    found
}

fn plugin_scripts(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut scripts: Vec<std::path::PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    scripts.sort();
    scripts
}

pub fn check_plugins() -> Result<(), String> {
    let mut folders = repo::plugin_folders()?;
    folders.extend(repo::internal_plugin_folders()?);
    let mut problems = Vec::new();

    for folder in folders {
        for script in plugin_scripts(&folder) {
            let source = repo::read(&script)?;

            for literal in untranslated(&source) {
                problems.push(format!(
                    "{}:{}: {:?} is shown to users; put it in i18n/en-US.toml and pass it through t()",
                    repo::text(&script),
                    literal.line,
                    literal.text
                ));
            }
        }
    }

    if problems.is_empty() {
        return Ok(());
    }

    Err(format!(
        "untranslated plugin text:\n{}",
        problems.join("\n")
    ))
}

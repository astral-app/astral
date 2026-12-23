use std::borrow::Cow;

use astral_lint::syntax::concrete::{Token, TokenKind, tokens};

const KEYWORD: &str = "match";
const ARM: &str = "case";
const SUBJECT: &str = "__match";

struct Arm {
    case: usize,
    then: usize,
}

struct Match {
    keyword: usize,
    open: usize,
    arms: Vec<Arm>,
    close: usize,
}

struct Pattern {
    condition: String,
    bindings: Vec<String>,
}

fn text<'a>(source: &'a str, token: &Token) -> &'a str {
    &source[token.start..token.end]
}

fn significant(source: &str) -> Vec<Token> {
    tokens(source)
        .into_iter()
        .filter(|token| !matches!(token.kind, TokenKind::Comment | TokenKind::End))
        .collect()
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].bytes().filter(|byte| *byte == b'\n').count()
}

fn starts_line(source: &str, token: &Token) -> bool {
    source[..token.start]
        .rsplit('\n')
        .next()
        .is_some_and(|before| before.trim().is_empty())
}

fn opens(source: &str, all: &[Token], index: usize) -> bool {
    let token = &all[index];
    let word = text(source, token);

    match token.kind {
        TokenKind::Keyword => matches!(word, "function" | "if" | "do" | "repeat"),
        TokenKind::Name if word == "class" => {
            starts_line(source, token)
                || index
                    .checked_sub(1)
                    .is_some_and(|previous| text(source, &all[previous]) == "local")
        }
        TokenKind::Name if word == "defer" => {
            let starts_statement = starts_line(source, token)
                || index.checked_sub(1).is_some_and(|previous| {
                    matches!(text(source, &all[previous]), "then" | "do" | "else" | ";")
                });

            starts_statement
                && all
                    .get(index + 1)
                    .is_some_and(|next| matches!(next.kind, TokenKind::Name | TokenKind::Keyword))
        }
        TokenKind::Name if word == "begin" => all[..index]
            .iter()
            .rev()
            .take_while(|earlier| line_of(source, earlier.start) == line_of(source, token.start))
            .any(|earlier| text(source, earlier) == "enum"),
        _ => false,
    }
}

fn closes(source: &str, token: &Token) -> bool {
    token.kind == TokenKind::Keyword && matches!(text(source, token), "end" | "until")
}

fn is_match_start(source: &str, all: &[Token], index: usize) -> bool {
    let token = &all[index];

    if token.kind != TokenKind::Name
        || text(source, token) != KEYWORD
        || !starts_line(source, token)
    {
        return false;
    }

    all.get(index + 1).is_some_and(|next| {
        !matches!(
            text(source, next),
            "=" | "(" | "." | ":" | "," | "[" | ")" | "]" | "}" | "?." | "+=" | "-="
        )
    })
}

fn find_match(source: &str, all: &[Token], keyword: usize) -> Option<Match> {
    let mut depth = 0usize;
    let mut open = None;

    for (index, token) in all.iter().enumerate().skip(keyword + 1) {
        if depth == 0 && token.kind == TokenKind::Keyword && text(source, token) == "do" {
            open = Some(index);
            break;
        }
        if opens(source, all, index) {
            depth += 1;
        } else if closes(source, token) {
            depth = depth.checked_sub(1)?;
        }
    }

    let open = open?;
    let first = all.get(open + 1)?;
    if first.kind != TokenKind::Name || text(source, first) != ARM {
        return None;
    }

    let mut arms = Vec::new();
    let mut depth = 0usize;
    let mut index = open + 1;

    while let Some(token) = all.get(index) {
        let word = text(source, token);

        if depth == 0 && token.kind == TokenKind::Name && word == ARM {
            let then = (index + 1..all.len()).find(|&at| {
                all[at].kind == TokenKind::Keyword && text(source, &all[at]) == "then"
            })?;
            arms.push(Arm { case: index, then });
            index = then + 1;
            continue;
        }

        if closes(source, token) {
            if depth == 0 {
                return Some(Match {
                    keyword,
                    open,
                    arms,
                    close: index,
                });
            }
            depth -= 1;
        } else if opens(source, all, index) {
            depth += 1;
        }

        index += 1;
    }

    None
}

fn expression(source: &str, tokens: &[Token]) -> Option<String> {
    let (first, last) = (tokens.first()?, tokens.last()?);
    Some(source[first.start..last.end].replace('\n', " "))
}

fn alternatives<'a>(source: &str, pattern: &'a [Token]) -> Vec<&'a [Token]> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut from = 0;

    for (index, token) in pattern.iter().enumerate() {
        match text(source, token) {
            "{" | "(" | "[" => depth += 1,
            "}" | ")" | "]" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                found.push(&pattern[from..index]);
                from = index + 1;
            }
            _ => {}
        }
    }

    found.push(&pattern[from..]);
    found
}

fn table_pattern(source: &str, fields: &[Token], subject: &str) -> Result<Pattern, String> {
    let mut checks = vec![format!("type({subject}) == \"table\"")];
    let mut bindings = Vec::new();

    for field in alternatives(source, fields)
        .into_iter()
        .filter(|field| !field.is_empty())
    {
        match field {
            [name] if name.kind == TokenKind::Name => {
                let name = text(source, name);
                checks.push(format!("{subject}.{name} ~= nil"));
                bindings.push(name.to_owned());
            }
            [name, equals, value @ ..]
                if name.kind == TokenKind::Name
                    && text(source, equals) == "="
                    && !value.is_empty() =>
            {
                let value = expression(source, value).unwrap_or_default();
                checks.push(format!("{subject}.{} == ({value})", text(source, name)));
            }
            _ => {
                let shown: Vec<&str> = field.iter().map(|token| text(source, token)).collect();
                return Err(format!(
                    "match: '{}' is not a field pattern",
                    shown.join(" ")
                ));
            }
        }
    }

    Ok(Pattern {
        condition: checks.join(" and "),
        bindings,
    })
}

fn pattern(source: &str, tokens: &[Token], subject: &str) -> Result<Pattern, String> {
    let mut conditions = Vec::new();
    let mut bindings = Vec::new();

    for alternative in alternatives(source, tokens) {
        let found = match alternative {
            [only] if text(source, only) == "_" => Pattern {
                condition: "true".into(),
                bindings: Vec::new(),
            },
            [open, inner @ .., close]
                if text(source, open) == "{" && text(source, close) == "}" =>
            {
                table_pattern(source, inner, subject)?
            }
            value => Pattern {
                condition: format!(
                    "{subject} == ({})",
                    expression(source, value).ok_or("match: a case needs a pattern")?
                ),
                bindings: Vec::new(),
            },
        };
        conditions.push(format!("({})", found.condition));
        if bindings.is_empty() {
            bindings = found.bindings;
        }
    }

    Ok(Pattern {
        condition: conditions.join(" or "),
        bindings,
    })
}

fn newlines(source: &str, from: usize, to: usize) -> String {
    "\n".repeat(
        source[from..to]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count(),
    )
}

fn arm_text(source: &str, all: &[Token], arm: &Arm, subject: &str) -> Result<String, String> {
    let found = pattern(source, &all[arm.case + 1..arm.then], subject)?;
    let mut written = format!("elseif {} then", found.condition);

    if !found.bindings.is_empty() {
        let values: Vec<String> = found
            .bindings
            .iter()
            .map(|name| format!("{subject}.{name}"))
            .collect();
        written.push_str(&format!(
            " local {} = {}",
            found.bindings.join(", "),
            values.join(", ")
        ));
    }

    written.push_str(&newlines(source, all[arm.case].start, all[arm.then].end));
    Ok(written)
}

fn replacements(source: &str) -> Result<Vec<(usize, usize, String)>, String> {
    let all = significant(source);
    let mut edits = Vec::new();
    let mut count = 0;

    for index in 0..all.len() {
        if !is_match_start(source, &all, index) {
            continue;
        }
        let Some(found) = find_match(source, &all, index) else {
            continue;
        };
        count += 1;
        let subject = format!("{SUBJECT}{count}");
        let keyword = &all[found.keyword];
        let open = &all[found.open];

        edits.push((
            keyword.start,
            keyword.end,
            format!("do local {subject} = ("),
        ));
        edits.push((open.start, open.end, ") if false then".into()));

        for arm in &found.arms {
            edits.push((
                all[arm.case].start,
                all[arm.then].end,
                arm_text(source, &all, arm, &subject)?,
            ));
        }

        let close = &all[found.close];
        edits.push((close.start, close.end, "end end".into()));
    }

    edits.sort_by_key(|edit| edit.0);
    Ok(edits)
}

pub fn check(source: &str) -> Result<(), String> {
    if !source.contains(KEYWORD) {
        return Ok(());
    }

    replacements(source).map(|_| ())
}

pub fn desugar(source: &[u8]) -> Cow<'_, [u8]> {
    let Ok(text) = std::str::from_utf8(source) else {
        return Cow::Borrowed(source);
    };

    if !text.contains(KEYWORD) {
        return Cow::Borrowed(source);
    }

    let Ok(edits) = replacements(text) else {
        return Cow::Borrowed(source);
    };

    if edits.is_empty() {
        return Cow::Borrowed(source);
    }

    let mut written = String::with_capacity(text.len() + edits.len() * 32);
    let mut from = 0;

    for (start, end, replacement) in edits {
        written.push_str(&text[from..start]);
        written.push_str(&replacement);
        from = end;
    }

    written.push_str(&text[from..]);
    Cow::Owned(written.into_bytes())
}

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Style {
    #[serde(skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub spoiler: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub code: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MentionKind {
    User,
    Channel,
    Role,
    Everyone,
    Here,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mention {
    pub kind: MentionKind,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Emoji {
    pub name: String,
    pub id: String,
    pub animated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Timestamp {
    pub unix: i64,
    pub format: char,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Run {
    pub text: String,
    #[serde(flatten)]
    pub style: Style,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention: Option<Mention>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<Emoji>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<Timestamp>,
    /// Whether the link stands in angle brackets, so Discord shows no preview of it.
    #[serde(skip)]
    pub bracketed: bool,
}

type Apply = fn(&mut Style);

const DELIMITERS: [(&str, Apply); 6] = [
    ("||", |style| style.spoiler = true),
    ("**", |style| style.bold = true),
    ("__", |style| style.underline = true),
    ("~~", |style| style.strike = true),
    ("*", |style| style.italic = true),
    ("_", |style| style.italic = true),
];

const ESCAPABLE: &str = "\\*_~`|<>[]()#-:";
const TIMESTAMP_FORMATS: &str = "tTdDfFsSR";

struct Parser {
    runs: Vec<Run>,
}

impl Parser {
    fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }

        if let Some(last) = self.runs.last_mut()
            && last.style == style
            && last.url.is_none()
            && last.mention.is_none()
            && last.emoji.is_none()
            && last.timestamp.is_none()
        {
            last.text.push_str(text);
            return;
        }

        self.runs.push(Run {
            text: text.to_owned(),
            style,
            ..Run::default()
        });
    }

    fn push_special(&mut self, run: Run) {
        self.runs.push(run);
    }

    fn parse(&mut self, source: &str, style: Style) {
        let mut plain = String::new();
        let mut rest = source;
        let mut previous = None;

        while let Some(character) = rest.chars().next() {
            if let Some(consumed) = self.special(rest, previous, style, &mut plain) {
                previous = rest[..consumed].chars().last();
                rest = &rest[consumed..];
                continue;
            }

            plain.push(character);
            previous = Some(character);
            rest = &rest[character.len_utf8()..];
        }

        self.push(&plain, style);
    }

    fn flush(&mut self, plain: &mut String, style: Style) {
        let text = std::mem::take(plain);
        self.push(&text, style);
    }

    fn special(
        &mut self,
        rest: &str,
        previous: Option<char>,
        style: Style,
        plain: &mut String,
    ) -> Option<usize> {
        if let Some(escaped) = rest.strip_prefix('\\')
            && let Some(next) = escaped.chars().next()
            && ESCAPABLE.contains(next)
        {
            plain.push(next);
            return Some(1 + next.len_utf8());
        }

        if rest.starts_with('`') {
            let (consumed, code) = inline_code(rest)?;
            self.flush(plain, style);
            self.push(
                code,
                Style {
                    code: true,
                    ..style
                },
            );
            return Some(consumed);
        }

        if rest.starts_with('<') {
            let (consumed, run) = angle(rest, style)?;
            self.flush(plain, style);
            self.push_special(run);
            return Some(consumed);
        }

        if rest.starts_with('[') {
            let (consumed, label, url) = masked_link(rest)?;
            self.flush(plain, style);
            self.push_special(Run {
                text: label.to_owned(),
                style,
                url: Some(url.to_owned()),
                ..Run::default()
            });
            return Some(consumed);
        }

        if rest.starts_with("https://") || rest.starts_with("http://") {
            let length = bare_url_length(rest);
            self.flush(plain, style);
            self.push_special(Run {
                text: rest[..length].to_owned(),
                style,
                url: Some(rest[..length].to_owned()),
                ..Run::default()
            });
            return Some(length);
        }

        if let Some(mention) = everyone(rest) {
            self.flush(plain, style);
            self.push_special(Run {
                text: format!("@{}", mention.1),
                style,
                mention: Some(Mention {
                    kind: mention.0,
                    id: String::new(),
                }),
                ..Run::default()
            });
            return Some(mention.1.len() + 1);
        }

        for (marker, apply) in DELIMITERS {
            if marker == "_" && previous.is_some_and(is_word) {
                continue;
            }

            let Some(inner) = delimited(rest, marker) else {
                continue;
            };

            if marker == "_" && rest[inner.len() + 2..].chars().next().is_some_and(is_word) {
                continue;
            }

            self.flush(plain, style);
            let mut nested = style;
            apply(&mut nested);
            self.parse(inner, nested);
            return Some(inner.len() + marker.len() * 2);
        }

        None
    }
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn everyone(rest: &str) -> Option<(MentionKind, &'static str)> {
    let after = rest.strip_prefix('@')?;

    if after.starts_with("everyone") {
        return Some((MentionKind::Everyone, "everyone"));
    }

    after
        .starts_with("here")
        .then_some((MentionKind::Here, "here"))
}

fn delimited<'a>(rest: &'a str, marker: &str) -> Option<&'a str> {
    let after = rest.strip_prefix(marker)?;

    if after.starts_with(char::is_whitespace) || after.starts_with(marker.chars().next()?) {
        return None;
    }

    let close = closing(after, marker)?;
    let inner = &after[..close];

    (!inner.is_empty() && !inner.ends_with(char::is_whitespace)).then_some(inner)
}

fn closing(after: &str, marker: &str) -> Option<usize> {
    let mut index = 0;

    while index < after.len() {
        let rest = &after[index..];

        if let Some(escaped) = rest.strip_prefix('\\') {
            index += 1 + escaped.chars().next().map_or(0, char::len_utf8);
            continue;
        }

        if rest.starts_with('`')
            && let Some((consumed, _)) = inline_code(rest)
        {
            index += consumed;
            continue;
        }

        if let Some(past_marker) = rest.strip_prefix(marker) {
            let doubled = marker.len() == 1 && past_marker.starts_with(marker);
            let followed = marker.len() > 1 && rest[marker.len()..].starts_with(&marker[..1]);

            if followed {
                index += 1;
                continue;
            }

            if !doubled {
                return Some(index);
            }

            index += 2;
            continue;
        }

        index += rest.chars().next().map_or(1, char::len_utf8);
    }

    None
}

fn inline_code(rest: &str) -> Option<(usize, &str)> {
    let fence = if rest.starts_with("``") { "``" } else { "`" };
    let after = &rest[fence.len()..];
    let close = after.find(fence)?;
    let code = &after[..close];

    (!code.is_empty()).then_some((fence.len() * 2 + close, code.trim_matches(' ')))
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn angle(rest: &str, style: Style) -> Option<(usize, Run)> {
    let close = rest.find('>')?;
    let inner = &rest[1..close];
    let consumed = close + 1;

    let run = |text: String| Run {
        text,
        style,
        ..Run::default()
    };

    if inner.starts_with("https://") || inner.starts_with("http://") {
        let mut link = run(inner.to_owned());
        link.url = Some(inner.to_owned());
        link.bracketed = true;
        return Some((consumed, link));
    }

    if let Some(id) = inner.strip_prefix("@&").filter(|id| digits(id)) {
        let mut role = run(format!("<@&{id}>"));
        role.mention = Some(Mention {
            kind: MentionKind::Role,
            id: id.to_owned(),
        });
        return Some((consumed, role));
    }

    if let Some(id) = inner
        .strip_prefix("@!")
        .or_else(|| inner.strip_prefix('@'))
        .filter(|id| digits(id))
    {
        let mut user = run(format!("<@{id}>"));
        user.mention = Some(Mention {
            kind: MentionKind::User,
            id: id.to_owned(),
        });
        return Some((consumed, user));
    }

    if let Some(id) = inner.strip_prefix('#').filter(|id| digits(id)) {
        let mut channel = run(format!("<#{id}>"));
        channel.mention = Some(Mention {
            kind: MentionKind::Channel,
            id: id.to_owned(),
        });
        return Some((consumed, channel));
    }

    if let Some(body) = inner.strip_prefix("t:") {
        let (unix, format) = body.split_once(':').unwrap_or((body, "f"));
        let format = format
            .chars()
            .next()
            .filter(|format| TIMESTAMP_FORMATS.contains(*format))?;
        let unix: i64 = unix.parse().ok()?;
        let mut timestamp = run(String::new());
        timestamp.timestamp = Some(Timestamp { unix, format });
        return Some((consumed, timestamp));
    }

    let (animated, body) = match inner.strip_prefix("a:") {
        Some(body) => (true, body),
        None => (false, inner.strip_prefix(':')?),
    };

    let (name, id) = body.split_once(':')?;

    if name.is_empty() || !digits(id) {
        return None;
    }

    let mut emoji = run(format!(":{name}:"));
    emoji.emoji = Some(Emoji {
        name: name.to_owned(),
        id: id.to_owned(),
        animated,
    });

    Some((consumed, emoji))
}

fn closing_index(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;

    for (index, character) in text.char_indices() {
        if character == open {
            depth += 1;
        } else if character == close {
            if depth == 0 {
                return Some(index);
            }

            depth -= 1;
        }
    }

    None
}

fn until_space(text: &str) -> &str {
    text.split(char::is_whitespace).next().unwrap_or_default()
}

fn masked_link(rest: &str) -> Option<(usize, &str, &str)> {
    let inside = rest.strip_prefix('[')?;
    let label = &inside[..closing_index(inside, '[', ']')?];
    let address = until_space(inside[label.len() + 1..].strip_prefix('(')?);
    let close = closing_index(address, '(', ')').or_else(|| address.find(')'))?;
    let url = &address[..close];

    if label.is_empty()
        || label.contains('\n')
        || !(url.starts_with("https://") || url.starts_with("http://"))
    {
        return None;
    }

    Some((label.len() + url.len() + "[]()".len(), label, url))
}

fn closes_nothing(url: &str) -> bool {
    url.ends_with(')') && url.matches(')').count() > url.matches('(').count()
}

fn bare_url_length(rest: &str) -> usize {
    let mut url = until_space(rest).split('<').next().unwrap_or_default();

    while url.ends_with(['.', ',', ':', ';', '"', '\'', ']', '!', '?']) || closes_nothing(url) {
        url = &url[..url.len() - 1];
    }

    url.len()
}

pub fn inline(source: &str) -> Vec<Run> {
    let mut parser = Parser { runs: Vec::new() };
    parser.parse(source, Style::default());

    parser.runs
}

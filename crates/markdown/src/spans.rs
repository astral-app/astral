use crate::blocks::{BlockKind, Line, QUOTE_TO_THE_END, read_line};
use crate::inline::{Span, SpanStyle, Spans, inline_spans};

const FENCE: &str = "```";

struct Fenced<'a> {
    before: &'a str,
    opening: &'a str,
    code: &'a str,
    closing: &'a str,
    after: &'a str,
}

fn language(code: &str) -> &str {
    code.split_once('\n')
        .map(|(first, _)| first)
        .filter(|first| !first.trim().contains(' '))
        .unwrap_or_default()
}

fn fenced(text: &str) -> Option<Fenced<'_>> {
    let (start, _) = text
        .match_indices(FENCE)
        .find(|(start, _)| !text[..*start].ends_with('\\'))?;
    let inside = start + FENCE.len();
    let close = inside + text[inside..].find(FENCE)?;
    let code = inside + language(&text[inside..close]).len();
    let end = close + FENCE.len();

    Some(Fenced {
        before: &text[..start],
        opening: &text[start..code],
        code: &text[code..close],
        closing: &text[close..end],
        after: &text[end..],
    })
}

const fn line_style(line: &Line<'_>) -> Option<SpanStyle> {
    match (line.kind, line.level) {
        (BlockKind::Heading, 1) => Some(SpanStyle::Heading1),
        (BlockKind::Heading, 2) => Some(SpanStyle::Heading2),
        (BlockKind::Heading, _) => Some(SpanStyle::Heading3),
        (BlockKind::Subtext, _) => Some(SpanStyle::Subtext),
        (BlockKind::Quote, _) => Some(SpanStyle::Quote),
        _ => None,
    }
}

fn line_spans<'a>(whole: &str, mut spans: Spans<'a>) -> Spans<'a> {
    let line = read_line(whole);

    if let Some(style) = line_style(&line) {
        spans.add(&whole[..whole.len() - line.text.len()], SpanStyle::Marker);
        spans.add(line.text, style);
    }

    inline_spans(line.text, spans)
}

struct Reader<'a> {
    spans: Spans<'a>,
    at_line_start: bool,
    quoted: bool,
}

impl<'a> Reader<'a> {
    fn plain(mut self, text: &str, to_the_end: &str) -> Self {
        if self.quoted {
            self.spans = inline_spans(text, self.spans);
            return self;
        }

        let mut start = 0;

        for line in text.split('\n') {
            if !self.at_line_start {
                self.spans = inline_spans(line, self.spans);
            } else if line.starts_with(QUOTE_TO_THE_END) {
                let body = start + QUOTE_TO_THE_END.len();
                self.spans.add(&text[start..body], SpanStyle::Marker);
                self.spans.add(&to_the_end[body..], SpanStyle::Quote);
                self.quoted = true;

                return self.plain(&text[body..], &to_the_end[body..]);
            } else {
                self.spans = line_spans(line, self.spans);
            }

            self.at_line_start = true;
            start += line.len() + 1;
        }

        self
    }
}

/// Every mark and every styled stretch of a text, by where it stands. Code between fences counts
/// wherever the fences stand.
pub fn spans(source: &str) -> Vec<Span> {
    let mut reader = Reader {
        spans: Spans::new(source),
        at_line_start: true,
        quoted: false,
    };

    let mut rest = source;

    while let Some(found) = fenced(rest) {
        reader = reader.plain(found.before, rest);
        reader.spans.add(found.opening, SpanStyle::Marker);
        reader.spans.add(found.code, SpanStyle::Code);
        reader.spans.add(found.closing, SpanStyle::Marker);
        reader.at_line_start = false;
        rest = found.after;
    }

    reader.plain(rest, rest).spans.found
}

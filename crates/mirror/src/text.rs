use std::collections::BTreeSet;

use crate::clock::Clock;
use crate::compose::ME;
use crate::ink;
use crate::node::{Node, Prop, node};
use crate::snapshot::{Message, Person, Playing, Polling, Snapshot, Unsent};
use astral_markdown::{Block, BlockKind, Emoji, Mention, MentionKind, Run, parse};

const BODY_SIZE: f64 = 16.0;
const EMOJI_SCALE: f64 = 1.25;
const HEADING_LINE: f64 = 1.334;
const JUMBO_EMOJI_SIZE: f64 = 48.0;
const MAX_JUMBO: usize = 27;
const VARIATION: char = '\u{fe0f}';
const JOINER: char = '\u{200d}';
const KEYCAP: char = '\u{20e3}';
const EDITED: &str = "(edited)";
const EDITED_SCALE: f64 = 0.625;
const CODE_SCALE: f64 = 0.85;
const MENTION_START: &str = "\u{2009}\u{2060}";
const MENTION_END: &str = "\u{2060}\u{2009}";
const CHIP_RADIUS: f64 = 4.0;
const BULLET: &str = "•";
const LIST_GUTTER: f64 = 16.0;
const CDN: &str = "https://cdn.discordapp.com";

type Span = Vec<(&'static str, Prop)>;

pub struct Writing<'a> {
    pub snapshot: &'a Snapshot,
    pub me: Option<&'a Person>,
    pub clock: Clock<'a>,
    pub starter: Option<&'a str>,
    pub private: bool,
    pub revealed: &'a BTreeSet<String>,
    pub polling: &'a Polling,
    pub playing: Option<&'a Playing>,
    pub read_to: Option<&'a str>,
}

#[derive(Clone, Copy)]
struct Look {
    size: f64,
    weight: i32,
    color: u32,
    revealed: bool,
}

const BODY: Look = Look {
    size: BODY_SIZE,
    weight: 400,
    color: ink::PRIMARY,
    revealed: false,
};

const QUOTED: Look = Look {
    size: 14.0,
    weight: 400,
    color: ink::SUBTLE,
    revealed: false,
};

fn is_pictograph(character: char) -> bool {
    matches!(u32::from(character),
        0x231a..=0x231b | 0x23e9..=0x23f3 | 0x23f8..=0x23fa | 0x25fd..=0x25fe | 0x2614..=0x2615
        | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab | 0x26bd..=0x26be
        | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd
        | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757
        | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55
        | 0x1f004 | 0x1f0cf | 0x1f18e | 0x1f191..=0x1f19a | 0x1f1e6..=0x1f1ff | 0x1f201
        | 0x1f21a | 0x1f22f | 0x1f232..=0x1f236 | 0x1f238..=0x1f23a | 0x1f250..=0x1f251
        | 0x1f300..=0x1f64f | 0x1f680..=0x1f6ff | 0x1f7e0..=0x1f7eb | 0x1f90c..=0x1f9ff
        | 0x1fa70..=0x1faff)
}

fn is_flag_letter(character: char) -> bool {
    matches!(u32::from(character), 0x1f1e6..=0x1f1ff)
}

fn is_skin_tone(character: char) -> bool {
    matches!(u32::from(character), 0x1f3fb..=0x1f3ff)
}

fn is_tag(character: char) -> bool {
    matches!(u32::from(character), 0xe0020..=0xe007f)
}

fn emoji_length(characters: &[char]) -> usize {
    let starts = |at: usize| {
        characters.get(at).is_some_and(|first| {
            is_pictograph(*first) || characters.get(at + 1) == Some(&VARIATION)
        })
    };

    if !starts(0) {
        return 0;
    }

    if is_flag_letter(characters[0]) {
        return if characters.get(1).is_some_and(|next| is_flag_letter(*next)) {
            2
        } else {
            0
        };
    }

    let mut end = 1;

    loop {
        while characters.get(end).is_some_and(|next| {
            *next == VARIATION || *next == KEYCAP || is_skin_tone(*next) || is_tag(*next)
        }) {
            end += 1;
        }

        if characters.get(end) == Some(&JOINER) && characters.len() > end + 1 {
            end += 2;
        } else {
            return end;
        }
    }
}

pub enum Piece {
    Plain(String),
    Emoji(String),
}

pub fn pieces(text: &str) -> Vec<Piece> {
    let characters: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut plain = String::new();
    let mut at = 0;

    while at < characters.len() {
        let length = emoji_length(&characters[at..]);

        if length == 0 {
            plain.push(characters[at]);
            at += 1;
            continue;
        }

        if !plain.is_empty() {
            found.push(Piece::Plain(std::mem::take(&mut plain)));
        }

        found.push(Piece::Emoji(characters[at..at + length].iter().collect()));
        at += length;
    }

    if !plain.is_empty() {
        found.push(Piece::Plain(plain));
    }

    found
}

pub fn emoji_uri(emoji: &str) -> String {
    let points: Vec<String> = emoji
        .chars()
        .map(|character| format!("{:x}", u32::from(character)))
        .collect();

    format!("emoji://{}", points.join("-"))
}

fn emoji_width(size: f64) -> f64 {
    match size {
        JUMBO_EMOJI_SIZE.. => 52.0,
        30.0.. => 34.0,
        _ => (size * 1.05).ceil(),
    }
}

pub fn emoji_span(shown: &str, uri: String, size: f64, color: u32, index: usize) -> Prop {
    let image = vec![
        ("uri", uri.into()),
        ("size", size.into()),
        ("emoji", true.into()),
        ("width", emoji_width(size).into()),
        ("textEmoji", true.into()),
    ];

    Prop::Map(vec![
        ("text", shown.into()),
        ("color", color.into()),
        ("image", Prop::Map(image)),
        ("link", index.to_string().into()),
        ("accessibilityLabel", format!("{shown} (Emoji)").into()),
        ("linkStaticText", true.into()),
        ("linkPressLook", "dim".into()),
    ])
}

fn custom_emoji_uri(emoji: &Emoji) -> String {
    let query = if emoji.animated {
        "?size=160&animated=true"
    } else {
        "?size=160"
    };

    format!("{CDN}/emojis/{}.webp{query}", emoji.id)
}

fn listed(marker: String, level: u32, look: Look, line: Node) -> Node {
    node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("align", "start")
        .with(node("view").set("width", f64::from(level) * LIST_GUTTER))
        .with(
            body(look.size, look.weight, ink::NORMAL)
                .set("text", marker)
                .set("minWidth", LIST_GUTTER),
        )
        .with(
            node("view")
                .set("flex", 1.0)
                .set("align", "stretch")
                .with(line),
        )
}

impl Writing<'_> {
    pub fn person(&self, id: &str) -> Person {
        self.me.filter(|_| id == ME).cloned().unwrap_or_else(|| {
            if self.private {
                self.snapshot.contact(id)
            } else {
                self.snapshot.person(id)
            }
        })
    }

    pub fn contact(&self, id: &str) -> Person {
        self.me
            .filter(|_| id == ME)
            .cloned()
            .unwrap_or_else(|| self.snapshot.contact(id))
    }

    pub fn mention(&self, mention: &Mention, shown: &str) -> (String, u32, u32) {
        let plain = |name: String| (name, ink::MENTION, ink::MENTION_FILL);

        match mention.kind {
            MentionKind::User => plain(format!("@{}", self.person(&mention.id).name)),
            MentionKind::Channel => plain(self.snapshot.channel(&mention.id).map_or_else(
                || "#No Access".to_owned(),
                |found| format!("#{}", found.name),
            )),
            MentionKind::Role => {
                let role = self.snapshot.roles.get(&mention.id);
                let name = role.map_or("unknown-role", |role| role.name.as_str());

                match ink::of(role.and_then(|role| role.color.as_deref())) {
                    Some(color) => (format!("@{name}"), color, ink::faint(color)),
                    None => plain(format!("@{name}")),
                }
            }
            MentionKind::Everyone | MentionKind::Here => plain(shown.to_owned()),
        }
    }

    fn styled(run: &Run, look: Look, text: String, color: u32) -> Span {
        let mut span: Span = vec![("text", text.into()), ("color", color.into())];
        let style = run.style;

        for (name, active) in [
            ("bold", style.bold),
            ("italic", style.italic),
            ("underline", style.underline),
            ("strike", style.strike),
        ] {
            if active {
                span.push((name, true.into()));
            }
        }

        if style.code {
            span.push(("code", true.into()));
            span.push(("bg", ink::INLINE_CODE.into()));
            span.push(("bgRadius", CHIP_RADIUS.into()));
            span.push(("scale", CODE_SCALE.into()));
        }

        if style.spoiler {
            let fill = if look.revealed {
                ink::TILE
            } else {
                ink::HIDDEN
            };

            span.push(("bg", fill.into()));
        }

        span
    }

    fn spans(&self, run: &Run, look: Look, emoji_size: f64, spans: &mut Vec<Prop>) {
        let color = if run.style.spoiler && !look.revealed {
            ink::HIDDEN
        } else {
            look.color
        };

        if let Some(mention) = &run.mention {
            let (name, color, fill) = self.mention(mention, &run.text);
            let link = spans.len().to_string();

            for part in [MENTION_START, name.as_str(), MENTION_END] {
                let mut span = Self::styled(run, look, part.to_owned(), color);
                span.push(("weight", 600.into()));
                span.push(("bg", fill.into()));
                span.push(("bgRadius", CHIP_RADIUS.into()));
                span.push(("link", link.clone().into()));
                spans.push(Prop::Map(span));
            }
        } else if let Some(emoji) = &run.emoji {
            let uri = custom_emoji_uri(emoji);
            spans.push(emoji_span(&run.text, uri, emoji_size, color, spans.len()));
        } else if let Some(timestamp) = &run.timestamp {
            let shown = self.clock.spoken(timestamp.unix.saturating_mul(1000));
            let mut span = Self::styled(run, look, shown, color);
            span.push(("bg", ink::TILE.into()));
            spans.push(Prop::Map(span));
        } else if run.url.is_some() {
            let mut span = Self::styled(run, look, run.text.clone(), ink::LINK);
            span.push(("weight", 400.into()));
            span.push(("link", spans.len().to_string().into()));
            span.push(("linkStaticText", true.into()));
            span.push(("linkPressLook", "dim".into()));
            spans.push(Prop::Map(span));
        } else if run.style.code {
            let padded = format!("\u{205f}{}\u{205f}", run.text);
            spans.push(Prop::Map(Self::styled(run, look, padded, color)));
        } else {
            for piece in pieces(&run.text) {
                spans.push(match piece {
                    Piece::Plain(text) => {
                        let mut span = Self::styled(run, look, text, color);

                        if run.style.spoiler && !look.revealed {
                            span.push(("link", spans.len().to_string().into()));
                        }

                        Prop::Map(span)
                    }
                    Piece::Emoji(emoji) => {
                        emoji_span(&emoji, emoji_uri(&emoji), emoji_size, color, spans.len())
                    }
                });
            }
        }
    }

    fn line(&self, runs: &[Run], look: Look, edited: bool) -> Node {
        let jumbo = look.size.to_bits() == BODY_SIZE.to_bits() && !edited && is_jumbo(runs);

        let emoji_size = if jumbo {
            JUMBO_EMOJI_SIZE
        } else {
            look.size * EMOJI_SCALE
        };

        let mut spans = Vec::new();

        for run in runs {
            self.spans(run, look, emoji_size, &mut spans);
        }

        if edited {
            spans.extend([" ", EDITED].map(|text| {
                Prop::Map(vec![
                    ("text", text.into()),
                    ("weight", 500.into()),
                    ("color", ink::MUTED.into()),
                    ("scale", EDITED_SCALE.into()),
                ])
            }));
        }

        body(look.size, look.weight, look.color).set("spans", Prop::List(spans))
    }

    fn block(&self, block: &Block, base: Look, edited: bool) -> Node {
        let look = match (block.kind, block.level) {
            (BlockKind::Heading, 1) => Look {
                size: 24.0,
                weight: 800,
                ..base
            },
            (BlockKind::Heading, 2) => Look {
                size: 20.0,
                weight: 700,
                ..base
            },
            (BlockKind::Heading, _) => Look {
                weight: 700,
                ..base
            },
            (BlockKind::Subtext, _) => Look {
                size: 14.0,
                color: ink::SUBTLE,
                ..base
            },
            (BlockKind::CodeBlock, _) => Look { size: 14.0, ..base },
            _ => base,
        };

        let line = self.line(&block.runs, look, edited);

        match block.kind {
            BlockKind::Heading => node("view")
                .set("direction", "column")
                .set("padding", [0.0, 8.0, 0.0, 8.0])
                .set("width", "fill")
                .set("align", "stretch")
                .with(line.set("lineHeight", look.size * HEADING_LINE)),
            BlockKind::Bullet => listed(BULLET.to_owned(), block.level, look, line),
            BlockKind::Ordered => listed(
                format!("{}.", block.number.unwrap_or(1)),
                block.level,
                look,
                line,
            ),
            BlockKind::Subtext => line.set("lineHeight", 18.0),
            BlockKind::Quote => node("view")
                .set("direction", "row")
                .set("width", "fill")
                .set("gap", 8.0)
                .set("align", "stretch")
                .with(
                    node("view")
                        .set("width", 4.0)
                        .set("radius", 4.0)
                        .set("background", ink::HIDDEN),
                )
                .with(node("view").set("flex", 1.0).with(line)),
            BlockKind::CodeBlock => node("view")
                .set("width", "fill")
                .set("background", ink::CODE)
                .set("radius", 8.0)
                .set("borderWidth", 1.0)
                .set("borderColor", ink::LINE)
                .set("padding", [9.0, 9.0, 9.0, 9.0])
                .with(line.set("fontFamily", "monospace")),
            _ => line,
        }
    }

    fn blocks(&self, source: &str, look: Look, edited: bool) -> Vec<Node> {
        let blocks = parse(source);
        let last = blocks.len().saturating_sub(1);

        blocks
            .iter()
            .enumerate()
            .map(|(index, block)| self.block(block, look, edited && index == last))
            .collect()
    }

    pub fn message(&self, message: &Message) -> Vec<Node> {
        let look = Look {
            revealed: self.revealed.contains(&message.id),
            color: match message.unsent {
                Some(Unsent::Sending) => ink::MUTED,
                Some(Unsent::Failed) => ink::DANGER,
                None => BODY.color,
            },
            ..BODY
        };

        self.blocks(&message.content, look, message.edited)
    }

    /// The words of a bot's part, as large as a message.
    pub fn part(&self, source: &str) -> Vec<Node> {
        self.blocks(source, BODY, false)
    }

    pub fn embed(&self, source: &str, weight: i32) -> Vec<Node> {
        let look = Look {
            size: 14.0,
            weight,
            color: ink::NORMAL,
            revealed: false,
        };

        self.blocks(source, look, false)
    }

    pub fn quote(&self, source: &str) -> Vec<Prop> {
        let mut spans = Vec::new();

        for block in parse(source) {
            if !spans.is_empty() {
                spans.push(Prop::Map(vec![("text", " ".into())]));
            }

            for run in &block.runs {
                let run = Run {
                    text: run.text.replace('\n', " "),
                    ..run.clone()
                };

                self.spans(&run, QUOTED, QUOTED.size * EMOJI_SCALE, &mut spans);
            }
        }

        spans
    }

    pub fn plain(&self, source: &str) -> String {
        let mut shown = String::new();

        for block in parse(source) {
            if !shown.is_empty() {
                shown.push(' ');
            }

            for run in &block.runs {
                match &run.mention {
                    Some(mention) => shown.push_str(&self.mention(mention, &run.text).0),
                    None => shown.push_str(&run.text),
                }
            }
        }

        shown.replace('\n', " ")
    }
}

fn is_jumbo(runs: &[Run]) -> bool {
    let mut count = 0;

    for run in runs {
        if run.emoji.is_some() {
            count += 1;
            continue;
        }

        if run.mention.is_some() || run.timestamp.is_some() {
            return false;
        }

        for piece in pieces(&run.text) {
            match piece {
                Piece::Emoji(_) => count += 1,
                Piece::Plain(text) if text.trim().is_empty() => {}
                Piece::Plain(_) => return false,
            }
        }
    }

    (1..=MAX_JUMBO).contains(&count)
}

fn body(size: f64, weight: i32, color: u32) -> Node {
    node("text")
        .set("color", color)
        .set("fontSize", size)
        .set("fontWeight", weight)
        .set("platformText", true)
        .set("notoFallback", true)
        .set("uiFontMetrics", true)
        .set("textBreakStrategy", "simple")
        .set("selectable", false)
        .set("accessibilityTextElement", "hidden")
        .set("width", "fill")
        .on(&["linkPress", "linkLongPress", "linkLongPressEnd"])
}

pub fn link_label(text: &str, size: f64, weight: i32, line: f64) -> Node {
    let span = vec![
        ("text", text.into()),
        ("color", ink::LINK.into()),
        ("link", "0".into()),
        ("linkStaticText", true.into()),
        ("linkPressLook", "dim".into()),
    ];

    label("", size, weight, line, ink::LINK)
        .set("text", Prop::Unset)
        .set("spans", Prop::List(vec![Prop::Map(span)]))
        .on(&["linkPress", "linkLongPress"])
}

pub fn label(text: impl Into<String>, size: f64, weight: i32, line: f64, color: u32) -> Node {
    node("text")
        .set("text", text.into())
        .set("color", color)
        .set("fontSize", size)
        .set("fontWeight", weight)
        .set("lineHeight", line)
        .set("platformText", true)
        .set("notoFallback", true)
        .set("uiFontMetrics", true)
        .set("maxLines", 1)
}

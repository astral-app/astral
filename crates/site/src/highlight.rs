use std::str::FromStr;
use std::sync::OnceLock;

use serde_json::{Value, json};
use syntect::easy::HighlightLines;
use syntect::highlighting::{
    Color, FontStyle, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings,
};
use syntect::parsing::{SyntaxDefinition, SyntaxReference, SyntaxSet, SyntaxSetBuilder};
use syntect::util::LinesWithEndings;

const LUALS_SYNTAX: &str = include_str!("luals.sublime-syntax");

const TOKENS: [&str; 13] = [
    "foreground",
    "token-link",
    "token-string",
    "token-comment",
    "token-constant",
    "token-keyword",
    "token-parameter",
    "token-function",
    "token-string-expression",
    "token-punctuation",
    "token-inserted",
    "token-deleted",
    "token-changed",
];

const FOREGROUND: u8 = 0;
const LINK: u8 = 1;
const STRING: u8 = 2;
const COMMENT: u8 = 3;
const CONSTANT: u8 = 4;
const KEYWORD: u8 = 5;
const PARAMETER: u8 = 6;
const FUNCTION: u8 = 7;
const STRING_EXPRESSION: u8 = 8;
const PUNCTUATION: u8 = 9;
const INSERTED: u8 = 10;
const DELETED: u8 = 11;
const CHANGED: u8 = 12;

const ITALIC: u8 = 1;
const BOLD: u8 = 2;
const UNDERLINE: u8 = 4;

const PLUTO_LANGUAGES: [&str; 2] = ["lua", "pluto"];
const PLUTO_KEYWORD: &str = "fn";

struct Rule {
    scopes: &'static str,
    token: Option<u8>,
    style: Option<FontStyle>,
}

const fn colored(scopes: &'static str, token: u8) -> Rule {
    Rule {
        scopes,
        token: Some(token),
        style: None,
    }
}

const fn styled(scopes: &'static str, style: FontStyle) -> Rule {
    Rule {
        scopes,
        token: None,
        style: Some(style),
    }
}

const RULES: [Rule; 17] = [
    colored(
        "keyword.operator.accessor, meta.group.braces.round.function.arguments, meta.template.expression, markup.fenced_code meta.embedded.block",
        FOREGROUND,
    ),
    styled("emphasis", FontStyle::ITALIC),
    styled(
        "strong, markup.heading.markdown, markup.bold.markdown",
        FontStyle::BOLD,
    ),
    styled("markup.italic.markdown", FontStyle::ITALIC),
    Rule {
        scopes: "meta.link.inline.markdown",
        token: Some(LINK),
        style: Some(FontStyle::UNDERLINE),
    },
    colored("string, markup.fenced_code, markup.inline", STRING),
    colored("comment, string.quoted.docstring.multi", COMMENT),
    colored(
        "constant.numeric, constant.language, constant.other.placeholder, constant.character.format.placeholder, variable.language.this, variable.other.object, variable.other.class, variable.other.constant, meta.property-name, meta.property-value, support",
        CONSTANT,
    ),
    colored(
        "keyword, storage.modifier, storage.type, storage.control.clojure, entity.name.function.clojure, entity.name.tag.yaml, support.function.node, support.type.property-name.json, punctuation.separator.key-value, punctuation.definition.template-expression",
        KEYWORD,
    ),
    colored("variable.parameter.function", PARAMETER),
    colored(
        "support.function, entity.name.type, entity.other.inherited-class, meta.function-call, meta.instance.constructor, entity.other.attribute-name, entity.name.function, constant.keyword.clojure",
        FUNCTION,
    ),
    colored(
        "entity.name.tag, string.quoted, string.regexp, string.interpolated, string.template, string.unquoted.plain.out.yaml, keyword.other.template",
        STRING_EXPRESSION,
    ),
    colored(
        "punctuation.definition.arguments, punctuation.definition.dict, punctuation.separator, meta.function-call.arguments",
        PUNCTUATION,
    ),
    colored(
        "markup.underline.link, punctuation.definition.metadata.markdown",
        LINK,
    ),
    colored("markup.inserted, meta.diff.header.to-file, punctuation.definition.inserted", INSERTED),
    colored("markup.deleted, meta.diff.header.from-file, punctuation.definition.deleted", DELETED),
    colored("markup.changed, punctuation.definition.changed", CHANGED),
];

fn token_color(token: u8) -> Color {
    Color {
        r: token,
        g: 0,
        b: 0,
        a: u8::MAX,
    }
}

fn theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();

    THEME.get_or_init(|| Theme {
        name: Some("astral".into()),
        author: None,
        settings: ThemeSettings {
            foreground: Some(token_color(FOREGROUND)),
            ..ThemeSettings::default()
        },
        scopes: RULES
            .iter()
            .filter_map(|rule| {
                Some(ThemeItem {
                    scope: ScopeSelectors::from_str(rule.scopes).ok()?,
                    style: StyleModifier {
                        foreground: rule.token.map(token_color),
                        background: None,
                        font_style: rule.style,
                    },
                })
            })
            .collect(),
    })
}

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();

    SYNTAXES.get_or_init(two_face::syntax::extra_newlines)
}

fn luals() -> &'static SyntaxSet {
    static LUALS: OnceLock<SyntaxSet> = OnceLock::new();

    LUALS.get_or_init(|| {
        let mut builder = SyntaxSetBuilder::new();

        if let Ok(definition) = SyntaxDefinition::load_from_str(LUALS_SYNTAX, true, None) {
            builder.add(definition);
        }

        builder.build()
    })
}

fn find(language: &str) -> Option<(&'static SyntaxReference, &'static SyntaxSet)> {
    let language = language.trim().to_ascii_lowercase();

    if language.is_empty() || language == "text" {
        return None;
    }

    if language == "luals" {
        let set = luals();
        return set.syntaxes().first().map(|syntax| (syntax, set));
    }

    let token = if language == "pluto" { "lua" } else { language.as_str() };
    let set = syntaxes();

    set.find_syntax_by_token(token)
        .or_else(|| {
            set.syntaxes()
                .iter()
                .find(|syntax| syntax.name.eq_ignore_ascii_case(token))
        })
        .map(|syntax| (syntax, set))
}

fn font_flags(style: FontStyle) -> u8 {
    let mut flags = 0;

    if style.contains(FontStyle::ITALIC) {
        flags |= ITALIC;
    }

    if style.contains(FontStyle::BOLD) {
        flags |= BOLD;
    }

    if style.contains(FontStyle::UNDERLINE) {
        flags |= UNDERLINE;
    }

    flags
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

const LUA_KEYWORD: &str = "function";

struct Rewritten {
    text: String,
    original: Vec<usize>,
}

fn rewrite_pluto(line: &str) -> Rewritten {
    let bytes = line.as_bytes();
    let mut text = String::with_capacity(line.len());
    let mut original = Vec::with_capacity(line.len() + 1);
    let mut index = 0;

    while index < bytes.len() {
        let end = index + PLUTO_KEYWORD.len();
        let keyword = line[index..].starts_with(PLUTO_KEYWORD)
            && (index == 0 || !is_word_byte(bytes[index - 1]))
            && (end == bytes.len() || !is_word_byte(bytes[end]));

        if keyword {
            text.push_str(LUA_KEYWORD);
            original.push(index);
            original.extend(std::iter::repeat_n(end, LUA_KEYWORD.len() - 1));
            index = end;
            continue;
        }

        let width = line[index..].chars().next().map_or(1, char::len_utf8);
        text.push_str(&line[index..index + width]);
        original.extend(index..index + width);
        index += width;
    }

    original.push(line.len());

    Rewritten { text, original }
}

fn merged(runs: Vec<(String, u8, u8)>) -> Vec<Value> {
    let mut joined: Vec<(String, u8, u8)> = Vec::new();

    for (text, token, flags) in runs {
        match joined.last_mut() {
            Some(last) if last.1 == token && last.2 == flags => last.0.push_str(&text),
            _ => joined.push((text, token, flags)),
        }
    }

    joined
        .into_iter()
        .map(|(text, token, flags)| json!([text, TOKENS[usize::from(token)], flags]))
        .collect()
}

pub fn highlight(code: &str, language: &str) -> String {
    let found = find(language);
    let pluto = PLUTO_LANGUAGES.contains(&language.trim().to_ascii_lowercase().as_str());
    let mut highlighter = found.map(|(syntax, _)| HighlightLines::new(syntax, theme()));
    let mut lines = Vec::new();

    for line in LinesWithEndings::from(code) {
        let mut runs = Vec::new();

        match (highlighter.as_mut(), found) {
            (Some(lines_highlighter), Some((_, set))) => {
                let rewritten = if pluto {
                    rewrite_pluto(line)
                } else {
                    Rewritten {
                        text: line.to_owned(),
                        original: (0..=line.len()).collect(),
                    }
                };
                let mut offset = 0;

                for (style, piece) in lines_highlighter
                    .highlight_line(&rewritten.text, set)
                    .unwrap_or_default()
                {
                    let start = rewritten.original[offset];
                    offset += piece.len();
                    let text = line[start..rewritten.original[offset]].trim_end_matches(['\n', '\r']);

                    if !text.is_empty() {
                        runs.push((text.to_owned(), style.foreground.r, font_flags(style.font_style)));
                    }
                }
            }
            _ => {
                let text = line.trim_end_matches(['\n', '\r']);

                if !text.is_empty() {
                    runs.push((text.to_owned(), FOREGROUND, 0));
                }
            }
        }

        lines.push(Value::Array(merged(runs)));
    }

    json!({
        "found": found.is_some(),
        "lines": lines,
    })
    .to_string()
}

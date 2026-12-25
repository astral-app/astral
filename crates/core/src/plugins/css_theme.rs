use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

const MAX_REFERENCE_DEPTH: usize = 8;
const MAX_REFERENCES: usize = 256;
const MAX_EXPANDED: usize = 4 << 10;
const REFERENCE: &str = "var(";

fn without_comments(css: &str) -> String {
    let mut output = String::with_capacity(css.len());
    let mut rest = css;

    while let Some(start) = rest.find("/*") {
        output.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }

    output.push_str(rest);

    output
}

fn declarations(body: &str, variables: &mut Variables) {
    for declaration in body.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };

        let name = name.trim();

        if let Some(variable) = name.strip_prefix("--") {
            let value = value.trim().trim_end_matches("!important").trim();
            variables.insert(variable.to_ascii_lowercase(), value.to_owned());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Appearance {
    Any,
    Dark,
    Midnight,
    Light,
}

const MARKERS: [(&str, Appearance); 8] = [
    ("theme-dark", Appearance::Dark),
    ("theme-midnight", Appearance::Midnight),
    ("theme-light", Appearance::Light),
    ("prefers-color-scheme:dark", Appearance::Dark),
    ("prefers-color-scheme:light", Appearance::Light),
    ("data-theme=dark", Appearance::Dark),
    ("data-theme=midnight", Appearance::Midnight),
    ("data-theme=light", Appearance::Light),
];

fn split_negations(selector: &str) -> (String, String) {
    let (mut kept, mut negated) = (String::new(), String::new());
    let mut rest = selector;

    while let Some((before, after)) = rest.split_once(":not(") {
        let (inner, remaining) = after.split_once(')').unwrap_or((after, ""));
        kept.push_str(before);
        negated.push_str(inner);
        rest = remaining;
    }

    kept.push_str(rest);

    (kept, negated)
}

fn marked(selector: &str) -> Option<Appearance> {
    let mut found = MARKERS
        .iter()
        .filter(|(marker, _)| selector.contains(marker))
        .map(|(_, appearance)| *appearance);
    let first = found.next()?;

    if found.all(|other| other == first) {
        Some(first)
    } else {
        None
    }
}

fn part_appearance(selector: &str) -> Appearance {
    let (kept, negated) = split_negations(selector);

    marked(&kept).unwrap_or_else(|| match marked(&negated) {
        Some(Appearance::Light) => Appearance::Dark,
        Some(Appearance::Dark) => Appearance::Light,
        _ => Appearance::Any,
    })
}

fn appearance(selector: &str) -> Appearance {
    let selector: String = selector
        .chars()
        .filter(|character| !character.is_whitespace() && !matches!(character, '"' | '\''))
        .collect::<String>()
        .to_ascii_lowercase();
    let mut parts = selector.split(',').map(part_appearance);
    let first = parts.next().unwrap_or(Appearance::Any);

    if parts.all(|part| part == first) {
        first
    } else {
        Appearance::Any
    }
}

/// The declarations of a stylesheet in order, each with the appearance its selectors ask for.
fn blocks(css: &str) -> Vec<(Appearance, &str)> {
    let mut found = Vec::new();
    let mut open = Vec::new();
    let mut start = 0;

    for (index, character) in css.char_indices() {
        let current = open.last().copied();

        match character {
            '{' => {
                let text = &css[start..index];
                let (declared, selector) = text.rsplit_once(';').unwrap_or(("", text));
                found.extend(current.map(|current| (current, declared)));
                let own = appearance(selector);
                open.push(if own == Appearance::Any {
                    current.unwrap_or(own)
                } else {
                    own
                });
                start = index + 1;
            }
            '}' => {
                found.extend(current.map(|current| (current, &css[start..index])));
                open.pop();
                start = index + 1;
            }
            _ => {}
        }
    }

    found.extend(open.last().map(|current| (*current, &css[start..])));

    found
}

type Variables = BTreeMap<String, String>;

struct Sets {
    dark: Variables,
    light: Option<Variables>,
}

fn sets(css: &str) -> Sets {
    let css = without_comments(css);
    let (mut all, mut dark, mut midnight, mut light) = (
        Variables::new(),
        Variables::new(),
        Variables::new(),
        Variables::new(),
    );
    let mut has_light = false;

    for (appearance, body) in blocks(&css) {
        declarations(body, &mut all);

        match appearance {
            Appearance::Any => {
                declarations(body, &mut dark);
                declarations(body, &mut light);
            }
            Appearance::Dark => declarations(body, &mut dark),
            Appearance::Midnight => declarations(body, &mut midnight),
            Appearance::Light => {
                has_light = true;
                declarations(body, &mut light);
            }
        }
    }

    for (name, value) in midnight {
        dark.entry(name).or_insert(value);
    }

    if !has_light || dark.is_empty() {
        return Sets {
            dark: all,
            light: None,
        };
    }

    Sets {
        dark,
        light: Some(light),
    }
}

/// Where the bracket that is already open closes, past any that open inside it.
fn closing(text: &str) -> Option<usize> {
    let mut open = 1;

    text.char_indices().find_map(|(index, character)| {
        match character {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }

        (open == 0).then_some(index)
    })
}

/// Puts variables in place of their names, with a budget that a stylesheet whose variables multiply runs out of.
struct Expansion<'a> {
    variables: &'a Variables,
    references: usize,
}

impl Expansion<'_> {
    fn expand(&mut self, value: &str, depth: usize) -> Option<String> {
        if depth > MAX_REFERENCE_DEPTH {
            return None;
        }

        let value = value.to_ascii_lowercase();
        let mut output = String::new();
        let mut rest = value.as_str();

        while let Some(start) = rest.find(REFERENCE) {
            output.push_str(&rest[..start]);
            let inner = &rest[start + REFERENCE.len()..];
            let end = closing(inner)?;
            output.push_str(&self.referenced(&inner[..end], depth)?);
            rest = &inner[end + 1..];

            if output.len() > MAX_EXPANDED {
                return None;
            }
        }

        output.push_str(rest);
        (output.len() <= MAX_EXPANDED).then_some(output)
    }

    fn referenced(&mut self, reference: &str, depth: usize) -> Option<String> {
        self.references = self.references.checked_sub(1)?;

        let (name, fallback) = match reference.split_once(',') {
            Some((name, fallback)) => (name, Some(fallback)),
            None => (reference, None),
        };

        let variables = self.variables;

        variables
            .get(name.trim().trim_start_matches("--"))
            .and_then(|value| self.expand(value, depth + 1))
            .or_else(|| self.expand(fallback?, depth + 1))
    }
}

fn resolve(value: &str, variables: &Variables) -> Option<String> {
    let mut expansion = Expansion {
        variables,
        references: MAX_REFERENCES,
    };

    let expanded = expansion.expand(value, 0)?;

    super::css_color::parse(expanded.trim())
}

fn token(name: &str) -> String {
    name.replace('-', "_").to_ascii_uppercase()
}

fn resolved(variables: &Variables) -> BTreeMap<String, String> {
    variables
        .iter()
        .filter_map(|(name, value)| Some((token(name), resolve(value, variables)?)))
        .collect()
}

pub fn colours(css: &str) -> BTreeMap<String, String> {
    resolved(&sets(css).dark)
}

fn semantic_colours(sets: &Sets) -> Map<String, Value> {
    let dark = resolved(&sets.dark);

    let Some(light) = sets.light.as_ref().map(resolved) else {
        return dark
            .into_iter()
            .map(|(name, value)| (name, Value::String(value)))
            .collect();
    };

    let names: BTreeSet<&String> = dark.keys().chain(light.keys()).collect();

    names
        .into_iter()
        .map(|name| {
            let (dark, light) = (dark.get(name), light.get(name));

            let value = if dark == light {
                json!(dark)
            } else {
                json!([dark, light])
            };

            (name.clone(), value)
        })
        .collect()
}

pub fn remote_imports(css: &str) -> usize {
    without_comments(css)
        .lines()
        .filter(|line| line.trim_start().starts_with("@import"))
        .count()
}

fn meta(css: &str, field: &str) -> Option<String> {
    let marker = format!("@{field}");

    css.lines().find_map(|line| {
        let line = line.trim().trim_start_matches(['/', '*']).trim();
        line.strip_prefix(&marker)
            .map(|value| value.trim().trim_end_matches("*/").trim())
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

pub fn is_css(source: &str) -> bool {
    !source.trim_start().starts_with('{')
}

pub fn as_unbound_theme(css: &str) -> Value {
    let sets = sets(css);

    json!({
        "name": meta(css, "name").unwrap_or_default(),
        "description": meta(css, "description").unwrap_or_default(),
        "format": "css",
        "raw": resolved(&sets.dark),
        "semantic": semantic_colours(&sets),
    })
}

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

const MAX_REFERENCE_DEPTH: usize = 8;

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

fn declarations(body: &str, variables: &mut BTreeMap<String, String>) {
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

pub fn variables(css: &str) -> BTreeMap<String, String> {
    let css = without_comments(css);
    let mut variables = BTreeMap::new();
    let mut rest = css.as_str();

    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}').unwrap_or(after.len());
        let body = &after[..close];
        let body = body.rsplit_once('{').map_or(body, |(_, inner)| inner);
        declarations(body, &mut variables);
        rest = after.get(close + 1..).unwrap_or("");
    }

    variables
}

fn resolve(value: &str, variables: &BTreeMap<String, String>, depth: usize) -> Option<String> {
    if depth > MAX_REFERENCE_DEPTH {
        return None;
    }

    let value = value.trim();
    let lower = value.to_ascii_lowercase();

    if let Some(inner) = lower
        .strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (name, fallback) = inner.split_once(',').unwrap_or((inner, ""));
        let referenced = variables.get(name.trim().trim_start_matches("--"));

        return referenced
            .and_then(|referenced| resolve(referenced, variables, depth + 1))
            .or_else(|| resolve(fallback, variables, depth + 1));
    }

    if lower.contains("var(") {
        let expanded = expand(&lower, variables, depth)?;
        return resolve(&expanded, variables, depth + 1);
    }

    super::css_color::parse(&lower)
}

fn expand(value: &str, variables: &BTreeMap<String, String>, depth: usize) -> Option<String> {
    let mut output = String::new();
    let mut rest = value;

    while let Some(start) = rest.find("var(") {
        output.push_str(&rest[..start]);
        let inner = &rest[start + 4..];
        let end = inner.find(')')?;
        let (name, _) = inner[..end].split_once(',').unwrap_or((&inner[..end], ""));
        let referenced = variables.get(name.trim().trim_start_matches("--"))?;

        if referenced.contains("var(") && depth >= MAX_REFERENCE_DEPTH {
            return None;
        }

        output.push_str(referenced);
        rest = &inner[end + 1..];
    }

    output.push_str(rest);

    Some(output)
}

fn token(name: &str) -> String {
    name.replace('-', "_").to_ascii_uppercase()
}

pub fn colours(css: &str) -> BTreeMap<String, String> {
    let variables = variables(css);

    variables
        .iter()
        .filter_map(|(name, value)| Some((token(name), resolve(value, &variables, 0)?)))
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
    let colours: Map<String, Value> = colours(css)
        .into_iter()
        .map(|(name, value)| (name, Value::String(value)))
        .collect();

    json!({
        "name": meta(css, "name").unwrap_or_default(),
        "description": meta(css, "description").unwrap_or_default(),
        "format": "css",
        "raw": colours,
        "semantic": colours,
    })
}

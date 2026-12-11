use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

const MAX_REFERENCE_DEPTH: usize = 8;
const OPAQUE: u8 = 255;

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

fn channel(text: &str, scale: f64) -> Option<f64> {
    let text = text.trim();

    match text.strip_suffix('%') {
        Some(percent) => percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value / 100.0 * scale),
        None => text.parse::<f64>().ok(),
    }
}

fn alpha(text: Option<&str>) -> Option<f64> {
    text.map_or(Some(1.0), |text| channel(text, 1.0))
        .map(|value| value.clamp(0.0, 1.0))
}

fn arguments(inner: &str) -> (Vec<&str>, Option<&str>) {
    let (colour, opacity) = match inner.split_once('/') {
        Some((colour, opacity)) => (colour, Some(opacity.trim())),
        None => (inner, None),
    };

    let parts: Vec<&str> = colour
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect();

    match (parts.as_slice(), opacity) {
        ([first, second, third, fourth], None) => (vec![first, second, third], Some(fourth)),
        _ => (parts, opacity),
    }
}

fn hex(red: f64, green: f64, blue: f64, opacity: f64) -> String {
    let byte = |value: f64| value.round().clamp(0.0, f64::from(OPAQUE)) as u8;
    let alpha = byte(opacity * f64::from(OPAQUE));

    if alpha == OPAQUE {
        format!("#{:02X}{:02X}{:02X}", byte(red), byte(green), byte(blue))
    } else {
        format!(
            "#{:02X}{:02X}{:02X}{alpha:02X}",
            byte(red),
            byte(green),
            byte(blue)
        )
    }
}

fn from_rgb(inner: &str) -> Option<String> {
    let (parts, opacity) = arguments(inner);

    let [red, green, blue] = parts.as_slice() else {
        return None;
    };

    Some(hex(
        channel(red, f64::from(OPAQUE))?,
        channel(green, f64::from(OPAQUE))?,
        channel(blue, f64::from(OPAQUE))?,
        alpha(opacity)?,
    ))
}

fn from_hsl(inner: &str) -> Option<String> {
    let (parts, opacity) = arguments(inner);

    let [hue, saturation, lightness] = parts.as_slice() else {
        return None;
    };

    let hue = hue
        .trim_end_matches("deg")
        .parse::<f64>()
        .ok()?
        .rem_euclid(360.0);
    let saturation = channel(saturation, 1.0)?.clamp(0.0, 1.0);
    let lightness = channel(lightness, 1.0)?.clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());

    let (red, green, blue) = match (hue / 60.0) as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };

    let offset = lightness - chroma / 2.0;
    let scale = |value: f64| (value + offset) * f64::from(OPAQUE);

    Some(hex(scale(red), scale(green), scale(blue), alpha(opacity)?))
}

fn from_hex(digits: &str) -> Option<String> {
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let doubled = |text: &str| {
        text.chars()
            .flat_map(|digit| [digit, digit])
            .collect::<String>()
    };

    let full = match digits.len() {
        3 | 4 => doubled(digits),
        6 | 8 => digits.to_owned(),
        _ => return None,
    }
    .to_ascii_uppercase();

    Some(format!(
        "#{}",
        full.strip_suffix("FF")
            .filter(|_| full.len() == 8)
            .unwrap_or(&full)
    ))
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

    if let Some(digits) = lower.strip_prefix('#') {
        return from_hex(digits);
    }

    let function = |prefixes: &[&str]| {
        prefixes.iter().find_map(|prefix| {
            lower
                .strip_prefix(prefix)
                .and_then(|rest| rest.trim_start().strip_prefix('('))
                .and_then(|rest| rest.strip_suffix(')'))
        })
    };

    if let Some(inner) = function(&["rgba", "rgb"]) {
        return from_rgb(inner);
    }

    if let Some(inner) = function(&["hsla", "hsl"]) {
        return from_hsl(inner);
    }

    match lower.as_str() {
        "white" => Some("#FFFFFF".into()),
        "black" => Some("#000000".into()),
        "transparent" => Some("#00000000".into()),
        _ => None,
    }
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

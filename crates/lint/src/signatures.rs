use std::collections::{BTreeSet, HashMap, HashSet};

const MAX_ALIAS_DEPTH: usize = 8;
const CONTINUING: [char; 3] = ['|', ':', ','];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub kinds: Option<BTreeSet<&'static str>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub path: String,
    pub params: Vec<Param>,
    pub returns: Option<BTreeSet<&'static str>>,
}

#[derive(Default)]
struct Names {
    aliases: HashMap<String, String>,
    classes: HashSet<String>,
}

fn type_expression(text: &str) -> &str {
    let mut depth = 0usize;
    let mut last = ' ';

    for (index, character) in text.char_indices() {
        match character {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' | '}' | '>' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }

        if character.is_whitespace() && depth == 0 {
            let rest = text[index..].trim_start();
            let joins = CONTINUING.contains(&last)
                || rest.starts_with(CONTINUING)
                || rest.starts_with('(') && last == ')';

            if !joins {
                return &text[..index];
            }
        }

        if !character.is_whitespace() {
            last = character;
        }
    }

    text
}

fn top_level_alternatives(expression: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;

    for (index, character) in expression.char_indices() {
        match character {
            '(' | '{' | '<' | '[' => depth += 1,
            ')' | '}' | '>' | ']' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                parts.push(expression[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }

    parts.push(expression[start..].trim());
    parts
}

fn is_wrapped(expression: &str) -> bool {
    let mut depth = 0usize;

    for (index, character) in expression.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);

                if depth == 0 && index + 1 < expression.len() {
                    return false;
                }
            }
            _ => {}
        }
    }

    expression.starts_with('(') && expression.ends_with(')')
}

fn kinds_of(expression: &str, names: &Names, depth: usize) -> Option<BTreeSet<&'static str>> {
    let mut kinds = BTreeSet::new();

    for alternative in top_level_alternatives(expression) {
        let (alternative, nullable) = alternative
            .strip_suffix('?')
            .map_or((alternative, false), |stripped| (stripped, true));

        if nullable {
            kinds.insert("nil");
        }

        kinds.extend(kinds_of_one(alternative, names, depth)?);
    }

    Some(kinds)
}

fn pluto_kind(name: &str) -> &str {
    match name {
        "int" | "float" => "number",
        "bool" => "boolean",
        "void" => "nil",
        other => other,
    }
}

pub fn hint_kinds(hint: &str) -> Option<BTreeSet<&'static str>> {
    let (hint, optional) = hint
        .trim()
        .strip_prefix('?')
        .map_or((hint.trim(), false), |rest| (rest, true));
    let expression: Vec<&str> = hint
        .split('|')
        .map(|part| pluto_kind(part.trim()))
        .collect();
    let mut kinds = kinds_of(&expression.join("|"), &Names::default(), 0)?;

    if optional {
        kinds.insert("nil");
    }

    Some(kinds)
}

fn after_function_parameters(alternative: &str) -> Option<&str> {
    let parameters = alternative.strip_prefix("fun(")?;
    let mut depth = 1usize;

    for (index, character) in parameters.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;

                if depth == 0 {
                    return Some(&parameters[index + 1..]);
                }
            }
            _ => {}
        }
    }

    Some("")
}

fn kinds_of_one(alternative: &str, names: &Names, depth: usize) -> Option<BTreeSet<&'static str>> {
    let single = |kind: &'static str| Some(BTreeSet::from([kind]));

    if let Some(after) = after_function_parameters(alternative) {
        return single(if after.starts_with("[]") {
            "table"
        } else {
            "function"
        });
    }

    if alternative.ends_with("[]")
        || alternative.starts_with('{')
        || alternative.starts_with("table")
    {
        return single("table");
    }

    if alternative == "function" {
        return single("function");
    }

    if alternative.starts_with('"') || alternative.starts_with('\'') {
        return single("string");
    }

    if is_wrapped(alternative) {
        return kinds_of(&alternative[1..alternative.len() - 1], names, depth);
    }

    match alternative {
        "string" => single("string"),
        "integer" | "number" => single("number"),
        "boolean" | "true" | "false" => single("boolean"),
        "nil" => single("nil"),
        "thread" => single("thread"),
        _ => named(alternative, names, depth),
    }
}

fn named(name: &str, names: &Names, depth: usize) -> Option<BTreeSet<&'static str>> {
    if let Some(target) = names.aliases.get(name) {
        return (depth < MAX_ALIAS_DEPTH)
            .then(|| kinds_of(target, names, depth + 1))
            .flatten();
    }

    if names.classes.contains(name) {
        return Some(BTreeSet::from(["table"]));
    }

    None
}

fn collect_names(library: &str) -> Names {
    let mut names = Names::default();
    let mut open_alias: Option<String> = None;

    for line in library.lines() {
        if let Some(variant) = line.strip_prefix("---|") {
            if let Some(alias) = &open_alias {
                let variant = type_expression(variant.trim());
                let entry = names.aliases.entry(alias.clone()).or_default();

                if !entry.is_empty() {
                    entry.push('|');
                }

                entry.push_str(variant);
            }

            continue;
        }

        open_alias = None;

        if let Some(rest) = line.strip_prefix("---@alias ") {
            let mut parts = rest.trim().splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or_default().to_owned();
            let target = type_expression(parts.next().unwrap_or_default().trim()).to_owned();

            if target.is_empty() {
                open_alias = Some(name.clone());
            }

            names.aliases.insert(name, target);
        } else if let Some(rest) = line.strip_prefix("---@class ") {
            let name = rest.split([':', ' ']).next().unwrap_or_default();
            names.classes.insert(name.trim().to_owned());
        }
    }

    names
}

fn parsed_param(rest: &str, names: &Names) -> Option<Param> {
    let rest = rest.trim();
    let (name, after) = rest.split_once(char::is_whitespace)?;

    if name == "..." {
        return None;
    }

    let (name, optional) = name
        .strip_suffix('?')
        .map_or((name, false), |stripped| (stripped, true));
    let mut kinds = kinds_of(type_expression(after.trim()), names, 0);

    if optional && let Some(kinds) = &mut kinds {
        kinds.insert("nil");
    }

    Some(Param {
        name: name.to_owned(),
        kinds,
    })
}

fn function_path(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("function astral.")?;
    let (path, _) = rest.split_once('(')?;

    (!path.contains(':')).then_some(path)
}

fn in_call_order(line: &str, documented: &[Param]) -> Vec<Param> {
    let listed = line
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or("", |(listed, _)| listed);

    listed
        .split(',')
        .map(str::trim)
        .take_while(|name| !name.is_empty() && *name != "...")
        .map(|name| {
            documented
                .iter()
                .find(|param| param.name == name)
                .cloned()
                .unwrap_or_else(|| Param {
                    name: name.to_owned(),
                    kinds: None,
                })
        })
        .collect()
}

pub fn parse(library: &str) -> Vec<Signature> {
    let names = collect_names(library);
    let mut signatures = Vec::new();
    let mut params: Vec<Param> = Vec::new();
    let mut returns: Option<Option<BTreeSet<&'static str>>> = None;

    for line in library.lines() {
        if let Some(rest) = line.strip_prefix("---@param ") {
            params.extend(parsed_param(rest, &names));
            continue;
        }

        if let Some(rest) = line.strip_prefix("---@return ") {
            returns.get_or_insert_with(|| kinds_of(type_expression(rest.trim()), &names, 0));
            continue;
        }

        if line.starts_with("---") {
            continue;
        }

        if let Some(path) = function_path(line) {
            signatures.push(Signature {
                path: path.to_owned(),
                params: in_call_order(line, &params),
                returns: returns.take().flatten(),
            });
        }

        params.clear();
        returns = None;
    }

    signatures
}

use std::collections::BTreeMap;

use serde::Serialize;

use super::sdk::{Param, Sdk, signature_params};
use super::words::{humanize, last_segment, vocabulary};

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub title: String,
    pub description: String,
    pub lua: String,
    pub trigger: bool,
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

const LOGIC: [(&str, &str, &str); 9] = [
    (
        "Check",
        "Do some steps only when something is true.",
        "if true then\nend",
    ),
    (
        "Check, with otherwise",
        "Pick between two sets of steps.",
        "if true then\nelse\nend",
    ),
    (
        "Repeat for each",
        "Do some steps for every item in a list.",
        "for _, item in ipairs({}) do\nend",
    ),
    (
        "Repeat with a counter",
        "Do some steps a number of times.",
        "for count = 1, 3 do\nend",
    ),
    (
        "Repeat while",
        "Keep doing some steps while something is true.",
        "while false do\nend",
    ),
    (
        "Save a value",
        "Give a value a name so later steps can use it.",
        "local value = \"\"",
    ),
    ("Finish with", "Stop and hand back a result.", "return"),
    ("Stop repeating", "Leave the loop you are in.", "break"),
    (
        "Write to the log",
        "Show something in the Log panel.",
        "print(\"Hello\")",
    ),
];

fn is_fun(kind: &str) -> bool {
    kind.starts_with("fun(")
}

pub fn default_value(sdk: &Sdk, param: &Param) -> String {
    let kind = param.kind.trim_end_matches('?');

    if is_fun(kind) {
        let names: Vec<String> = signature_params(kind)
            .into_iter()
            .map(|param| param.name)
            .collect();
        return format!("fn({})\nend", names.join(", "));
    }

    if let Some(found) = sdk.enumeration(kind)
        && let Some(first) = found.members.first()
    {
        return format!("{}.{first}", found.path);
    }

    let first = kind.split('|').next().unwrap_or(kind).trim();
    let name = param.name.as_str();

    match first {
        "string" if name.contains("color") || name.contains("colour") => "\"#5865F2\"".into(),
        "string" => format!("\"{}\"", super::words::sentence(&humanize(name))),
        "astral.ColorLike" | "astral.Color" => "\"#5865F2\"".into(),
        "number" | "integer" if name.ends_with("_ms") => "1000".into(),
        "number" | "integer" => "0".into(),
        "boolean" => "true".into(),
        "astral.Snowflake" | "astral.UserId" => "astral.discord.me()".into(),
        _ if is_id(first) => "\"\"".into(),
        _ if first.starts_with('{') || first.ends_with("[]") || first.starts_with("table") => {
            "{}".into()
        }
        _ if sdk.class(first).is_some() => "{}".into(),
        _ => "nil".into(),
    }
}

fn is_id(kind: &str) -> bool {
    kind.strip_prefix("astral.")
        .is_some_and(|name| name.ends_with("Id"))
}

fn template(sdk: &Sdk, path: &str, params: &[Param]) -> String {
    let last_required = params
        .iter()
        .rposition(|param| !param.optional || is_fun(&param.kind))
        .map_or(0, |index| index + 1);
    let arguments: Vec<String> = params[..last_required]
        .iter()
        .map(|param| default_value(sdk, param))
        .collect();
    format!("{path}({})", arguments.join(", "))
}

pub fn palette() -> Vec<Group> {
    let vocabulary = vocabulary();
    let mut groups: BTreeMap<String, Vec<Item>> = BTreeMap::new();

    for function in vocabulary.sdk.functions.values() {
        let path = function.path.as_str();

        if !path.starts_with("astral.") || path.contains(':') || last_segment(path).starts_with('_')
        {
            continue;
        }

        let category = vocabulary.words.category(path);
        let trigger = function.params.iter().any(|param| is_fun(&param.kind));
        groups.entry(category).or_default().push(Item {
            title: vocabulary.words.title(path),
            description: function.doc.clone(),
            lua: template(&vocabulary.sdk, path, &function.params),
            trigger,
            custom: false,
        });
    }

    let mut ordered = vec![Group {
        name: "Logic".into(),
        items: LOGIC
            .iter()
            .map(|(title, description, lua)| Item {
                title: (*title).into(),
                description: (*description).into(),
                lua: (*lua).into(),
                trigger: false,
                custom: false,
            })
            .chain(std::iter::once(Item {
                title: "Lua code".into(),
                description: "Write a step in Lua when no block fits.".into(),
                lua: String::new(),
                trigger: false,
                custom: true,
            }))
            .collect(),
    }];
    let preferred = [
        "Screen", "Discord", "Messages", "Settings", "Events", "Commands", "Time", "Storage",
        "Data", "Network", "Media",
    ];

    for name in preferred {
        if let Some(mut items) = groups.remove(name) {
            items.sort_by(|left, right| left.title.cmp(&right.title));
            ordered.push(Group {
                name: name.into(),
                items,
            });
        }
    }

    for (name, mut items) in groups {
        items.sort_by(|left, right| left.title.cmp(&right.title));
        ordered.push(Group { name, items });
    }

    ordered
}

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::repo;

pub const COMMIT: &str = "860a27080be053cf05dc1a7f810eec5e0631ef43";
const REFERENCE: &str = "#/components/schemas/";
const BODIES: [&str; 4] = ["crates", "world", "discord", "bodies.json"];
const ANSWERS: [&str; 4] = ["crates", "world", "discord", "answers.json"];

const PLACES: [&str; 6] = [
    "/channels/",
    "/guilds/",
    "/invites/",
    "/stage-instances",
    "/users/@me",
    "/webhooks/",
];

const UNSAID: [&str; 6] = [
    "contentEncoding",
    "description",
    "discriminator",
    "title",
    "uniqueItems",
    "x-discord-union",
];

const METHODS: [&str; 5] = ["delete", "get", "patch", "post", "put"];
const JSON: &str = "application/json";

fn is_needed(path: &str) -> bool {
    PLACES.iter().any(|place| path.starts_with(place))
}

fn anonymous(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with('{') { "{}" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

fn trimmed(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, value)| !UNSAID.contains(&name.as_str()) || value.is_object())
            .map(|(name, value)| (name.clone(), trimmed(value)))
            .collect::<Map<_, _>>()
            .into(),
        Value::Array(items) => items.iter().map(trimmed).collect(),
        other => other.clone(),
    }
}

fn names_in(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            if let Some(name) = fields
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix(REFERENCE))
            {
                found.push(name.to_owned());
            }

            for field in fields.values() {
                names_in(field, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                names_in(item, found);
            }
        }
        _ => {}
    }
}

fn described(spec: &Value, routes: &Map<String, Value>) -> Value {
    let mut schemas = Map::new();
    let mut waiting = Vec::new();
    let mut seen = BTreeSet::new();
    names_in(&json!(routes), &mut waiting);

    while let Some(name) = waiting.pop() {
        if seen.insert(name.clone()) {
            let schema = trimmed(&spec["components"]["schemas"][&name]);
            names_in(&schema, &mut waiting);
            schemas.insert(name, schema);
        }
    }

    schemas.sort_keys();

    json!({
        "source": format!("https://github.com/discord/discord-api-spec/blob/{COMMIT}/specs/openapi.json"),
        "license": "MIT, Copyright (c) Discord Inc.",
        "routes": routes,
        "schemas": schemas,
    })
}

fn operations(spec: &Value) -> impl Iterator<Item = (String, &Value)> {
    spec["paths"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(path, _)| is_needed(path))
        .flat_map(|(path, operations)| {
            METHODS.iter().filter_map(move |method| {
                let operation = operations.get(*method)?;

                Some((
                    format!("{} {}", method.to_uppercase(), anonymous(path)),
                    operation,
                ))
            })
        })
}

pub fn bodies(spec: &Value) -> Value {
    let routes = operations(spec)
        .filter_map(|(route, operation)| {
            let schema = operation["requestBody"]["content"][JSON].get("schema")?;

            Some((route, trimmed(schema)))
        })
        .collect();

    described(spec, &routes)
}

pub fn answers(spec: &Value) -> Value {
    let routes = operations(spec)
        .map(|(route, operation)| {
            let answers: Map<String, Value> = operation["responses"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(status, _)| status.starts_with('2'))
                .map(|(status, answer)| {
                    (status.clone(), trimmed(&answer["content"][JSON]["schema"]))
                })
                .collect();

            (route, answers.into())
        })
        .collect();

    described(spec, &routes)
}

fn write(place: &[&str], description: &Value) -> Result<(), String> {
    let output = repo::path(place);

    if let Some(folder) = output.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }

    std::fs::write(&output, format!("{description}\n"))
        .map_err(|error| format!("{}: {error}", output.display()))?;
    println!("wrote {}", output.display());

    Ok(())
}

pub fn generate(arguments: &[String]) -> Result<(), String> {
    let [spec_path] = arguments else {
        return Err(format!(
            "usage: astral sdk discord-api <openapi.json of discord-api-spec at {COMMIT}>"
        ));
    };

    let text =
        std::fs::read_to_string(spec_path).map_err(|error| format!("{spec_path}: {error}"))?;
    let spec: Value =
        serde_json::from_str(&text).map_err(|error| format!("{spec_path}: {error}"))?;

    write(&BODIES, &bodies(&spec))?;
    write(&ANSWERS, &answers(&spec))
}

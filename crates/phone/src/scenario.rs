use std::fmt::Write as _;

use serde::Serialize;
use serde_json::{Value, json};

use crate::journal::{Cause, Control, Journal};

const PROBE: &str = "packages/e2e/plugins/probe";
const PROBE_ID: &str = "astral.e2e-probe";
const COMPOSER: &str = "composer";
const FIRST_SCREENS: [(&str, &str); 3] = [
    ("chat", "test-channel"),
    ("settings", "settings"),
    ("messages", "messages"),
];

fn quoted(text: &str) -> String {
    json!(text).to_string()
}

fn lua_text(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n");

    format!("'{escaped}'")
}

fn step(lines: &mut String, fields: &[(&str, String)]) {
    lines.push_str("\n[[steps]]\n");

    for (name, value) in fields {
        let _ = writeln!(lines, "{name} = {value}");
    }
}

fn touch(steps: &mut String, how: &'static str, Control { identifier, after }: &Control) {
    let mut fields = vec![(how, quoted(identifier))];

    if *after > 0 {
        fields.push(("after", after.to_string()));
    }

    step(steps, &fields);
}

fn without_nulls(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .filter(|(_, value)| !value.is_null())
            .map(|(name, value)| (name.clone(), without_nulls(value)))
            .collect(),
        Value::Array(items) => items.iter().map(without_nulls).collect(),
        other => other.clone(),
    }
}

fn inline(value: &Value) -> Option<String> {
    toml::Value::try_from(without_nulls(value))
        .ok()
        .map(|value| value.to_string())
}

#[derive(Serialize)]
pub struct Written {
    pub text: String,
    pub missed: Vec<String>,
}

pub fn write_scenario(journal: &Journal, name: &str, folder: &str, from: u64, to: u64) -> Written {
    let mut steps = String::new();
    let mut missed = Vec::new();
    let mut types = false;
    let mut field = String::new();

    for moment in journal
        .moments()
        .filter(|moment| moment.id > from && moment.id <= to)
    {
        match &moment.cause {
            Cause::Tap {
                control: Some(control),
                ..
            }
            | Cause::Back {
                control: Some(control),
            } => touch(&mut steps, "press", control),
            Cause::Type { label, text } if label == COMPOSER => {
                types = true;
                step(
                    &mut steps,
                    &[
                        (
                            "eval",
                            quoted(&format!("return tostring(insert({}))", lua_text(text))),
                        ),
                        ("plugin", quoted(PROBE_ID)),
                        ("expect", quoted("true")),
                    ],
                );
            }
            Cause::Open { route } => {
                if let Some((_, target)) = FIRST_SCREENS.iter().find(|(known, _)| known == route) {
                    step(&mut steps, &[("open", quoted(target))]);
                } else {
                    missed.push(format!("open {route}"));
                }
            }
            Cause::Hold {
                control: Some(control),
                ..
            } => touch(&mut steps, "hold", control),
            Cause::Tap { label, .. } if !label.is_empty() => {
                step(&mut steps, &[("touch", quoted(label))]);
            }
            Cause::Hold { label, .. } if !label.is_empty() => {
                step(&mut steps, &[("hold", quoted(&format!("text:{label}")))]);
            }
            Cause::Type { label, text } if !label.is_empty() => {
                field.clone_from(label);
                step(
                    &mut steps,
                    &[("type", quoted(text)), ("into", quoted(&field))],
                );
            }
            Cause::Submit if !field.is_empty() => {
                step(&mut steps, &[("submit", quoted(&field))]);
            }
            Cause::Slide { label, value } if !label.is_empty() => step(
                &mut steps,
                &[("slide", quoted(label)), ("to", format!("{value:?}"))],
            ),
            Cause::Back { control: None } => step(&mut steps, &[("back", "true".to_owned())]),
            Cause::Gateway { event, data } => step(
                &mut steps,
                &[
                    ("receive", quoted(event)),
                    ("data", quoted(&data.to_string())),
                ],
            ),
            Cause::Person { command, .. } if command.is_object() => {
                if let Some(command) = inline(command) {
                    step(&mut steps, &[("person", command)]);
                }
            }
            Cause::Tap { .. } => missed.push("tap something without a name".to_owned()),
            Cause::Hold { .. } => missed.push("hold something without a name".to_owned()),
            Cause::Type { .. } => missed.push("type into a field without a name".to_owned()),
            Cause::Slide { .. } => missed.push("move a slider without a name".to_owned()),
            Cause::Submit => missed.push("press Return".to_owned()),
            Cause::Reply => missed.push("swipe to reply".to_owned()),
            Cause::Dismiss => missed.push("close a sheet".to_owned()),
            Cause::Condition { name } => missed.push(name.clone()),
            Cause::Person { name, deed, .. } => missed.push(format!("{deed} by {name}")),
            _ => continue,
        }

        if let Some(identifier) = journal.new_identifier(moment.id) {
            step(&mut steps, &[("wait", quoted(&format!("id:{identifier}")))]);
        }
    }

    let mut text = format!("name = {}\n", quoted(name));

    if types {
        step(&mut text, &[("push", quoted(PROBE))]);
    }

    if !folder.is_empty() {
        step(&mut text, &[("push", quoted(folder))]);
    }

    let opened = journal
        .first_route()
        .and_then(|route| FIRST_SCREENS.iter().find(|(known, _)| *known == route));

    if let Some((_, target)) = opened {
        step(&mut text, &[("open", quoted(target))]);
    }

    text.push_str(&steps);

    Written { text, missed }
}

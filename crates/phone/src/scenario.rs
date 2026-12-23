use std::fmt::Write as _;

use serde::Serialize;
use serde_json::json;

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

fn press(steps: &mut String, Control { identifier, after }: &Control) {
    let mut fields = vec![("press", quoted(identifier))];

    if *after > 0 {
        fields.push(("after", after.to_string()));
    }

    step(steps, &fields);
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
            } => press(&mut steps, control),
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
            Cause::Tap { label, .. } => missed.push(format!("tap {label}")),
            Cause::Hold { label, .. } => {
                missed.push(format!("hold {label}"));
            }
            Cause::Type { label, .. } => {
                missed.push(format!("type into {label}"));
            }
            Cause::Slide { label, .. } => {
                missed.push(format!("slide {label}"));
            }
            Cause::Back { control: None } => missed.push("go back".to_owned()),
            Cause::Gateway { event, .. } => missed.push(format!("receive {event}")),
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

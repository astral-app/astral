use std::fmt::Write as _;

use serde::Serialize;
use serde_json::{Value, json};

use crate::journal::{Cause, Control, Journal};
use crate::web_answers::WebReply;

const PROBE: &str = "packages/e2e/plugins/probe";
const PROBE_ID: &str = "astral.e2e-probe";
const COMPOSER: &str = "composer";
const TYPES_BEFORE: &str = "return tostring(insert(";
const TYPES_AFTER: &str = "))";
const LONGEST_GAP_MS: f64 = 3000.0;
const LARGEST_ANSWER: usize = 16 << 10;
const SECOND_MS: f64 = 1000.0;
const FIRST_AFTER: f64 = 0.5;
const HUNDREDTHS: f64 = 100.0;

pub(crate) const FIRST_SCREENS: [(&str, &str); 3] = [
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

/// The text a recorded step types into the composer, when `code` is such a step.
pub(crate) fn typed(code: &str) -> Option<String> {
    let escaped = code
        .strip_prefix(TYPES_BEFORE)?
        .strip_suffix(TYPES_AFTER)?
        .strip_prefix('\'')?
        .strip_suffix('\'')?;
    let mut text = String::new();
    let mut letters = escaped.chars();

    while let Some(letter) = letters.next() {
        text.push(match letter {
            '\\' => match letters.next()? {
                'n' => '\n',
                other => other,
            },
            other => other,
        });
    }

    Some(text)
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

/// A web answer an addon got while something was recorded.
#[derive(Clone, Debug)]
pub struct Heard {
    pub reply: WebReply,
    pub at_ms: f64,
}

/// Time as a recording keeps it: long pauses between two things are cut short.
struct Elapsed {
    last_ms: Option<f64>,
    seconds: f64,
}

impl Elapsed {
    fn until(&mut self, at_ms: f64) -> f64 {
        let gap = at_ms - self.last_ms.replace(at_ms).unwrap_or(at_ms);
        self.seconds += gap.clamp(0.0, LONGEST_GAP_MS) / SECOND_MS;

        (self.seconds * HUNDREDTHS).round() / HUNDREDTHS
    }
}

fn place(steps: &mut String, seconds: f64) {
    let _ = writeln!(steps, "at = {seconds:?}");
}

fn answer(steps: &mut String, missed: &mut Vec<String>, heard: &Heard, seconds: f64) {
    let WebReply { url, status, body } = &heard.reply;

    if body.len() > LARGEST_ANSWER {
        missed.push(format!("the long answer of {url}"));
        return;
    }

    step(
        steps,
        &[
            ("answer", quoted(url)),
            ("status", status.to_string()),
            ("body", quoted(body)),
        ],
    );
    place(steps, seconds);
}

#[derive(Serialize)]
pub struct Written {
    pub text: String,
    pub missed: Vec<String>,
}

/// Writes what happened as a scenario, with the web answers in `heard` at the time they came.
pub fn write_scenario(
    journal: &Journal,
    heard: &[Heard],
    name: &str,
    folder: &str,
    from: u64,
    to: u64,
) -> Written {
    let mut steps = String::new();
    let mut missed = Vec::new();
    let mut types = false;
    let mut field = String::new();

    let mut elapsed = Elapsed {
        last_ms: None,
        seconds: FIRST_AFTER,
    };

    let mut moments = journal
        .moments()
        .filter(|moment| moment.id > from && moment.id <= to)
        .peekable();
    let began_ms = moments.peek().and_then(|moment| moment.at_ms);
    let mut heard = heard
        .iter()
        .filter(|heard| began_ms.is_some_and(|began| heard.at_ms >= began))
        .peekable();

    for moment in moments {
        let at_ms = moment.at_ms.or(elapsed.last_ms).unwrap_or_default();

        while let Some(heard) = heard.next_if(|heard| heard.at_ms < at_ms) {
            let seconds = elapsed.until(heard.at_ms);
            answer(&mut steps, &mut missed, heard, seconds);
        }

        let written = steps.len();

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
                            quoted(&format!("{TYPES_BEFORE}{}{TYPES_AFTER}", lua_text(text))),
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

        if steps.len() > written {
            place(&mut steps, elapsed.until(at_ms));
        }

        if let Some(identifier) = journal.new_identifier(moment.id) {
            step(&mut steps, &[("wait", quoted(&format!("id:{identifier}")))]);
        }
    }

    for heard in heard {
        let seconds = elapsed.until(heard.at_ms);
        answer(&mut steps, &mut missed, heard, seconds);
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

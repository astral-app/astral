//! Makes up what servers answer: first an empty object, then the fields an addon was seen looking for.

use std::collections::BTreeSet;

use astral_core::lua::missing_fields::{Field, Missing, step};
use serde_json::{Map, Value, json};

use super::Deed;
use crate::web::WebAnswer;

const PAGE: &str = "<!DOCTYPE html><html><body>Sign in to continue</body></html>";
const CUT_OFF: &str = "{\"data\":";
const OK: u16 = 200;
const NOT_FOUND: u16 = 404;
const TOO_MANY: u16 = 429;
const BROKEN: u16 = 500;
const UNREACHABLE: u16 = 0;
const KINDS: [&str; 4] = ["string", "number", "boolean", "table"];

pub fn answers(url: &str) -> Vec<Deed> {
    [
        (OK, json!({})),
        (OK, json!([{}])),
        (OK, json!(PAGE)),
        (OK, json!(CUT_OFF)),
        (OK, json!("")),
        (NOT_FOUND, json!({})),
        (TOO_MANY, json!({})),
        (BROKEN, json!(PAGE)),
        (UNREACHABLE, json!("")),
    ]
    .into_iter()
    .map(|(status, body)| {
        Deed::Answer(WebAnswer {
            url: url.to_owned(),
            status,
            body,
        })
    })
    .collect()
}

/// An address without the numbers in it, which often name one message or person.
pub fn kind_of(url: &str) -> String {
    url.chars()
        .filter(|character| !character.is_ascii_digit())
        .collect()
}

/// What makes a missing field the same as one seen before.
pub fn name_of(url: &str, missing: &Missing) -> String {
    let field = match &missing.field {
        Field::Position(_) => "#",
        Field::Name(name) => name,
    };

    format!("{} {} {field}", kind_of(url), kind_of(&missing.around))
}

fn guesses() -> [Value; 6] {
    [
        json!([{}]),
        json!({}),
        json!("1"),
        json!(1),
        json!(true),
        json!(["1"]),
    ]
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn with_field(body: &Value, missing: &Missing, guess: Value) -> Option<Value> {
    let mut body = body.clone();
    let around = body.pointer_mut(&missing.around)?;

    match &missing.field {
        Field::Name(name) if around.is_object() || is_empty(around) => {
            if !around.is_object() {
                *around = Value::Object(Map::new());
            }

            around.as_object_mut()?.insert(name.clone(), guess);
        }
        Field::Position(position) if around.is_array() || is_empty(around) => {
            if !around.is_array() {
                *around = Value::Array(Vec::new());
            }

            let items = around.as_array_mut()?;

            if i64::try_from(items.len() + 1) != Ok(*position) {
                return None;
            }

            items.push(guess);
        }
        _ => return None,
    }

    Some(body)
}

fn with_body(deeds: &[Deed], place: usize, body: Value) -> Vec<Deed> {
    let mut changed = deeds.to_vec();

    if let Deed::Answer(answer) = &mut changed[place] {
        answer.body = body;
    }

    changed
}

/// `deeds` with the missing field of the answer from `url` filled in with something of every likely kind.
pub fn grown(deeds: &[Deed], url: &str, missing: &Missing) -> Vec<Vec<Deed>> {
    let answer = deeds.iter().enumerate().rev().find_map(|(place, deed)| {
        let Deed::Answer(answer) = deed else {
            return None;
        };

        (answer.url == url).then_some((place, &answer.body))
    });

    let Some((place, body)) = answer else {
        return Vec::new();
    };

    guesses()
        .into_iter()
        .filter_map(|guess| Some(with_body(deeds, place, with_field(body, missing, guess)?)))
        .collect()
}

fn kind_name(value: &Value) -> Option<&'static str> {
    match value {
        Value::String(_) => Some(KINDS[0]),
        Value::Number(_) => Some(KINDS[1]),
        Value::Bool(_) => Some(KINDS[2]),
        Value::Array(_) | Value::Object(_) => Some(KINDS[3]),
        Value::Null => None,
    }
}

/// The kinds of values an error message complains about.
fn blamed(message: &str) -> BTreeSet<&'static str> {
    let mut quoted = false;
    let said: String = message
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|character| {
            if matches!(character, '\'' | '"') {
                quoted = !quoted;
            }

            !quoted
        })
        .collect();

    let named = |text: &str| {
        KINDS
            .into_iter()
            .filter(|kind| text.contains(kind))
            .collect()
    };

    if let Some((_, given)) = said.rsplit_once("got ") {
        named(given)
    } else if said.contains("(method ") {
        KINDS.into_iter().collect()
    } else if said.contains("attempt to") {
        named(&said)
    } else if said.contains("must be") {
        KINDS.into_iter().collect()
    } else {
        BTreeSet::new()
    }
}

fn places(value: &Value, place: &str, found: &mut Vec<String>) {
    let inside: Vec<(String, &Value)> = match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| (step(name), value))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(position, value)| (position.to_string(), value))
            .collect(),
        _ => Vec::new(),
    };

    for (name, value) in inside {
        let place = format!("{place}/{name}");
        places(value, &place, found);
        found.push(place);
    }
}

/// `deeds` with one guessed field at a time given another kind of value, for every field whose kind the error
/// in `message` complains about. When one of these does not fail, the failure only shows a wrong guess.
pub fn other_kinds(deeds: &[Deed], message: &str) -> Vec<Vec<Deed>> {
    let blamed = blamed(message);
    let mut found = Vec::new();

    for (at, deed) in deeds.iter().enumerate() {
        let Deed::Answer(answer) = deed else {
            continue;
        };

        let mut fields = Vec::new();
        places(&answer.body, "", &mut fields);

        for field in fields {
            let kind = answer.body.pointer(&field).and_then(kind_name);

            if !kind.is_some_and(|kind| blamed.contains(kind)) {
                continue;
            }

            for guess in guesses() {
                let mut body = answer.body.clone();

                if let Some(value) = body.pointer_mut(&field)
                    && kind_name(&guess) != kind
                {
                    *value = guess;
                    found.push(with_body(deeds, at, body));
                }
            }
        }
    }

    found
}

/// The answer with one field less, for every field.
pub fn without_fields(answer: &WebAnswer) -> Vec<Deed> {
    let mut fields = Vec::new();
    places(&answer.body, "", &mut fields);

    fields
        .iter()
        .rev()
        .filter_map(|field| {
            let mut answer = answer.clone();
            let (around, name) = field.rsplit_once('/')?;

            match answer.body.pointer_mut(around)? {
                Value::Object(fields) => {
                    fields.remove(&name.replace("~1", "/").replace("~0", "~"))?;
                }
                Value::Array(items) => {
                    items.remove(name.parse().ok()?);
                }
                _ => return None,
            }

            Some(Deed::Answer(answer))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_blames_the_kind_it_got() {
        let blames = |message: &str| blamed(message).into_iter().collect::<Vec<_>>();

        assert_eq!(
            blames("main:3: attempt to index a number value (field 'string')"),
            ["number"]
        );
        assert_eq!(
            blames("main:3: bad argument #1 to 'gsub' (string expected, got table)"),
            ["table"]
        );
        assert!(blames("main:3: attempt to index a nil value (field 'name')").is_empty());
        assert!(blames("main:3: no number for you").is_empty());
        assert!(blames("main:3: attempt to call a nil value (method 'match')").contains(&"table"));
    }

    #[test]
    fn a_position_in_an_empty_object_makes_it_a_list() {
        let missing = Missing {
            text: 0,
            around: "/items".to_owned(),
            field: Field::Position(1),
        };

        assert_eq!(
            with_field(&json!({ "items": {} }), &missing, json!("1")),
            Some(json!({ "items": ["1"] }))
        );
    }
}

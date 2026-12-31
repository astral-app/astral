use astral_core::lua::branches::{BranchKind, Operand};
use astral_core::lua::missing_fields::step;
use astral_world::Dice;
use serde_json::{Value, json};

use super::answers::without_fields;
use super::seeds::optional;
use super::{Attempt, Deed, Setting};
use crate::web::WebAnswer;

const LONGEST_TEXT: usize = 4001;
const SHORTEST_PART: usize = 3;
const FILLER: &str = "x";
const MOST_DEEDS: usize = 8;

const NASTY: [&str; 10] = [
    "",
    " ",
    "%",
    "[",
    "%d(",
    "a\nb",
    "<@1300000000020000103>",
    "https://example.com/a?b=c",
    "e\u{301}👩‍👩‍👧",
    "/",
];

const WAYS: usize = 8;
const KEPT_SEEDS: u64 = 500;
const STATUSES: core::ops::RangeInclusive<u16> = 100..=599;

fn leaves(value: &Value, path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                leaves(value, &format!("{path}/{}", step(key)), found);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                leaves(value, &format!("{path}/{index}"), found);
            }
        }
        Value::String(_) | Value::Number(_) => found.push(path.to_owned()),
        Value::Null | Value::Bool(_) => {}
    }
}

fn unescaped(pattern: &str) -> String {
    let mut characters = pattern.trim_matches(['^', '$']).chars();
    let mut plain = String::new();

    while let Some(character) = characters.next() {
        match character {
            '%' => match characters.next() {
                Some('d') => plain.push('1'),
                Some('a' | 'w' | 'l') => plain.push('a'),
                Some('u') => plain.push('A'),
                Some('s') => plain.push(' '),
                Some(other) => plain.push(other),
                None => {}
            },
            '+' | '*' | '(' | ')' | '[' | ']' | '-' | '?' => {}
            '.' => plain.push('a'),
            other => plain.push(other),
        }
    }

    plain
}

fn resized(text: &str, length: usize) -> String {
    let mut sized: String = text.chars().take(length).collect();

    while sized.len() < length {
        sized.push_str(FILLER);
    }

    sized
}

fn around(number: f64) -> Vec<f64> {
    vec![number, number + 1.0, number - 1.0]
}

fn lengths(number: f64) -> impl Iterator<Item = usize> {
    around(number)
        .into_iter()
        .filter(|length| *length >= 0.0 && *length <= LONGEST_TEXT as f64)
        .map(|length| length as usize)
}

fn text_swaps(leaf: &str, from: &Operand, to: &Operand, kind: BranchKind) -> Vec<Value> {
    match (from, to) {
        (Operand::Text(from), Operand::Text(to)) => {
            let same = leaf == from || leaf.to_lowercase() == *from;

            if same && kind == BranchKind::Search {
                let plain = unescaped(to);

                return [
                    to.clone(),
                    plain.clone(),
                    format!("{leaf} {to}"),
                    format!("{plain} {leaf}"),
                    format!("{leaf} {plain}"),
                ]
                .into_iter()
                .map(Value::from)
                .collect();
            }

            if same {
                return vec![json!(to)];
            }

            if from.len() >= SHORTEST_PART && leaf.contains(from.as_str()) {
                return vec![json!(leaf.replace(from.as_str(), to))];
            }

            Vec::new()
        }
        (Operand::Number(from), Operand::Number(to)) => {
            let length = *from;

            if leaf.len() as f64 == length || leaf.chars().count() as f64 == length {
                lengths(*to)
                    .map(|length| json!(resized(leaf, length)))
                    .collect()
            } else if leaf.parse() == Ok(*from) {
                around(*to)
                    .into_iter()
                    .map(|number| json!(number.to_string()))
                    .collect()
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

fn whole(number: f64) -> Value {
    if number.fract() == 0.0 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

fn swaps(leaf: &Value, from: &Operand, to: &Operand, kind: BranchKind) -> Vec<Value> {
    match leaf {
        Value::String(text) => text_swaps(text, from, to, kind),
        Value::Number(number) => match (from, to) {
            (Operand::Number(from), Operand::Number(to)) if number.as_f64() == Some(*from) => {
                around(*to).into_iter().map(whole).collect()
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// `deeds` with every value equal to one side of a comparison replaced by the other side.
pub fn substitutions(
    deeds: &[Deed],
    left: &Operand,
    right: &Operand,
    kind: BranchKind,
) -> Vec<Vec<Deed>> {
    let mut found = Vec::new();

    for (place, deed) in deeds.iter().enumerate() {
        let mut with = |deed: Deed| {
            let mut changed = deeds.to_vec();
            changed[place] = deed;
            found.push(changed);
        };

        for (from, to) in [(left, right), (right, left)] {
            match deed {
                Deed::Gateway { event } => {
                    let mut paths = Vec::new();
                    leaves(&event["d"], "/d", &mut paths);

                    for path in paths {
                        let Some(leaf) = event.pointer(&path) else {
                            continue;
                        };

                        for swapped in swaps(leaf, from, to, kind) {
                            let mut event = event.clone();

                            if let Some(leaf) = event.pointer_mut(&path) {
                                *leaf = swapped;
                            }

                            with(Deed::Gateway { event });
                        }
                    }
                }
                Deed::Sent { op, data } => {
                    let mut paths = Vec::new();
                    leaves(data, "", &mut paths);

                    for path in paths {
                        let Some(leaf) = data.pointer(&path) else {
                            continue;
                        };

                        for swapped in swaps(leaf, from, to, kind) {
                            let mut data = data.clone();

                            if let Some(leaf) = data.pointer_mut(&path) {
                                *leaf = swapped;
                            }

                            with(Deed::Sent { op: *op, data });
                        }
                    }
                }
                Deed::Answer(answer) => {
                    for answer in answer_swaps(answer, from, to, kind) {
                        with(Deed::Answer(answer));
                    }
                }
                Deed::Shown { id, element } => {
                    for swapped in text_swaps(id, from, to, kind) {
                        with(Deed::Shown {
                            id: swapped.as_str().unwrap_or_default().to_owned(),
                            element: element.clone(),
                        });
                    }
                }
                Deed::Say { text } => {
                    for swapped in text_swaps(text, from, to, kind) {
                        with(Deed::Say {
                            text: swapped.as_str().unwrap_or_default().to_owned(),
                        });
                    }
                }
                Deed::Link { url } => {
                    for swapped in text_swaps(url, from, to, kind) {
                        with(Deed::Link {
                            url: swapped.as_str().unwrap_or_default().to_owned(),
                        });
                    }
                }
                Deed::Setting { key, value, free } if *free => {
                    for swapped in swaps(value, from, to, kind) {
                        with(Deed::Setting {
                            key: key.clone(),
                            value: swapped,
                            free: true,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    found
}

/// The same answer with one side of a comparison replaced by the other, in its status or its body.
fn answer_swaps(
    answer: &WebAnswer,
    from: &Operand,
    to: &Operand,
    kind: BranchKind,
) -> Vec<WebAnswer> {
    let statuses = swaps(&json!(answer.status), from, to, kind)
        .into_iter()
        .filter_map(|status| u16::try_from(status.as_u64()?).ok())
        .filter(|status| STATUSES.contains(status))
        .map(|status| WebAnswer {
            status,
            ..answer.clone()
        });
    let mut found: Vec<WebAnswer> = statuses.collect();
    let mut paths = Vec::new();
    leaves(&answer.body, "", &mut paths);

    for path in paths {
        let Some(leaf) = answer.body.pointer(&path) else {
            continue;
        };

        for swapped in swaps(leaf, from, to, kind) {
            let mut answer = answer.clone();

            if let Some(leaf) = answer.body.pointer_mut(&path) {
                *leaf = swapped;
            }

            found.push(answer);
        }
    }

    found
}

pub struct Material<'a> {
    pub events: &'a [Value],
    pub settings: &'a [Setting],
    pub entries: &'a [Attempt],
}

fn random_deed(dice: &mut Dice, material: &Material) -> Option<Deed> {
    match dice.index(4) {
        0 if !material.settings.is_empty() => dice.pick(material.settings)?.deed(dice),
        1 => Some(Deed::Timer { nth: dice.index(4) }),
        2 => Some(Deed::Restart),
        _ => Some(Deed::Gateway {
            event: dice.pick(material.events)?.clone(),
        }),
    }
}

fn thinned(dice: &mut Dice, event: &mut Value) {
    let optional = optional(event["t"].as_str().unwrap_or_default());
    let drop_it = dice.chance(500);

    let paths = if drop_it {
        optional.absent
    } else {
        optional.null
    };

    let Some(path) = dice.pick(paths) else {
        return;
    };

    let (parent, field) = path.rsplit_once('/').unwrap_or_default();

    let Some(object) = event["d"]
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
    else {
        return;
    };

    if drop_it {
        object.remove(field);
    } else if object.contains_key(field) {
        object.insert(field.to_owned(), Value::Null);
    }
}

fn reworded(dice: &mut Dice, deed: &mut Deed) {
    let text = (*dice.pick(&NASTY).unwrap_or(&FILLER)).to_owned();

    match deed {
        Deed::Gateway { event } if event["d"]["content"].is_string() => {
            event["d"]["content"] = Value::String(text);
        }
        Deed::Say { text: said } => *said = text,
        _ => {}
    }
}

/// A random variation of something that reached new code before.
pub fn mutated(dice: &mut Dice, material: &Material) -> Attempt {
    let fresh = dice.roll() as u32;
    let (known, mut deeds) = dice
        .pick(material.entries)
        .map_or((fresh, Vec::new()), |entry| {
            (entry.seed, entry.deeds.clone())
        });

    let seed = if dice.chance(KEPT_SEEDS) {
        known
    } else {
        fresh
    };

    for _ in 0..=dice.index(3) {
        let place = dice.index(deeds.len() + 1);
        let at = dice.index(deeds.len());

        match dice.index(WAYS) {
            0..=2 => {
                if let Some(deed) = random_deed(dice, material) {
                    deeds.insert(place, deed);
                }
            }
            3 if !deeds.is_empty() => deeds.insert(place, deeds[at].clone()),
            4 if deeds.len() > 1 => {
                deeds.remove(at);
            }
            5 => {
                if let Some(other) = dice.pick(material.entries) {
                    deeds.extend(other.deeds.iter().cloned());
                }
            }
            6 if !deeds.is_empty() => reworded(dice, &mut deeds[at]),
            _ => match deeds.get_mut(at) {
                Some(Deed::Gateway { event }) => thinned(dice, event),
                Some(Deed::Answer(answer)) => {
                    if let Some(fewer) = dice.pick(&without_fields(answer)) {
                        deeds[at] = fewer.clone();
                    }
                }
                _ => {}
            },
        }
    }

    deeds.truncate(MOST_DEEDS);

    Attempt { seed, deeds }
}

/// Smaller variations of one deed, the smallest first.
pub fn simpler(deed: &Deed) -> Vec<Deed> {
    let halves = |text: &str| -> Vec<String> {
        let characters: Vec<char> = text.chars().collect();
        let middle = characters.len() / 2;

        [
            &characters[..0],
            &characters[..middle],
            &characters[middle..],
        ]
        .into_iter()
        .map(|part| part.iter().collect::<String>())
        .filter(|part| part.len() < text.len())
        .collect()
    };

    match deed {
        Deed::Say { text } => halves(text)
            .into_iter()
            .map(|text| Deed::Say { text })
            .collect(),
        Deed::Gateway { event } => event["d"]["content"]
            .as_str()
            .map(halves)
            .unwrap_or_default()
            .into_iter()
            .map(|text| {
                let mut event = event.clone();
                event["d"]["content"] = json!(text);
                Deed::Gateway { event }
            })
            .collect(),
        Deed::Answer(answer) => without_fields(answer),
        _ => Vec::new(),
    }
}

//! A recorded test as blocks on a timeline. Every edit changes the scenario file's text where the
//! block stands and nothing else.

mod play;
mod steps;

pub use play::{Outcome, Playing, Progress};
pub use steps::{Act, replies};

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

const HEADER: &str = "[[steps]]";
const AT: &str = "at";
const PAUSE: &str = "pause";
const LONGEST_PAUSE: f64 = 60.0;
const HUNDREDTHS: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    Taps,
    People,
    Network,
    Time,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Block {
    pub track: Track,
    /// What it does, such as `press`.
    pub kind: String,
    /// What it does it to.
    pub label: String,
    /// When it starts, in seconds.
    pub at: f64,
    pub seconds: f64,
    /// Whether it has a time of its own. Otherwise it follows the block before it.
    pub placed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Timeline {
    pub name: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Edit {
    /// `later` takes everything after the block along.
    Move {
        block: usize,
        at: f64,
        later: bool,
    },
    Stretch {
        block: usize,
        seconds: f64,
    },
    Copy {
        block: usize,
        at: f64,
    },
    Remove {
        block: usize,
    },
}

struct Parts<'a> {
    head: &'a str,
    steps: Vec<&'a str>,
}

fn split(text: &str) -> Parts<'_> {
    let mut starts = Vec::new();
    let mut offset = 0;
    let mut quoted = None;

    for line in text.split_inclusive('\n') {
        if quoted.is_none() && line.trim() == HEADER {
            starts.push(offset);
        }

        for quotes in ["\"\"\"", "'''"] {
            if line.matches(quotes).count() % 2 == 1 {
                quoted = match quoted {
                    None => Some(quotes),
                    Some(open) if open == quotes => None,
                    open => open,
                };
            }
        }

        offset += line.len();
    }

    let ends = starts.iter().skip(1).copied().chain([text.len()]);

    Parts {
        head: &text[..starts.first().copied().unwrap_or(text.len())],
        steps: starts
            .iter()
            .zip(ends)
            .map(|(start, end)| &text[*start..end])
            .collect(),
    }
}

fn fields(step: &str) -> Result<Table, String> {
    step.trim_start()
        .strip_prefix(HEADER)
        .unwrap_or(step)
        .parse()
        .map_err(|error: toml::de::Error| error.message().to_owned())
}

fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Float(number) => Some(*number),
        #[expect(clippy::cast_precision_loss, reason = "a test lasts seconds")]
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

fn rounded(seconds: f64) -> f64 {
    (seconds.max(0.0) * HUNDREDTHS).round() / HUNDREDTHS
}

fn written(name: &str, seconds: f64) -> String {
    format!("{name} = {:?}", rounded(seconds))
}

/// The step with `name` set, on its own line: replaced where it stands, or added as the last field.
fn with_number(step: &str, name: &str, seconds: f64) -> String {
    let line = written(name, seconds);

    let is_field = |text: &str| {
        text.split_once('=')
            .is_some_and(|(field, _)| field.trim() == name)
    };

    let mut replaced = false;
    let mut lines: Vec<&str> = step.split('\n').collect();

    for text in &mut lines {
        if !replaced && is_field(text) {
            *text = &line;
            replaced = true;
        }
    }

    if !replaced {
        let last = lines
            .iter()
            .rposition(|text| !text.trim().is_empty())
            .unwrap_or_default();
        lines.insert(last + 1, &line);
    }

    lines.join("\n")
}

fn blocks(steps: &[Table]) -> Vec<Block> {
    let mut ends = 0.0;

    steps
        .iter()
        .map(|fields| {
            let placed = number(fields.get(AT));
            let at = placed.unwrap_or(ends);
            let seconds = number(fields.get(PAUSE)).unwrap_or_default();
            ends = at + seconds;
            let (track, kind, label) = steps::described(fields);

            Block {
                track,
                kind,
                label,
                at,
                seconds,
                placed: placed.is_some(),
            }
        })
        .collect()
}

/// The order blocks play in: by time, and as written where times are equal.
fn order(blocks: &[Block]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|left, right| blocks[*left].at.total_cmp(&blocks[*right].at));

    order
}

fn tables(parts: &Parts) -> Result<Vec<Table>, String> {
    parts
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| fields(step).map_err(|error| format!("step {}: {error}", index + 1)))
        .collect()
}

pub fn read(text: &str) -> Result<Timeline, String> {
    let parts = split(text);
    let head: Table = parts
        .head
        .parse()
        .map_err(|error: toml::de::Error| error.message().to_owned())?;

    Ok(Timeline {
        name: head
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        blocks: blocks(&tables(&parts)?),
    })
}

/// When each step of a scenario starts, and the order to take them in.
pub fn plan(text: &str) -> Result<Vec<(usize, f64)>, String> {
    let blocks = read(text)?.blocks;

    Ok(order(&blocks)
        .into_iter()
        .map(|index| (index, blocks[index].at))
        .collect())
}

/// `text` with one block moved, stretched, copied or taken out.
pub fn edited(text: &str, edit: &Edit) -> Result<String, String> {
    let parts = split(text);
    let known = blocks(&tables(&parts)?);
    let (Edit::Move { block, .. }
    | Edit::Stretch { block, .. }
    | Edit::Copy { block, .. }
    | Edit::Remove { block }) = *edit;
    let chosen = known
        .get(block)
        .ok_or_else(|| format!("there is no block {block}"))?;

    let mut steps: Vec<String> = parts.steps.iter().map(|step| (*step).to_owned()).collect();

    match *edit {
        Edit::Move { at, later, .. } => {
            let by = rounded(at) - chosen.at;

            for (index, step) in steps.iter_mut().enumerate() {
                let other = &known[index];
                let follows = later && other.placed && other.at > chosen.at;

                if index == block || follows {
                    *step = with_number(step, AT, other.at + by);
                }
            }
        }
        Edit::Stretch { seconds, .. } if chosen.kind == PAUSE => {
            steps[block] = with_number(&steps[block], PAUSE, seconds.min(LONGEST_PAUSE));
        }
        Edit::Stretch { .. } => return Err("only a pause has a length".to_owned()),
        Edit::Copy { at, .. } => {
            let copied = with_number(&steps[block], AT, at);
            let last = steps.last_mut().expect("the chosen block");

            if !last.ends_with("\n\n") {
                last.push_str(if last.ends_with('\n') { "\n" } else { "\n\n" });
            }

            steps.push(format!("{}\n", copied.trim_end()));
        }
        Edit::Remove { .. } => {
            steps.remove(block);

            if block == steps.len()
                && let Some(last) = steps.last_mut()
            {
                *last = format!("{}\n", last.trim_end());
            }
        }
    }

    Ok(format!("{}{}", parts.head, steps.concat()))
}

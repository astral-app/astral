//! What one moment set in motion: callbacks, calls, what answered them later, and how the screen changed.

use std::collections::HashMap;

use astral_core::lua::host::activity;
use serde::Serialize;
use serde_json::Value;

use crate::journal::{Journal, Moment};

const MOST_STEPS: usize = 200;
const DRAWS: [&str; 3] = ["ui.", "toasts.", "sheets."];
const TOLD_TEXTS: [&str; 7] = ["line", "name", "title", "url", "text", "host", "path"];
const QUIET: [&str; 2] = ["log", "load"];
const UNTOUCHED: &str = "kept";
const REFRESH: &str = "ui.refresh";
const LOG: &str = "log";

const DRAWING: [&str; 9] = [
    "decorate",
    "image rewrite",
    "live",
    "message background",
    "node insert",
    "node patch",
    "relabel",
    "style_text",
    "text transform",
];

/// One thing that happened, when, and because of what.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    /// How many steps lie between it and the moment.
    pub depth: usize,
    pub kind: String,
    pub text: String,
    /// When it began, in milliseconds after the chain's first step. Nothing when that is not known.
    pub at_ms: Option<f64>,
    /// How long it ran or, for a call, how long its answer took.
    pub took_ms: f64,
}

#[derive(Debug, Serialize)]
pub struct Chain {
    pub steps: Vec<Step>,
    pub more: usize,
    /// The earlier moment that changed this one's screen.
    pub origin: Option<u64>,
}

struct Happened {
    because: Option<usize>,
    moment: u64,
    step: Step,
}

fn label(stage: &str, times: u64) -> String {
    let stage = stage.replace('_', " ");

    if times > 1 {
        format!("{stage} ×{times}")
    } else {
        stage
    }
}

fn text(entry: &Value) -> String {
    let word = |name: &str| entry[name].as_str().unwrap_or_default();

    match word("kind") {
        "run" => {
            let run = label(word("stage"), entry["times"].as_u64().unwrap_or_default());

            entry["error"]
                .as_str()
                .map_or(run.clone(), |error| format!("{run} failed: {error}"))
        }
        "call" => {
            let arguments: Vec<String> = entry["arguments"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Value::to_string)
                .collect();

            format!("{}({})", word("path"), arguments.join(", "))
        }
        "gateway" => format!("{} {}", word("type"), word("outcome")),
        "redraw" => format!(
            "astral drew {} parts again, {} changed",
            entry["parts"],
            entry["nodes"].as_array().map_or(0, Vec::len),
        ),
        _ => word("text").to_owned(),
    }
}

fn told(effect: &Value) -> Option<Step> {
    let kind = effect["kind"].as_str()?;

    if QUIET.contains(&kind) {
        return None;
    }

    let named = TOLD_TEXTS.iter().find_map(|name| effect[*name].as_str());

    Some(Step {
        depth: 1,
        kind: "phone".to_owned(),
        text: named.map_or_else(|| kind.to_owned(), |text| format!("{kind}: {text}")),
        at_ms: None,
        took_ms: 0.0,
    })
}

fn moment_at(moments: &[&Moment], entry: u64) -> u64 {
    moments
        .iter()
        .rev()
        .find(|moment| moment.activity < entry)
        .or(moments.first())
        .map_or(0, |moment| moment.id)
}

fn number(entry: &Value, name: &str) -> u64 {
    entry[name].as_u64().unwrap_or_default()
}

fn is_shown(entry: &Value) -> bool {
    let own_call = entry["path"] != LOG && entry["run"] != 0;

    entry["outcome"] != UNTOUCHED && (entry["kind"] != "call" || own_call)
}

fn recorded(moments: &[&Moment], entries: &[Value]) -> (Vec<Happened>, HashMap<u64, usize>) {
    let mut happened: Vec<Happened> = Vec::with_capacity(entries.len());
    let mut places = HashMap::new();
    let mut refresh = None;

    for entry in entries.iter().filter(|entry| is_shown(entry)) {
        let id = number(entry, "id");
        let because = [number(entry, "from"), number(entry, "run")]
            .iter()
            .find_map(|parent| places.get(parent).copied());

        if because.is_none() && !DRAWING.iter().any(|stage| entry["stage"] == *stage) {
            refresh = None;
        }

        if entry["path"]
            .as_str()
            .is_some_and(|path| path.starts_with(REFRESH))
        {
            refresh = Some(happened.len());
        }

        let because = because.or(refresh);
        let at_ms = entry["at"].as_f64().unwrap_or_default();

        if let Some(call) = because
            .map(|parent: usize| &mut happened[parent].step)
            .filter(|parent| parent.kind == "call")
        {
            call.took_ms = at_ms - call.at_ms.unwrap_or(at_ms);
        }

        places.insert(id, happened.len());
        happened.push(Happened {
            because,
            moment: because
                .map_or_else(|| moment_at(moments, id), |parent| happened[parent].moment),
            step: Step {
                depth: because.map_or(1, |parent| happened[parent].step.depth + 1),
                kind: entry["kind"].as_str().unwrap_or_default().to_owned(),
                text: text(entry),
                at_ms: Some(at_ms),
                took_ms: entry["ms"].as_f64().unwrap_or_default(),
            },
        });
    }

    (happened, places)
}

/// The last call between two looks that draws.
fn drawn_by(entries: &[Value], after: u64, until: u64) -> Option<u64> {
    entries
        .iter()
        .rev()
        .filter(|entry| (after + 1..=until).contains(&number(entry, "id")))
        .find(|entry| {
            entry["path"]
                .as_str()
                .is_some_and(|path| DRAWS.iter().any(|start| path.starts_with(start)))
        })
        .map(|entry| number(entry, "id"))
}

fn in_order(mut happened: Vec<Happened>, moment: u64) -> Vec<Step> {
    let mut following: HashMap<Option<usize>, Vec<usize>> = HashMap::new();

    for (place, one) in happened.iter().enumerate() {
        if one.moment == moment {
            following.entry(one.because).or_default().push(place);
        }
    }

    let first = happened
        .iter()
        .filter(|one| one.moment == moment)
        .filter_map(|one| one.step.at_ms)
        .fold(f64::INFINITY, f64::min);
    let mut waiting: Vec<usize> = following.remove(&None).unwrap_or_default();
    let mut steps = Vec::new();
    waiting.reverse();

    while let Some(place) = waiting.pop() {
        waiting.extend(
            following
                .remove(&Some(place))
                .unwrap_or_default()
                .into_iter()
                .rev(),
        );
        let step = &mut happened[place].step;
        step.at_ms = step.at_ms.map(|at| at - first);
        steps.push(step.clone());
    }

    steps
}

/// Everything `moment` led to, also what came after later moments.
pub fn chain(journal: &Journal, moment: u64) -> Chain {
    let moments: Vec<&Moment> = journal.moments().collect();
    let entries = activity::entries();
    let (mut happened, places) = recorded(&moments, &entries);
    let mut origin = None;

    for one in &moments {
        for redraw in &one.redraws {
            let because = drawn_by(&entries, redraw.after, redraw.until)
                .and_then(|call| places.get(&call).copied());
            let root = because.map_or(one.id, |parent| happened[parent].moment);

            if one.id == moment && root != moment && root > 0 {
                origin = Some(root);
            }

            happened.push(Happened {
                because,
                moment: root,
                step: Step {
                    depth: because.map_or(1, |parent| happened[parent].step.depth + 1),
                    kind: "screen".to_owned(),
                    text: format!("{} changed on the screen", redraw.changed),
                    at_ms: Some(redraw.at_ms),
                    took_ms: 0.0,
                },
            });
        }

        happened.extend(one.told.iter().filter_map(told).map(|step| Happened {
            because: None,
            moment: one.id,
            step,
        }));
    }

    let mut steps = in_order(happened, moment);
    let more = steps.len().saturating_sub(MOST_STEPS);
    steps.truncate(MOST_STEPS);

    Chain {
        steps,
        more,
        origin,
    }
}

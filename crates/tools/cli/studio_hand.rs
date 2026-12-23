use std::time::{Duration, Instant};

use astral_phone::{Input, Simulator};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::e2e;
use crate::studio_phone::now_ms;

const SETTLE_LIMIT: Duration = Duration::from_secs(4);
const SOON_MS: f64 = 700.0;
const SETTLE_POLL: Duration = Duration::from_millis(16);
const QUIET_TICKS: usize = 12;
const LONGEST_LINE: usize = 160;
const PRESS: &str = "press";
const FIELD_KINDS: [&str; 2] = ["textinput", "textarea"];

#[derive(Deserialize)]
struct Reach {
    locator: String,
    #[serde(default)]
    after: usize,
    #[serde(default)]
    text: String,
    #[serde(default)]
    hold: bool,
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn is_hidden(node: &Value) -> bool {
    node["props"]["accessibilityHidden"] == true
}

fn is_pressable(node: &Value) -> bool {
    node["props"]["on"]
        .as_array()
        .is_some_and(|events| events.iter().any(|event| event == PRESS))
}

fn is_field(node: &Value) -> bool {
    let kind = node["kind"].as_str().unwrap_or_default().to_lowercase();

    FIELD_KINDS.contains(&kind.as_str())
}

fn words(node: &Value) -> String {
    let own = ["text", "value", "placeholder"]
        .iter()
        .find_map(|name| node["props"][*name].as_str())
        .unwrap_or_default();
    let nested: String = children(node)
        .filter(|child| child["kind"] == "span" || child["kind"] == "text")
        .map(words)
        .collect();

    format!("{own}{nested}")
}

fn clipped(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");

    if flat.chars().count() <= LONGEST_LINE {
        return flat;
    }

    flat.chars().take(LONGEST_LINE).chain(['…']).collect()
}

pub fn readable(tree: &Value) -> Vec<Value> {
    let mut lines = Vec::new();
    read(tree, &mut lines);

    lines
}

fn read(node: &Value, lines: &mut Vec<Value>) {
    if is_hidden(node) {
        return;
    }

    let identifier = node["props"]["accessibilityId"]
        .as_str()
        .unwrap_or_default();
    let label = node["props"]["accessibilityLabel"]
        .as_str()
        .unwrap_or_default();
    let is_text = node["kind"] == "text";
    let spoken = clipped(&if is_text || is_field(node) {
        words(node)
    } else {
        label.to_owned()
    });
    let pressable = is_pressable(node);

    if (!spoken.is_empty() && (is_text || pressable || is_field(node)))
        || (pressable && !identifier.is_empty())
    {
        let mut line = json!({ "text": spoken });

        if !identifier.is_empty() {
            line["id"] = json!(identifier);
        }

        if pressable {
            line["press"] = json!(true);
        }

        for state in ["checked", "selected", "disabled"] {
            if node["props"][state] == true {
                line[state] = json!(true);
            }
        }

        if is_field(node) {
            line["field"] = json!(true);
        }

        lines.push(line);
    }

    if !is_text {
        children(node).for_each(|child| read(child, lines));
    }
}

fn paths<'a>(
    node: &'a Value,
    above: &mut Vec<&'a Value>,
    wanted: &dyn Fn(&Value) -> bool,
    found: &mut Vec<Vec<&'a Value>>,
) {
    if is_hidden(node) {
        return;
    }

    above.push(node);

    if wanted(node) {
        found.push(above.iter().rev().copied().collect());
    }

    for child in children(node) {
        paths(child, above, wanted, found);
    }

    above.pop();
}

fn chains<'a>(tree: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Vec<Vec<&'a Value>> {
    let mut found = Vec::new();
    paths(tree, &mut Vec::new(), wanted, &mut found);

    found
}

fn shows_exactly(node: &Value, text: &str) -> bool {
    node["props"]["text"] == text || node["props"]["accessibilityLabel"] == text
}

fn chain_of<'a>(tree: &'a Value, locator: &str, after: usize) -> Option<Vec<&'a Value>> {
    let exact = locator
        .strip_prefix("text:")
        .map(|text| chains(tree, &|node| shows_exactly(node, text)))
        .unwrap_or_default();
    let found = if exact.is_empty() {
        chains(tree, &|node| e2e::matches(node, locator))
    } else {
        exact
    };
    let chain = found.into_iter().next_back()?;

    if after == 0 {
        return Some(chain);
    }

    let start = chain[0]["id"].clone();

    chains(tree, &|node| node["id"] == start || is_pressable(node))
        .into_iter()
        .skip_while(|chain| chain[0]["id"] != start)
        .skip(1)
        .nth(after - 1)
}

fn id_of(node: &Value) -> Option<i32> {
    node["id"].as_i64().and_then(|id| i32::try_from(id).ok())
}

fn field_in(node: &Value) -> Option<&Value> {
    if is_field(node) {
        return Some(node);
    }

    children(node).find_map(field_in)
}

fn screen(simulator: &mut Simulator) -> Value {
    simulator
        .journal()
        .look(u64::MAX)
        .map(|mut look| look["frame"].take())
        .unwrap_or_default()
}

fn latest(simulator: &mut Simulator) -> u64 {
    simulator
        .journal()
        .moments()
        .last()
        .map_or(0, |moment| moment.id)
}

fn logs(simulator: &mut Simulator, since: u64) -> Vec<Value> {
    let mut reply = simulator.dev(&json!({
        "method": "GET", "route": "/logs", "query": { "since": since.to_string() },
    }));

    match reply["body"].take() {
        Value::Array(lines) => lines,
        _ => Vec::new(),
    }
}

fn last_log(simulator: &mut Simulator) -> u64 {
    logs(simulator, 0)
        .last()
        .and_then(|line| line["id"].as_u64())
        .unwrap_or_default()
}

fn settle(simulator: &mut Simulator) -> Vec<Value> {
    let deadline = Instant::now() + SETTLE_LIMIT;
    let mut missing = Vec::new();
    let mut quiet = 0;

    while quiet < QUIET_TICKS && Instant::now() < deadline {
        let tick = simulator.tick(now_ms());
        let busy = !tick.frames.is_empty() || tick.next.is_some_and(|due| due <= SOON_MS);
        quiet = if busy { 0 } else { quiet + 1 };
        missing.extend(
            tick.effects
                .into_iter()
                .filter(|effect| effect["kind"] == "unsimulated" || effect["kind"] == "unsupported")
                .map(|effect| effect["name"].clone()),
        );
        std::thread::sleep(SETTLE_POLL);
    }

    missing
}

fn report(simulator: &mut Simulator, log: u64) -> Value {
    let missing = settle(simulator);
    let frame = screen(simulator);
    let mut told = json!({
        "moment": latest(simulator),
        "route": frame["route"],
        "screen": readable(&frame["tree"]),
    });
    let lines: Vec<Value> = logs(simulator, log)
        .into_iter()
        .map(|line| line["line"].clone())
        .collect();

    if !lines.is_empty() {
        told["log"] = json!(lines);
    }

    if !missing.is_empty() {
        told["notSimulated"] = json!(missing);
    }

    told
}

fn reached(simulator: &mut Simulator, reach: &Reach) -> Result<Input, String> {
    let frame = screen(simulator);
    let chain = chain_of(&frame["tree"], &reach.locator, reach.after)
        .ok_or_else(|| format!("nothing on the screen matches {}", reach.locator))?;
    let nodes = chain.iter().filter_map(|node| id_of(node)).collect();

    Ok(if reach.hold {
        Input::Hold { nodes }
    } else {
        Input::Tap { nodes }
    })
}

fn typed(simulator: &mut Simulator, reach: &Reach) -> Result<Input, String> {
    let frame = screen(simulator);
    let node = chain_of(&frame["tree"], &reach.locator, reach.after)
        .and_then(|chain| chain.into_iter().find_map(field_in))
        .and_then(id_of)
        .ok_or_else(|| format!("no text field on the screen matches {}", reach.locator))?;

    Ok(Input::Type {
        node,
        text: reach.text.clone(),
    })
}

fn open(simulator: &mut Simulator, target: &str) -> Result<(), String> {
    if !target.contains("://") {
        return simulator.go_to(target);
    }

    let reply = simulator.dev(&json!({
        "method": "POST", "route": "/open", "query": {}, "body": json!({ "link": target }).to_string(),
    }));

    match reply["body"]["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(()),
    }
}

pub fn answer(simulator: &mut Simulator, action: &str, body: &str) -> Result<Value, String> {
    let log = last_log(simulator);

    match action {
        "look" => {}
        "open" => open(simulator, body)?,
        "back" => {
            if !simulator.happen(Input::Back) {
                return Err("there is nothing to go back to".into());
            }
        }
        "tap" | "type" => {
            let reach: Reach = serde_json::from_str(body).map_err(|error| error.to_string())?;
            let input = if action == "tap" {
                reached(simulator, &reach)?
            } else {
                typed(simulator, &reach)?
            };

            if !simulator.happen(input) {
                return Err(format!("{} does not react to that", reach.locator));
            }
        }
        _ => return Err(format!("the hand cannot {action}")),
    }

    Ok(report(simulator, log))
}

pub fn recall(simulator: &mut Simulator, moment: Option<u64>, after: u64) -> Result<Value, String> {
    let journal = simulator.journal();

    match moment {
        Some(moment) => journal
            .look(moment)
            .ok_or_else(|| format!("moment {moment} is not in the history")),
        None => Ok(journal.list(after)),
    }
}

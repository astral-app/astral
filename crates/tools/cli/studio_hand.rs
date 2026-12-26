use std::time::{Duration, Instant};

use astral_phone::{Input, Simulator, uncover};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::e2e;
use crate::studio_phone::now_ms;

const SETTLE_LIMIT: Duration = Duration::from_secs(8);
const SOON_MS: f64 = 700.0;
const SETTLE_POLL: Duration = Duration::from_millis(16);
const QUIET: Duration = Duration::from_millis(200);
const QUIET_AFTER_LINK: Duration = Duration::from_millis(1400);
const LONGEST_LINE: usize = 160;
const PRESS: &str = "press";
const SETTINGS_LINK: &str = "astral://settings";
const FIELD: &str = "input";
const SLIDER: &str = "slider";
const CONTROL_ROLES: [&str; 5] = ["button", "link", "radio", "switch", "tab"];
const ASTRAL_SWITCH: &str = "astral.switch.";

#[derive(Deserialize)]
struct Reach {
    locator: String,
    #[serde(default)]
    after: usize,
    #[serde(default)]
    text: String,
    #[serde(default)]
    hold: bool,
    #[serde(default)]
    submit: bool,
    #[serde(default)]
    value: f64,
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn is_hidden(node: &Value) -> bool {
    node["props"]["accessibilityHidden"] == true
}

fn prop<'a>(node: &'a Value, name: &str) -> &'a str {
    node["props"][name].as_str().unwrap_or_default()
}

fn is_pressable(node: &Value) -> bool {
    CONTROL_ROLES.contains(&prop(node, "role"))
        || node["props"]["on"]
            .as_array()
            .is_some_and(|events| events.iter().any(|event| event == PRESS))
}

fn is_field(node: &Value) -> bool {
    node["kind"] == FIELD
}

fn astral_switch(node: &Value) -> Option<&Value> {
    if prop(node, "accessibilityId").starts_with(ASTRAL_SWITCH) {
        return Some(node);
    }

    children(node).find_map(astral_switch)
}

fn is_on(node: &Value) -> bool {
    node["props"]["accessibilityChecked"] == true
        || astral_switch(node)
            .and_then(|switch| children(switch).next())
            .and_then(|knob| knob["props"]["translateX"].as_f64())
            .is_some_and(|moved| moved > 0.0)
}

fn words(node: &Value) -> String {
    let own = ["text", "value", "placeholder"]
        .iter()
        .find_map(|name| node["props"][*name].as_str())
        .unwrap_or_default();
    let spans = node["props"]["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|span| span["text"].as_str());

    if own.is_empty() {
        spans.collect()
    } else {
        own.to_owned()
    }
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
    read(&on_top(tree), "", &mut lines);

    lines
}

fn on_top(tree: &Value) -> Value {
    let mut top = tree.clone();
    uncover(&mut top);

    top
}

fn line_of(node: &Value) -> Option<Value> {
    let is_control = is_pressable(node) || is_field(node) || node["kind"] == SLIDER;

    if !is_control && node["kind"] != "text" {
        return None;
    }

    let label = prop(node, "accessibilityLabel");
    let spoken = clipped(&if label.is_empty() {
        words(node)
    } else {
        label.to_owned()
    });
    let mut line = json!({ "text": spoken });
    let identifier = prop(node, "accessibilityId");

    if !identifier.is_empty() {
        line["id"] = json!(identifier);
    }

    if is_control {
        let role = match prop(node, "role") {
            "" if is_field(node) => "field",
            "" if node["kind"] == SLIDER => SLIDER,
            "" => "button",
            role => role,
        };

        line["control"] = json!(role);

        if role == "switch" {
            line["on"] = json!(is_on(node));
        }
    }

    if is_field(node) || node["kind"] == SLIDER {
        line["value"] = node["props"]["value"].clone();
    }

    let states = [
        ("accessibilitySelected", "selected"),
        ("accessibilityDisabled", "disabled"),
    ];

    for (own, shown) in states {
        if node["props"][own] == true {
            line[shown] = json!(true);
        }
    }

    (!spoken.is_empty() || !identifier.is_empty()).then_some(line)
}

fn read(node: &Value, within: &str, lines: &mut Vec<Value>) {
    if is_hidden(node) {
        return;
    }

    let line = line_of(node);
    let said = line
        .as_ref()
        .and_then(|line| line["text"].as_str())
        .unwrap_or_default()
        .to_owned();
    let is_text = node["kind"] == "text";

    if let Some(line) = line
        && !(is_text && line.get("control").is_none() && within.contains(&said))
    {
        lines.push(line);
    }

    if !is_text {
        let within = if said.is_empty() { within } else { &said };
        children(node).for_each(|child| read(child, within, lines));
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
        .map(|look| json!(look.frame))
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

fn settle(simulator: &mut Simulator, quiet: Duration) -> Vec<Value> {
    let deadline = Instant::now() + SETTLE_LIMIT;
    let mut missing = Vec::new();
    let mut calm_since = Instant::now();

    while calm_since.elapsed() < quiet && Instant::now() < deadline {
        let tick = simulator.tick(now_ms());
        let busy = !tick.frames.is_empty() || tick.next.is_some_and(|due| due <= SOON_MS);

        if busy {
            calm_since = Instant::now();
        }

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

fn report(simulator: &mut Simulator, log: u64, quiet: Duration) -> Value {
    let missing = settle(simulator, quiet);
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

fn named(node: &Value) -> String {
    let identifier = prop(node, "accessibilityId");
    let label = prop(node, "accessibilityLabel");

    match (identifier, label) {
        ("", "") => clipped(&words(node)),
        ("", label) => label.to_owned(),
        (identifier, _) => identifier.to_owned(),
    }
}

fn touch(simulator: &mut Simulator, reach: &Reach) -> Result<String, String> {
    let tree = on_top(&screen(simulator)["tree"]);
    let chain = chain_of(&tree, &reach.locator, reach.after)
        .ok_or_else(|| format!("nothing on the screen matches {}", reach.locator))?;
    let touched = chain
        .iter()
        .find(|node| is_pressable(node))
        .unwrap_or(&chain[0]);
    let name = named(touched);
    let nodes = chain.iter().filter_map(|node| id_of(node)).collect();

    let input = if reach.hold {
        Input::Hold { nodes }
    } else {
        Input::Tap { nodes }
    };

    if simulator.happen(input) {
        Ok(name)
    } else {
        Err(format!("{name} does not react to that"))
    }
}

fn write(simulator: &mut Simulator, reach: &Reach) -> Result<String, String> {
    let tree = on_top(&screen(simulator)["tree"]);
    let field = chain_of(&tree, &reach.locator, reach.after)
        .and_then(|chain| chain.into_iter().find_map(field_in))
        .ok_or_else(|| format!("no text field on the screen matches {}", reach.locator))?;
    let node = id_of(field).ok_or("the text field has no number")?;
    simulator.happen(Input::Type {
        node,
        text: reach.text.clone(),
    });

    if reach.submit {
        settle(simulator, QUIET);
        simulator.happen(Input::Submit { node });
    }

    Ok(named(field))
}

fn submit(simulator: &mut Simulator, reach: &Reach) -> Result<String, String> {
    let tree = on_top(&screen(simulator)["tree"]);
    let field = chain_of(&tree, &reach.locator, reach.after)
        .and_then(|chain| chain.into_iter().find_map(field_in))
        .ok_or_else(|| format!("no text field on the screen matches {}", reach.locator))?;
    let node = id_of(field).ok_or("the text field has no number")?;
    simulator.happen(Input::Submit { node });

    Ok(named(field))
}

fn slide(simulator: &mut Simulator, reach: &Reach) -> Result<String, String> {
    let tree = on_top(&screen(simulator)["tree"]);
    let slider = chain_of(&tree, &reach.locator, reach.after)
        .map(|chain| chain[0])
        .ok_or_else(|| format!("nothing on the screen matches {}", reach.locator))?;
    let node = id_of(slider).ok_or("the slider has no number")?;

    if simulator.happen(Input::Slide {
        node,
        value: reach.value,
    }) {
        Ok(named(slider))
    } else {
        Err(format!("{} is not a slider", named(slider)))
    }
}

fn is_link(target: &str) -> bool {
    target.contains("://")
}

fn open(simulator: &mut Simulator, target: &str) -> Result<(), String> {
    if !is_link(target) {
        return simulator.go_to(target);
    }

    if target.starts_with(SETTINGS_LINK) {
        simulator.go_to("settings")?;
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

    let quiet = if action == "open" && is_link(body) {
        QUIET_AFTER_LINK
    } else {
        QUIET
    };

    let mut touched = None;

    match action {
        "look" => {}
        "open" => open(simulator, body)?,
        "back" => {
            if !simulator.happen(Input::Back) {
                return Err("there is nothing to go back to".into());
            }
        }
        "tap" | "type" | "submit" | "slide" => {
            let reach: Reach = serde_json::from_str(body).map_err(|error| error.to_string())?;
            touched = Some(match action {
                "tap" => touch(simulator, &reach)?,
                "submit" => submit(simulator, &reach)?,
                "slide" => slide(simulator, &reach)?,
                _ => write(simulator, &reach)?,
            });
        }
        _ => return Err(format!("the hand cannot {action}")),
    }

    let mut told = report(simulator, log, quiet);

    if let Some(touched) = touched {
        told["touched"] = json!(touched);
    }

    Ok(told)
}

pub fn recall(simulator: &mut Simulator, moment: Option<u64>, after: u64) -> Result<Value, String> {
    let journal = simulator.journal();

    match moment {
        Some(moment) => journal
            .look(moment)
            .map(|look| json!(look))
            .ok_or_else(|| format!("moment {moment} is not in the history")),
        None => Ok(json!(journal.list(after))),
    }
}

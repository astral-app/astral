use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_phone::web_answers::WebReply;
use serde_json::{Value, json};

use crate::dev::Dev;
use crate::parity::{Accepted, compare_astral, compare_discord, shown};
use crate::studio_hand::readable;
use crate::studio_phone::{Look, RunningPhone};

const NOT_STARTED: &str = "the simulated phone is off; call sim_start first";
const SHOWN_DIFFERENCES: usize = 60;
const PLATFORMS: [&str; 2] = ["ios", "android"];

const SCENES: [&str; 7] = [
    "usual",
    "empty",
    "huge",
    "moderator",
    "muted",
    "blocked",
    "locked",
];

#[derive(Clone)]
struct Done {
    action: &'static str,
    body: String,
    moment: u64,
}

struct Session {
    phone: RunningPhone,
    look: Look,
    plugins: Vec<String>,
    started: u64,
    done: Vec<Done>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn session() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ask(method: &str, path: &str, body: &str) -> Result<Value, String> {
    let sent = (method == "POST").then(|| body.as_bytes().to_vec());
    let reply = Dev::studio().request(method, path, sent)?;
    let reply: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the simulated phone's answer: {error}"))?;

    match reply["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(reply),
    }
}

pub fn hand(action: &str, body: &str) -> Result<Value, String> {
    ask("POST", &format!("/studio/hand/{action}"), body)
}

pub fn person(command: &str) -> Result<(), String> {
    ask("POST", "/studio/act", command).map(drop)
}

/// Tells the phone which web answers a scenario brings, so requests wait for them.
pub fn plan_answers(replies: &[WebReply]) -> Result<(), String> {
    ask("POST", "/studio/answers", &json!(replies).to_string()).map(drop)
}

pub fn answer(url: &str) -> Result<(), String> {
    ask("POST", "/studio/answer", &json!(url).to_string()).map(drop)
}

pub fn receive(event: &str, data: &str) -> Result<(), String> {
    let data: Value =
        serde_json::from_str(data).map_err(|error| format!("data of {event}: {error}"))?;

    ask(
        "POST",
        "/studio/receive",
        &json!({ "op": 0, "t": event, "d": data }).to_string(),
    )
    .map(drop)
}

fn past(moment: u64) -> Result<Value, String> {
    ask("GET", &format!("/studio/history?moment={moment}"), "")
}

fn start_session(look: Look, plugins: Vec<String>) -> Result<(Session, Value), String> {
    let phone = RunningPhone::start(&look, &plugins)?;
    let seen = hand("look", "")?;
    let started = seen["moment"].as_u64().unwrap_or_default();

    Ok((
        Session {
            phone,
            look,
            plugins,
            started,
            done: Vec::new(),
        },
        seen,
    ))
}

fn word(arguments: &Value, name: &str) -> String {
    arguments[name].as_str().unwrap_or_default().to_owned()
}

fn needed(arguments: &Value, name: &str) -> Result<String, String> {
    Some(word(arguments, name))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("missing `{name}`"))
}

fn moment_in(arguments: &Value, name: &str) -> Result<u64, String> {
    arguments[name]
        .as_u64()
        .ok_or_else(|| format!("missing `{name}`, a moment's number"))
}

fn one_of(arguments: &Value, name: &str, known: &[&str]) -> Result<String, String> {
    let chosen = word(arguments, name);

    if chosen.is_empty() || known.contains(&chosen.as_str()) {
        Ok(chosen)
    } else {
        Err(format!("{name} is one of {}", known.join(", ")))
    }
}

fn start(arguments: &Value) -> Result<Value, String> {
    let plugins = arguments["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();

    let look = Look {
        scene: one_of(arguments, "scene", &SCENES)?,
        android: one_of(arguments, "platform", &PLATFORMS)? == "android",
        theme: word(arguments, "theme"),
        ..Look::default()
    };

    let mut current = session();
    drop(current.take());
    let (started, seen) = start_session(look, plugins)?;
    *current = Some(started);

    Ok(seen)
}

fn act(action: &'static str, body: String) -> Result<Value, String> {
    let mut current = session();
    let session = current.as_mut().ok_or(NOT_STARTED)?;
    let seen = hand(action, &body)?;
    session.done.push(Done {
        action,
        body,
        moment: seen["moment"].as_u64().unwrap_or_default(),
    });

    Ok(seen)
}

fn reach(arguments: &Value) -> Result<String, String> {
    Ok(json!({
        "locator": needed(arguments, "locator")?,
        "after": arguments["after"].as_u64().unwrap_or_default(),
        "hold": arguments["hold"] == true,
        "submit": arguments["submit"] == true,
        "text": word(arguments, "text"),
    })
    .to_string())
}

fn while_on<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    if session().is_none() {
        return Err(NOT_STARTED.into());
    }

    work()
}

fn read(arguments: &Value) -> Result<Value, String> {
    while_on(|| {
        let mut seen = match arguments["moment"].as_u64() {
            Some(moment) => {
                let look = past(moment)?;
                json!({
                    "moment": moment,
                    "route": look["frame"]["route"],
                    "screen": readable(&look["frame"]["tree"]),
                })
            }
            None => hand("look", "")?,
        };

        let wanted = word(arguments, "containing").to_lowercase();

        if let Some(lines) = seen["screen"].as_array_mut().filter(|_| !wanted.is_empty()) {
            lines.retain(|line| line.to_string().to_lowercase().contains(&wanted));
        }

        Ok(seen)
    })
}

fn history(arguments: &Value) -> Result<Value, String> {
    let after = arguments["after"].as_u64().unwrap_or_default();

    while_on(|| ask("GET", &format!("/studio/history?after={after}"), ""))
}

fn differences(before: &Value, after: &Value) -> Vec<String> {
    let (before, after) = (shown(0, before), shown(0, after));
    let accepted = Accepted::default();
    let mut found = compare_astral(&before, &after, &accepted).differences;
    found.extend(compare_discord(&before, &after, &accepted).differences);

    found
        .into_iter()
        .map(|line| {
            line.replace(": phone ", ": before ")
                .replace(", studio ", ", after ")
                .replace("is only on the studio", "is new")
        })
        .collect()
}

fn compare(arguments: &Value) -> Result<Value, String> {
    let (before, after) = (
        moment_in(arguments, "before")?,
        moment_in(arguments, "after")?,
    );

    while_on(|| {
        let (first, second) = (past(before)?, past(after)?);
        let mut found = differences(&first["frame"]["tree"], &second["frame"]["tree"]);
        let count = found.len();
        found.truncate(SHOWN_DIFFERENCES);

        Ok(json!({
            "routes": [first["frame"]["route"], second["frame"]["route"]],
            "differences": found,
            "count": count,
        }))
    })
}

fn rewind(arguments: &Value) -> Result<Value, String> {
    let moment = moment_in(arguments, "moment")?;
    let mut current = session();
    let session = current.as_ref().ok_or(NOT_STARTED)?;

    if moment < session.started {
        return Err(format!(
            "the phone started at moment {}; there is nothing before it",
            session.started
        ));
    }

    let expected = past(moment)?;
    let replayed: Vec<Done> = session
        .done
        .iter()
        .take_while(|done| done.moment <= moment)
        .cloned()
        .collect();
    let (look, plugins) = (session.look.clone(), session.plugins.clone());
    drop(current.take());
    let (mut restarted, mut seen) = start_session(look, plugins)?;

    for done in replayed {
        seen = hand(done.action, &done.body)?;
        restarted.done.push(Done {
            moment: seen["moment"].as_u64().unwrap_or_default(),
            ..done
        });
    }

    let now = past(seen["moment"].as_u64().unwrap_or_default())?;
    let mut found = differences(&expected["frame"]["tree"], &now["frame"]["tree"]);
    found.truncate(SHOWN_DIFFERENCES);

    if !found.is_empty() {
        seen["differs"] = json!(found);
    }

    *current = Some(restarted);

    Ok(seen)
}

fn stop() -> Value {
    let stopped = session().take().map(|session| drop(session.phone));

    json!({ "stopped": stopped.is_some() })
}

pub fn close() {
    stop();
}

fn text_property(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn number_property(description: &str) -> Value {
    json!({ "type": "integer", "description": description })
}

fn tool(name: &str, description: &str, properties: &Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

pub fn tools() -> Vec<Value> {
    let locator = text_property(
        "id:<accessibility id>, id:<prefix>*, or text:<shown text>, as sim_read lists them",
    );
    let after = number_property(
        "press the nth pressable control after the match instead, for unnamed switches and buttons",
    );

    vec![
        tool(
            "sim_start",
            "Start a simulated phone running astral's real core, without a device or a browser. Answers with what is on the screen. Starting again replaces the phone.",
            &json!({
                "plugins": { "type": "array", "items": { "type": "string" }, "description": "plugin folders to install" },
                "platform": { "type": "string", "enum": PLATFORMS },
                "theme": text_property("a Discord theme such as dark, light or midnight"),
                "scene": { "type": "string", "enum": SCENES, "description": "the state the simulated server starts in" },
            }),
            &[],
        ),
        tool(
            "sim_open",
            "Go somewhere on the simulated phone.",
            &json!({ "target": text_property("an astral:// link, a screen such as chat or settings, `settings <page>`, or `channel <server> <channel>`") }),
            &["target"],
        ),
        tool(
            "sim_tap",
            "Tap or hold a control on the simulated phone. Answers with the new screen, the log lines it caused and the moment's number.",
            &json!({ "locator": locator, "after": after, "hold": { "type": "boolean", "description": "hold instead of tapping" } }),
            &["locator"],
        ),
        tool(
            "sim_type",
            "Replace the text of a field on the simulated phone.",
            &json!({ "locator": locator, "text": text_property("the field's new text"), "submit": { "type": "boolean", "description": "press return afterwards, which sends a message" } }),
            &["locator", "text"],
        ),
        tool(
            "sim_back",
            "Go back on the simulated phone.",
            &json!({}),
            &[],
        ),
        tool(
            "sim_read",
            "List the texts and controls on the simulated phone's screen, now or at an earlier moment.",
            &json!({ "moment": number_property("an earlier moment's number"), "containing": text_property("only lines with this text") }),
            &[],
        ),
        tool(
            "sim_screenshot",
            "Take a picture of the simulated phone's screen, now or at an earlier moment.",
            &json!({ "moment": number_property("an earlier moment's number") }),
            &[],
        ),
        tool(
            "sim_history",
            "List what happened on the simulated phone: each moment's number, its cause and how much of the screen it changed.",
            &json!({ "after": number_property("only moments after this one") }),
            &[],
        ),
        tool(
            "sim_rewind",
            "Take the simulated phone back to a moment by starting it again and repeating every action up to there. Says what differs, if anything does.",
            &json!({ "moment": number_property("the moment to return to") }),
            &["moment"],
        ),
        tool(
            "sim_compare",
            "Name every property that differs between two moments of the simulated phone.",
            &json!({ "before": number_property("the earlier moment"), "after": number_property("the later moment") }),
            &["before", "after"],
        ),
        tool("sim_stop", "Turn the simulated phone off.", &json!({}), &[]),
    ]
}

pub fn call(name: &str, arguments: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "sim_start" => start(arguments),
        "sim_open" => needed(arguments, "target").and_then(|target| act("open", target)),
        "sim_tap" => reach(arguments).and_then(|body| act("tap", body)),
        "sim_type" => reach(arguments).and_then(|body| act("type", body)),
        "sim_back" => act("back", String::new()),
        "sim_read" => read(arguments),
        "sim_history" => history(arguments),
        "sim_rewind" => rewind(arguments),
        "sim_compare" => compare(arguments),
        "sim_stop" => Ok(stop()),
        _ => return None,
    })
}

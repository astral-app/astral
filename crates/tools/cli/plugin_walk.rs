use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use astral_phone::{SCREENS, Simulator};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::parity::{SETTLE_LIMIT, SETTLE_POLL, unstarted_plugins};
use crate::repo;
use crate::studio_phone::{Look, now_ms, start_phone};

const FAILURE_WORDS: [&str; 2] = ["error", "failed"];
const TICKS_PER_SCREEN: usize = 3;

pub type Problems = BTreeMap<String, Vec<String>>;

#[derive(Default, Deserialize, Serialize)]
pub struct Walk {
    pub problems: Problems,
    pub shown: BTreeSet<String>,
}

pub fn blamed<'a>(line: &str, plugins: impl IntoIterator<Item = &'a String>) -> Option<&'a String> {
    let lowered = line.to_lowercase();

    if !FAILURE_WORDS.iter().any(|word| lowered.contains(word)) {
        return None;
    }

    plugins
        .into_iter()
        .filter(|id| line.contains(id.as_str()))
        .max_by_key(|id| id.len())
}

fn status(phone: &mut Simulator) -> Value {
    phone.dev(&json!({ "method": "GET", "route": "/status" }))["body"].take()
}

pub fn settled(phone: &mut Simulator) -> Value {
    let deadline = Instant::now() + SETTLE_LIMIT;

    loop {
        phone.tick(now_ms());
        let status = status(phone);

        if unstarted_plugins(&status).is_empty() || Instant::now() >= deadline {
            return status;
        }

        std::thread::sleep(SETTLE_POLL);
    }
}

fn collect(phone: &mut Simulator, since: &mut u64, problems: &mut Problems) {
    let reply = phone.dev(&json!({
        "method": "GET", "route": "/logs", "query": { "since": since.to_string() },
    }));
    let ids: Vec<String> = problems.keys().cloned().collect();

    for entry in reply["body"].as_array().into_iter().flatten() {
        *since = entry["id"].as_u64().unwrap_or(*since).max(*since);
        let line = entry["line"].as_str().unwrap_or_default();

        if let Some(found) = blamed(line, &ids).and_then(|id| problems.get_mut(id))
            && !found.iter().any(|known| known == line)
        {
            found.push(line.to_owned());
        }
    }
}

pub fn walk(folders: &[String], look: &Look) -> Result<Walk, String> {
    let state = repo::scratch()?;
    let mut phone = start_phone(&state.0, look, folders)?;
    let started = settled(&mut phone);
    let mut problems: Problems = started["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|plugin| Some((plugin["id"].as_str()?.to_owned(), Vec::new())))
        .collect();
    let mut since = 0;
    collect(&mut phone, &mut since, &mut problems);

    for screen in SCREENS {
        phone.visit(screen.route);

        for _ in 0..TICKS_PER_SCREEN {
            phone.tick(now_ms());
        }

        collect(&mut phone, &mut since, &mut problems);
    }

    for plugin in status(&mut phone)["plugins"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if plugin["running"] != true || plugin["failed"] == true {
            let id = plugin["id"].as_str().unwrap_or_default();
            let error = plugin["error"].as_str().unwrap_or_default();
            problems
                .entry(id.to_owned())
                .or_default()
                .push(format!("stops: {error}"));
        }
    }

    Ok(Walk {
        problems,
        shown: astral_core::wire::provenance::shown(),
    })
}

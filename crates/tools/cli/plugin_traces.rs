//! Watches what the shipped addons do on the simulated phone, to find those that only work when Discord speaks English
//! and those that leave something behind when they are turned off.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use astral_core::discord::strings::{self, Messages};
use astral_core::support::pseudo_locale::pseudo_localize;
use astral_core::wire::provenance;
use astral_phone::{SCREENS, Simulator};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::parity::plugin_folders;
use crate::plugin_walk::settled;
use crate::repo;
use crate::studio_phone::{Look, now_ms, start_phone};

const ENGLISH: [&str; 5] = ["apps", "web", "public", "discord-strings", "en-GB.bin"];
const ACCEPTED: &str = "packages/e2e/leftovers.toml";
const REWORDED: &str = "reworded";
const AT_FIRST: [&str; 2] = ["english", REWORDED];
const BARE: &str = "bare";
const TURNED_OFF: &str = "off";
const LANGUAGE: &str = "de";

const WORDED: [&str; 7] = [
    "text",
    "label",
    "title",
    "subtitle",
    "placeholder",
    "accessibilityLabel",
    "accessibilityHint",
];

const VOLATILE: [&str; 3] = ["id", "node", "children"];
const TICKS_PER_SCREEN: usize = 3;
const TICK_MS: f64 = 400.0;
const SETTLED_MS: f64 = 60_000.0;
const REPORTED: usize = 40;

/// What one phone showed and what its addons did on every screen.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Observed {
    pub did: BTreeMap<String, BTreeSet<String>>,
    pub screens: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Accepted {
    #[serde(default)]
    leftover: Vec<AcceptedLeftover>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AcceptedLeftover {
    screen: String,
    contains: String,
    #[allow(dead_code)]
    reason: String,
}

/// Another wording of one of Discord's texts, so it no longer reads as it does in English.
pub fn reworded(property: &str, text: &str) -> Option<String> {
    (WORDED.contains(&property) && text.chars().any(char::is_alphabetic))
        .then(|| pseudo_localize(text))
}

fn reworded_strings() -> Result<Messages, String> {
    let bytes = std::fs::read(repo::path(&ENGLISH)).map_err(|error| error.to_string())?;
    let english: Messages = postcard::from_bytes(&bytes).map_err(|error| error.to_string())?;

    Ok(english
        .into_iter()
        .map(|(key, text)| (key, pseudo_localize(&text)))
        .collect())
}

fn describe(node: &Value, depth: usize, into: &mut Vec<String>) {
    if let Some(fields) = node.as_object() {
        let facts: BTreeMap<&String, &Value> = fields
            .iter()
            .filter(|(name, _)| !VOLATILE.contains(&name.as_str()))
            .collect();
        into.push(format!("{depth} {}", json!(facts)));
    }

    for child in node["children"].as_array().into_iter().flatten() {
        describe(child, depth + 1, into);
    }
}

fn nodes(node: &Value, into: &mut Vec<i32>) {
    into.extend(
        ["id", "node"]
            .iter()
            .find_map(|name| node[*name].as_i64())
            .and_then(|id| i32::try_from(id).ok()),
    );

    for child in node["children"].as_array().into_iter().flatten() {
        nodes(child, into);
    }
}

fn note_what_addons_did(route: &str, tree: &Value, did: &mut BTreeMap<String, BTreeSet<String>>) {
    let mut shown = Vec::new();
    nodes(tree, &mut shown);
    let mut drawn: BTreeMap<(String, String), usize> = BTreeMap::new();

    for claim in shown.into_iter().flat_map(provenance::claims_on) {
        *drawn.entry((claim.owner, claim.way)).or_default() += 1;
    }

    for ((owner, way), count) in drawn {
        did.entry(owner)
            .or_default()
            .insert(format!("{route}: {way} on {count}"));
    }
}

fn note_calls(phone: &mut Simulator, route: &str, did: &mut BTreeMap<String, BTreeSet<String>>) {
    let answer = phone.dev(&json!({
        "method": "POST", "route": "/activity", "body": json!({ "clear": true }).to_string(),
    }));

    for entry in answer["body"]["entries"].as_array().into_iter().flatten() {
        if let (Some(owner), Some(path)) = (entry["plugin"].as_str(), entry["path"].as_str()) {
            did.entry(owner.to_owned())
                .or_default()
                .insert(format!("{route}: calls {path}"));
        }
    }
}

fn visit_every_screen(phone: &mut Simulator, clock: &mut f64) -> Observed {
    let mut observed = Observed::default();

    for screen in SCREENS {
        phone.visit(screen.route);

        for _ in 0..TICKS_PER_SCREEN {
            *clock += TICK_MS;
            phone.tick(*clock);
        }

        let tree = phone.phone().tree().unwrap_or_default();
        note_what_addons_did(screen.route, &tree, &mut observed.did);
        note_calls(phone, screen.route, &mut observed.did);
        let mut lines = Vec::new();
        describe(&tree, 0, &mut lines);
        observed.screens.insert(screen.route.to_owned(), lines);
    }

    observed
}

fn turn_everything_off(phone: &mut Simulator, status: &Value) {
    for plugin in status["plugins"].as_array().into_iter().flatten() {
        phone.dev(&json!({
            "method": "POST",
            "route": "/plugin/enabled",
            "body": json!({ "id": plugin["id"], "enabled": false }).to_string(),
        }));
    }
}

fn observe(phone: &str, started_ms: f64) -> Result<Observed, String> {
    let look = Look {
        language: LANGUAGE.to_owned(),
        reworded: phone == REWORDED,
        started_ms: Some(started_ms),
        ..Look::default()
    };

    let folders = if phone == BARE {
        Vec::new()
    } else {
        plugin_folders()?
    };

    if look.reworded {
        strings::supply(LANGUAGE, reworded_strings()?);
    }

    let state = repo::scratch()?;
    let mut simulator = start_phone(&state.0, &look, &folders)?;
    provenance::start();
    let status = settled(&mut simulator);
    let mut clock = started_ms + SETTLED_MS;
    let first = visit_every_screen(&mut simulator, &mut clock);

    if AT_FIRST.contains(&phone) {
        return Ok(first);
    }

    if phone == TURNED_OFF {
        turn_everything_off(&mut simulator, &status);
    }

    Ok(visit_every_screen(&mut simulator, &mut clock))
}

/// Observes one phone and writes what it saw, in a process of its own since a process runs one core at a time.
pub fn observe_into(phone: &str, started: &str, found: &str) -> Result<(), String> {
    let started_ms = started
        .parse()
        .map_err(|_| format!("{started} is no time"))?;
    let observed =
        serde_json::to_vec(&observe(phone, started_ms)?).map_err(|error| error.to_string())?;

    std::fs::write(found, observed).map_err(|error| format!("{found}: {error}"))
}

fn both(phones: [&str; 2]) -> Result<[Observed; 2], String> {
    let scratch = repo::scratch()?;
    let time = now_ms().to_string();
    let started = phones.map(|phone| {
        let found = scratch.0.join(format!("{phone}.json"));
        let child = std::env::current_exe().and_then(|astral| {
            Command::new(astral)
                .args(["parity", "observe", phone, &time])
                .arg(&found)
                .spawn()
        });
        (phone, found, child)
    });

    let read = |(phone, found, child): (&str, std::path::PathBuf, std::io::Result<_>)| {
        let mut child: std::process::Child = child.map_err(|error| format!("{phone}: {error}"))?;
        let status = child.wait().map_err(|error| format!("{phone}: {error}"))?;

        if !status.success() {
            return Err(format!("the {phone} phone failed: {status}"));
        }

        let bytes = std::fs::read(&found).map_err(|error| format!("{phone}: {error}"))?;
        serde_json::from_slice(&bytes).map_err(|error| format!("{phone}: {error}"))
    };

    let [first, second] = started;

    Ok([read(first)?, read(second)?])
}

/// What each addon did on only one of the two phones.
pub fn word_problems(english: &Observed, other: &Observed) -> Vec<String> {
    let nothing = BTreeSet::new();

    english
        .did
        .keys()
        .chain(other.did.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .flat_map(|owner| {
            let before = english.did.get(owner).unwrap_or(&nothing);
            let after = other.did.get(owner).unwrap_or(&nothing);
            let lost = before
                .difference(after)
                .map(move |what| format!("{owner} only with English words: {what}"));
            let gained = after
                .difference(before)
                .map(move |what| format!("{owner} only with other words: {what}"));

            lost.chain(gained).collect::<Vec<_>>()
        })
        .collect()
}

fn counted(lines: &[String]) -> BTreeMap<&str, i64> {
    let mut counts = BTreeMap::new();

    for line in lines {
        *counts.entry(line.as_str()).or_default() += 1;
    }

    counts
}

/// What a screen has more or less of after every addon ran and was turned off, compared with a phone that never had one.
pub fn leftovers(bare: &Observed, off: &Observed) -> Vec<(String, String)> {
    let mut found = Vec::new();

    for (route, before) in &bare.screens {
        let mut difference = counted(before);
        let after = off
            .screens
            .get(route)
            .map(Vec::as_slice)
            .unwrap_or_default();

        for line in difference.values_mut() {
            *line = -*line;
        }

        for (line, count) in counted(after) {
            *difference.entry(line).or_default() += count;
        }

        found.extend(
            difference
                .into_iter()
                .filter(|(_, count)| *count != 0)
                .map(|(line, count)| (route.clone(), format!("{count:+} {line}"))),
        );
    }

    found
}

fn verdict(what: &str, problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        println!("{what}: none");
        return Ok(());
    }

    let shown = problems.iter().take(REPORTED).cloned();
    let more = problems.len().saturating_sub(REPORTED);
    let rest = (more > 0).then(|| format!("and {more} more"));
    let lines: Vec<String> = shown.chain(rest).collect();

    Err(format!("{what}:\n{}", lines.join("\n")))
}

fn differing_words() -> Result<Vec<String>, String> {
    let [english, other] = both(AT_FIRST)?;

    Ok(word_problems(&english, &other))
}

/// A busy computer shows an addon's work late, so only a difference that two looks agree on counts.
pub fn check_words() -> Result<(), String> {
    let mut problems = differing_words()?;

    if !problems.is_empty() {
        let again = differing_words()?;
        problems.retain(|problem| again.contains(problem));
    }

    verdict("addons that depend on Discord's language", &problems)
}

pub fn check_leftovers() -> Result<(), String> {
    let accepted: Accepted = match std::fs::read_to_string(ACCEPTED) {
        Ok(text) => toml::from_str(&text).map_err(|error| format!("{ACCEPTED}: {error}"))?,
        Err(_) => Accepted::default(),
    };

    let [bare, off] = both([BARE, TURNED_OFF])?;
    let problems: Vec<String> = leftovers(&bare, &off)
        .into_iter()
        .filter(|(route, line)| {
            !accepted
                .leftover
                .iter()
                .any(|known| known.screen == *route && line.contains(&known.contains))
        })
        .map(|(route, line)| format!("{route}: {line}"))
        .collect();

    verdict("left behind by addons that were turned off", &problems)
}

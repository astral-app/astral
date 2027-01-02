use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::parity::{Accepted, Controls};

pub type Scores = BTreeMap<String, BTreeMap<String, f64>>;
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Walked {
    #[serde(default)]
    pub shows: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsimulated: Vec<String>,
    #[serde(default)]
    pub errors: BTreeMap<String, usize>,
}

pub type Pending = BTreeMap<String, Vec<String>>;

const HEAD: &str = "---
title: 'Studio parity'
description: 'How closely the studio matches Discord on a phone.'
icon: 'check'
---

The studio's phone plays the same scenarios as a real one, and `astral parity` compares every node both of them draw. A pull request that lowers a score fails. This page is written by `astral parity --update`.

";

const PLUGINS_INTRO: &str = "## Plugins

Every plugin runs on astral's real core while the phone opens each of its screens. **Runs** means that it keeps running and logs no error. **Seen on screen** means that it also made or changed something there with its default settings; many plugins only do so after a press, a setting or an event. **Not simulated** names what a plugin calls that the studio's phone can't do, so that part needs a real phone.

";

const AREAS: [(&str, &str); 8] = [
    ("answered", "Controls that respond when pressed"),
    ("drawn", "Controls Discord names that a screen draws"),
    ("astral", "Addon nodes, iPhone"),
    ("discord", "Discord's nodes, iPhone"),
    ("astral-android", "Addon nodes, Android"),
    ("discord-android", "Discord's nodes, Android"),
    ("walked", "Plugins that run on every screen, iPhone"),
    (
        "walked-android",
        "Plugins that run on every screen, Android",
    ),
];

fn sentence(name: &str) -> String {
    sentence_start(&name.replace('-', " "))
}

fn area_name(area: &str) -> &str {
    AREAS
        .iter()
        .find(|(id, _)| *id == area)
        .map_or(area, |(_, name)| name)
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn table<const COLUMNS: usize>(
    page: &mut String,
    head: [&str; COLUMNS],
    rows: &[[String; COLUMNS]],
) {
    let _ = write!(
        page,
        "| {} |\n|{}\n",
        head.join(" | "),
        " --- |".repeat(COLUMNS)
    );

    for row in rows {
        let _ = writeln!(
            page,
            "| {} |",
            row.each_ref().map(|text| cell(text)).join(" | ")
        );
    }

    page.push('\n');
}

fn by_reason(reasons: &BTreeMap<String, String>) -> BTreeMap<&str, Vec<String>> {
    let mut grouped: BTreeMap<&str, Vec<String>> = BTreeMap::new();

    for (control, reason) in reasons {
        grouped
            .entry(reason)
            .or_default()
            .push(format!("`{control}`"));
    }

    grouped
}

fn left_out(page: &mut String, title: &str, reasons: &BTreeMap<String, String>) {
    let _ = write!(page, "### {title}\n\n");

    for (reason, controls) in by_reason(reasons) {
        let _ = writeln!(
            page,
            "- {}: {}",
            sentence_start(reason),
            controls.join(", ")
        );
    }

    page.push('\n');
}

fn not_built(page: &mut String, pending: &Pending) {
    if pending.is_empty() {
        return;
    }

    page.push_str("## Not built yet\n\nPressing one of these does nothing in the studio and says so in the log.\n\n");

    for (route, controls) in pending {
        let named: Vec<String> = controls.iter().map(|name| format!("`{name}`")).collect();
        let _ = writeln!(page, "- On `{route}`: {}", named.join(", "));
    }
}

fn sentence_start(text: &str) -> String {
    let mut letters = text.chars();

    letters
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
        .unwrap_or_default()
}

fn verdict(errors: Option<&usize>) -> String {
    match errors {
        Some(0) => "Runs".into(),
        Some(1) => "1 error".into(),
        Some(count) => format!("{count} errors"),
        None => "Not checked".into(),
    }
}

pub fn page(
    scores: &Scores,
    plugins: &BTreeMap<String, Walked>,
    names: &BTreeMap<String, String>,
    accepted: &Accepted,
    controls: &Controls,
    pending: &Pending,
) -> String {
    let mut page = HEAD.to_owned();
    let areas: Vec<[String; 3]> = scores
        .iter()
        .flat_map(|(name, areas)| {
            areas.iter().map(move |(area, percent)| {
                [
                    sentence(name),
                    area_name(area).to_owned(),
                    format!("{percent} %"),
                ]
            })
        })
        .collect();
    page.push_str("## Scores\n\n");
    table(&mut page, ["Scenario", "Compared", "Same"], &areas);

    let mut rows: Vec<[String; 5]> = plugins
        .iter()
        .map(|(id, walked)| {
            [
                names.get(id).unwrap_or(id).clone(),
                verdict(walked.errors.get("iphone")),
                verdict(walked.errors.get("android")),
                if walked.shows { "Yes" } else { "No" }.into(),
                if walked.unsimulated.is_empty() {
                    "None".into()
                } else {
                    walked
                        .unsimulated
                        .iter()
                        .map(|call| format!("`{call}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                },
            ]
        })
        .collect();
    rows.sort_by_key(|row| row[0].to_lowercase());
    page.push_str(PLUGINS_INTRO);
    table(
        &mut page,
        [
            "Plugin",
            "iPhone",
            "Android",
            "Seen on screen",
            "Not simulated",
        ],
        &rows,
    );

    let differences: Vec<[String; 4]> = accepted
        .difference
        .iter()
        .map(|found| {
            [
                format!("`{}`", found.control),
                found.property.clone().unwrap_or_else(|| "all".into()),
                found.reason.clone(),
                found.recorded_before.as_deref().map_or_else(
                    || "It is fixed".into(),
                    |version| format!("The phone is recorded with astral {version} or later"),
                ),
            ]
        })
        .collect();
    page.push_str("## Accepted differences\n\n`astral parity` fails when nothing needs one of these any more, and the ones that wait for a new recording stop counting once there is one.\n\n");
    table(
        &mut page,
        ["Control", "Property", "Reason", "Accepted until"],
        &differences,
    );
    page.push_str("## Left out\n\n");
    left_out(&mut page, "Controls that do nothing", &controls.unanswered);
    left_out(&mut page, "Controls no screen draws", &controls.left_out);
    not_built(&mut page, pending);

    page.trim_end().to_owned() + "\n"
}

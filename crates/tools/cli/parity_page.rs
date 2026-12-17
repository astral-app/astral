use std::collections::BTreeMap;
use std::fmt::Write;

use crate::parity::{Accepted, Controls};

pub type Scores = BTreeMap<String, BTreeMap<String, f64>>;
pub type Pending = BTreeMap<String, Vec<String>>;

const HEAD: &str = "---
title: 'Studio parity'
description: 'How closely the studio matches Discord on a phone.'
icon: 'check'
---

The studio's phone plays the same scenarios as a real one, and `astral parity` compares every node both of them draw. A pull request that lowers a score fails. This page is written by `astral parity --update`.

";

const PLUGINS_INTRO: &str = "## Plugins

Every plugin runs on astral's real core while the phone opens each of its screens. A plugin works when it keeps running and logs no error.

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

fn table(page: &mut String, head: [&str; 3], rows: &[[String; 3]]) {
    let _ = write!(page, "| {} |\n| --- | --- | --- |\n", head.join(" | "));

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
        Some(0) => "Works".into(),
        Some(1) => "1 error".into(),
        Some(count) => format!("{count} errors"),
        None => "Not checked".into(),
    }
}

pub fn page(
    scores: &Scores,
    plugins: &BTreeMap<String, BTreeMap<String, usize>>,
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

    let mut rows: Vec<[String; 3]> = plugins
        .iter()
        .map(|(id, errors)| {
            [
                names.get(id).unwrap_or(id).clone(),
                verdict(errors.get("iphone")),
                verdict(errors.get("android")),
            ]
        })
        .collect();
    rows.sort_by_key(|row| row[0].to_lowercase());
    page.push_str(PLUGINS_INTRO);
    table(&mut page, ["Plugin", "iPhone", "Android"], &rows);

    let differences: Vec<[String; 3]> = accepted
        .difference
        .iter()
        .map(|found| {
            [
                format!("`{}`", found.control),
                found.property.clone().unwrap_or_else(|| "all".into()),
                found.reason.clone(),
            ]
        })
        .collect();
    page.push_str("## Accepted differences\n\n");
    table(&mut page, ["Control", "Property", "Reason"], &differences);
    page.push_str("## Left out\n\n");
    left_out(&mut page, "Controls that do nothing", &controls.unanswered);
    left_out(&mut page, "Controls no screen draws", &controls.left_out);
    not_built(&mut page, pending);

    page.trim_end().to_owned() + "\n"
}

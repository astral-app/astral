use serde::Deserialize;

use crate::lint::{Problem, Severity};

const REGISTRARS: [(&str, &str); 11] = [
    ("decorate", "astral.ui.decorate("),
    ("relabel", "astral.ui.relabel("),
    ("style_text", "astral.ui.style_text("),
    ("style_sheets", "astral.ui.style_sheets("),
    ("message.action", "astral.ui.message_action("),
    ("menu.action", "astral.ui.menu_action("),
    ("command", "astral.commands.register"),
    ("bus", "astral.bus.on("),
    ("on_setting", "astral.settings.on_change("),
    ("sheet", "astral.ui.sheet("),
    ("confirm", "astral.ui.confirm("),
];
const EVENT_REGISTRAR: &str = "astral.events.on(";

#[derive(Deserialize)]
pub struct StageCost {
    pub stage: String,
    pub runs: u64,
    pub total_ms: f64,
    pub worst_ms: f64,
}

fn pascal(value: &str) -> String {
    value
        .split(['.', '_'])
        .map(|part| {
            let mut characters = part.chars();
            characters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(characters).collect()
            })
        })
        .collect()
}

fn names_member(line: &str, member: &str) -> bool {
    line.match_indices(member).any(|(at, _)| {
        !line[at + member.len()..].starts_with(|next: char| next.is_ascii_alphanumeric())
    })
}

fn event_line(lines: &[&str], stage: &str) -> Option<usize> {
    let quoted = [format!("\"{stage}\""), format!("'{stage}'")];
    let member = format!("Event.{}", pascal(stage));

    lines.iter().position(|line| {
        line.contains(EVENT_REGISTRAR)
            && (quoted.iter().any(|text| line.contains(text.as_str()))
                || names_member(line, &member))
    })
}

fn registration_line(lines: &[&str], stage: &str) -> Option<usize> {
    if stage == "start" {
        return Some(0);
    }

    match REGISTRARS.iter().find(|(known, _)| *known == stage) {
        Some((_, registrar)) => lines.iter().position(|line| line.contains(registrar)),
        None => event_line(lines, stage),
    }
}

fn milliseconds(value: f64) -> String {
    if value < 0.1 {
        format!("{:.0} µs", value * 1000.0)
    } else {
        format!("{value:.2} ms")
    }
}

fn hint(cost: &StageCost) -> String {
    let runs = if cost.runs == 1 {
        "1 run".to_owned()
    } else {
        format!("{} runs", cost.runs)
    };
    let average = cost.total_ms / cost.runs.max(1) as f64;

    format!(
        "{}: {runs} in the phone, {} on average, {} at worst",
        cost.stage,
        milliseconds(average),
        milliseconds(cost.worst_ms)
    )
}

pub fn cost_hints(source: &str, costs: &[StageCost]) -> Vec<Problem> {
    let lines: Vec<&str> = source.lines().collect();

    costs
        .iter()
        .filter(|cost| cost.runs > 0)
        .filter_map(|cost| {
            Some(Problem {
                line: registration_line(&lines, &cost.stage)? + 1,
                severity: Severity::Info,
                message: hint(cost),
            })
        })
        .collect()
}

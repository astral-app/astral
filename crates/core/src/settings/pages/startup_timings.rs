use std::time::Duration;

use super::{ROW_INFO, ROW_LINK, ROW_TIMELINE, page, row, section};
use crate::settings::model::{Page, Row};

use crate::support::trace::{self, Phase};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "startup-timings";
const SHORTEST: Duration = Duration::from_millis(1);
const TIMELINE_SCALE: f64 = 1000.0;
const MAX_ROWS: usize = 40;

#[optimize(size)]
fn millis(duration: Duration) -> String {
    format!("{} ms", duration.as_millis())
}

#[optimize(size)]
fn share(part: Duration, total: Duration) -> i64 {
    if total.is_zero() {
        return 0;
    }

    ((part.as_secs_f64() / total.as_secs_f64()) * TIMELINE_SCALE).round() as i64
}

#[optimize(size)]
pub fn span(phase: &Phase, total: Duration) -> (i64, i64) {
    (
        share(phase.start, total),
        share(phase.duration, total).max(1),
    )
}

#[optimize(size)]
pub fn timeline(phases: &[Phase]) -> Vec<Phase> {
    let mut seen_marks = Vec::new();

    trace::outermost(phases, SHORTEST)
        .into_iter()
        .filter(|phase| {
            if !phase.duration.is_zero() {
                return true;
            }

            let first = !seen_marks.contains(&phase.name);
            seen_marks.push(phase.name.clone());
            first
        })
        .take(MAX_ROWS)
        .collect()
}

#[optimize(size)]
fn total(phases: &[Phase]) -> Duration {
    phases
        .iter()
        .map(|phase| phase.start + phase.duration)
        .max()
        .unwrap_or_default()
}

#[optimize(size)]
fn phase_row(index: usize, phase: &Phase, total: Duration) -> Row {
    let key = format!("startup-phase.{index}");

    if phase.duration.is_zero() {
        return row(&key, &phase.name, "res://ic_mana_circle_check", ROW_INFO).subtitle(tr_with(
            "ASTRAL_STARTUP_TIMINGS_AT",
            &[("time", millis(phase.start))],
        ));
    }

    let (start, length) = span(phase, total);

    row(&key, &phase.name, "", ROW_TIMELINE)
        .subtitle(tr_with(
            "ASTRAL_STARTUP_TIMINGS_STARTS",
            &[("start", millis(phase.start))],
        ))
        .detail(millis(phase.duration))
        .stepper(start, length)
}

#[optimize(size)]
pub fn link_row() -> Row {
    let phases = timeline(&trace::recorded_phases());
    let link = row(
        ROUTE,
        tr("ASTRAL_STARTUP_TIMINGS"),
        "res://ic_mana_clock",
        ROW_LINK,
    );

    if phases.is_empty() {
        link
    } else {
        link.detail(millis(total(&phases)))
    }
}

#[optimize(size)]
pub fn startup_timings_page() -> Page {
    let phases = timeline(&trace::recorded_phases());
    let total = total(&phases);
    let mut rows: Vec<Row> = phases
        .iter()
        .enumerate()
        .map(|(index, phase)| phase_row(index, phase, total))
        .collect();

    if rows.is_empty() {
        rows.push(row(
            "startup-empty",
            tr("ASTRAL_STARTUP_TIMINGS_EMPTY"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }

    let title = tr_with("ASTRAL_STARTUP_TIMINGS_TOTAL", &[("time", millis(total))]);

    page(tr("ASTRAL_STARTUP_TIMINGS"), vec![section(&title, rows)])
}

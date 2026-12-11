use std::time::Duration;

use serde_json::{Value, json};

use super::{ROW_INFO, ROW_LINK, page, row, section, with};

use crate::support::trace::{self, Phase};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "startup-timings";
const SHORTEST: Duration = Duration::from_millis(1);
const BAR_COLUMNS: usize = 20;
const MAX_ROWS: usize = 40;
const ELAPSED: char = '\u{2591}';
const BUSY: char = '\u{2588}';

#[optimize(size)]
fn millis(duration: Duration) -> String {
    format!("{} ms", duration.as_millis())
}

#[optimize(size)]
fn columns(part: Duration, total: Duration) -> usize {
    if total.is_zero() {
        return 0;
    }

    ((part.as_secs_f64() / total.as_secs_f64()) * BAR_COLUMNS as f64).round() as usize
}

#[optimize(size)]
pub fn bar(phase: &Phase, total: Duration) -> String {
    let offset = columns(phase.start, total).min(BAR_COLUMNS - 1);
    let length = columns(phase.duration, total).clamp(1, BAR_COLUMNS - offset);
    let rest = BAR_COLUMNS - offset - length;

    [(ELAPSED, offset), (BUSY, length), (ELAPSED, rest)]
        .iter()
        .flat_map(|(glyph, count)| std::iter::repeat_n(*glyph, *count))
        .collect()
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
fn phase_row(index: usize, phase: &Phase, total: Duration) -> Value {
    let subtitle = if phase.duration.is_zero() {
        tr_with(
            "ASTRAL_STARTUP_TIMINGS_AT",
            &[("time", millis(phase.start))],
        )
    } else {
        format!(
            "{}\n{}",
            tr_with(
                "ASTRAL_STARTUP_TIMINGS_SPAN",
                &[
                    ("start", millis(phase.start)),
                    ("duration", millis(phase.duration))
                ],
            ),
            bar(phase, total)
        )
    };
    let icon = if phase.duration.is_zero() {
        "res://ic_mana_circle_check"
    } else {
        "res://ic_mana_clock"
    };

    with(
        row(
            &format!("startup-phase.{index}"),
            &phase.name,
            icon,
            ROW_INFO,
        ),
        json!({"subtitle": subtitle}),
    )
}

#[optimize(size)]
pub fn link_row() -> Value {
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
        with(link, json!({"detail": millis(total(&phases))}))
    }
}

#[optimize(size)]
pub fn startup_timings_page() -> Value {
    let phases = timeline(&trace::recorded_phases());
    let total = total(&phases);
    let mut rows: Vec<Value> = phases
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

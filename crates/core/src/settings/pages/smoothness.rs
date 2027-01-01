use std::time::Duration;

use super::{ROW_INFO, ROW_LINK, page, row, section};
use crate::diagnostics::frame_blame::{self, Smoothness};
use crate::settings::model::{Page, Row};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "scrolling";
const MOST_ADDONS: usize = 10;

fn millis(duration: Duration) -> String {
    format!("{} ms", duration.as_millis())
}

fn percent(smoothness: &Smoothness) -> String {
    tr_with(
        "ASTRAL_SCROLLING_LATE",
        &[("percent", format!("{:.1}", smoothness.late_percent()))],
    )
}

#[optimize(size)]
pub fn link_row() -> Row {
    let smoothness = frame_blame::smoothness();
    let link = row(
        ROUTE,
        tr("ASTRAL_SCROLLING"),
        "res://ic_mana_clock",
        ROW_LINK,
    );

    if smoothness.frames == 0 {
        link
    } else {
        link.detail(percent(&smoothness))
    }
}

#[optimize(size)]
fn addon_row(identifier: &str, time: Duration, frames: u64) -> Row {
    row(
        &format!("scrolling.{identifier}"),
        &crate::app::recovery::addon_name(identifier),
        "",
        ROW_INFO,
    )
    .subtitle(tr_with(
        "ASTRAL_SCROLLING_ADDON",
        &[("frames", frames.to_string())],
    ))
    .detail(millis(time))
}

#[optimize(size)]
pub fn model() -> Page {
    let smoothness = frame_blame::smoothness();

    if smoothness.frames == 0 {
        let empty = row(
            "scrolling-empty",
            tr("ASTRAL_SCROLLING_EMPTY"),
            "res://ic_mana_clock",
            ROW_INFO,
        );
        return page(tr("ASTRAL_SCROLLING"), vec![section("", vec![empty])]);
    }

    let frames = row(
        "scrolling-frames",
        tr("ASTRAL_SCROLLING_FRAMES"),
        "",
        ROW_INFO,
    )
    .subtitle(tr_with(
        "ASTRAL_SCROLLING_FRAMES_OF",
        &[
            ("late", smoothness.late.to_string()),
            ("frames", smoothness.frames.to_string()),
            ("seconds", smoothness.scrolled.as_secs().to_string()),
        ],
    ))
    .detail(percent(&smoothness));
    let longest = row(
        "scrolling-longest",
        tr("ASTRAL_SCROLLING_LONGEST"),
        "",
        ROW_INFO,
    )
    .detail(millis(smoothness.longest));
    let mut sections = vec![section(tr("ASTRAL_SCROLLING_SINCE"), vec![frames, longest])];
    let addons: Vec<Row> = smoothness
        .culprits
        .iter()
        .take(MOST_ADDONS)
        .map(|(identifier, time, frames)| addon_row(identifier, *time, *frames))
        .collect();

    if !addons.is_empty() {
        sections.push(section(tr("ASTRAL_SCROLLING_ADDONS"), addons));
    }

    page(tr("ASTRAL_SCROLLING"), sections)
}

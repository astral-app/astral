//! Bundles in Settings: a switch that uses every part at once, and a page with the parts and an uninstall row.

use serde_json::{Value, json};

use super::{
    ROW_DANGER, ROW_LINK, ROW_SWITCH, array, author_avatars, author_names, flag, host, host_list,
    page, row, section, string,
};

use crate::plugins::listing_texts;
use crate::settings::model::{Card, Empty, Page, Row};
use crate::support::translations::{tr, tr_with};

pub(super) const PACK: &str = "bundle";
pub(super) const ICON: &str = "res://ic_mana_magic_wand";
pub(super) const ROUTE: &str = "bundle:";
pub(super) const MORE: &str = "more.pack.bundle.";
const USE: &str = "use";
const PART: &str = "part.";
const UNINSTALL: &str = "uninstall";

const PARTS: [(&str, &str, &str); 6] = [
    (
        "theme",
        "ASTRAL_BUNDLE_THEME",
        "res://ic_mana_paint_palette",
    ),
    ("icon-pack", "ASTRAL_BUNDLE_ICONS", "res://ic_mana_image"),
    (
        "emoji-pack",
        "ASTRAL_BUNDLE_EMOJI",
        "res://ic_mana_reaction",
    ),
    ("font-pack", "ASTRAL_BUNDLE_FONT", "res://ic_mana_letters"),
    (
        "sound-pack",
        "ASTRAL_BUNDLE_SOUNDS",
        "res://ic_mana_soundboard",
    ),
    ("shader", "ASTRAL_BUNDLE_SHADER", "res://ic_mana_sparkles"),
];

#[optimize(size)]
fn found(identifier: &str) -> Option<Value> {
    host_list("bundles")
        .into_iter()
        .find(|bundle| string(bundle, "id") == identifier)
}

#[optimize(size)]
fn holds(bundle: &Value, list: &str, part: &str) -> bool {
    array(bundle, list).iter().any(|held| held == part)
}

#[optimize(size)]
fn part_names(bundle: &Value) -> String {
    PARTS
        .iter()
        .filter(|(part, _, _)| holds(bundle, "parts", part))
        .map(|(_, name, _)| tr(name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Says on a theme's or pack's own page which bundle brought it.
#[optimize(size)]
pub(super) fn part_label(pack: &Value) -> String {
    match string(pack, "bundle") {
        name if name.is_empty() => name,
        name => tr_with("ASTRAL_BUNDLE_PART", &[("name", name)]),
    }
}

#[optimize(size)]
pub(super) fn card(bundle: &Value) -> Card {
    Card {
        key: format!("pack.{PACK}.{}", string(bundle, "id")),
        title: listing_texts::name(bundle),
        authors: author_names(bundle),
        avatars: author_avatars(bundle),
        description: listing_texts::description(bundle),
        version: format!("v{} · {}", string(bundle, "version"), part_names(bundle)),
        icon: ICON.to_owned(),
        on: flag(bundle, "applied"),
        ..Card::default()
    }
}

#[optimize(size)]
pub(super) fn toggle(identifier: &str) {
    let applied = found(identifier).is_some_and(|bundle| flag(&bundle, "applied"));
    let method = if applied { "stopBundle" } else { "applyBundle" };

    host(method, &json!([identifier]));
}

#[optimize(size)]
fn part_row(bundle: &Value, (part, name, icon): (&str, &'static str, &str)) -> Row {
    let state = if holds(bundle, "used", part) {
        "ASTRAL_BUNDLE_IN_USE"
    } else {
        "ASTRAL_BUNDLE_NOT_IN_USE"
    };

    row(&format!("{PART}{part}"), tr(name), icon, ROW_LINK).detail(tr(state))
}

#[optimize(size)]
fn missing() -> Page {
    let mut result = page(tr("ASTRAL_BUNDLE"), Vec::new());
    result.empty = Some(Empty {
        icon: ICON.to_owned(),
        body: tr("ASTRAL_BUNDLE_GONE").to_owned(),
        ..Empty::default()
    });

    result
}

#[optimize(size)]
pub(super) fn model(identifier: &str) -> Page {
    let Some(bundle) = found(identifier) else {
        return missing();
    };

    let parts = PARTS
        .into_iter()
        .filter(|(part, _, _)| holds(&bundle, "parts", part))
        .map(|part| part_row(&bundle, part))
        .collect();

    let mut sections = vec![
        section(
            "",
            vec![
                row(USE, tr("ASTRAL_BUNDLE_USE"), ICON, ROW_SWITCH)
                    .subtitle(tr("ASTRAL_BUNDLE_USE_SUBTITLE"))
                    .on(flag(&bundle, "applied")),
            ],
        ),
        section(tr("ASTRAL_BUNDLE_PARTS"), parts),
    ];

    if super::catalog_package(PACK, identifier).is_some() {
        sections.push(section(
            "",
            vec![crate::settings::listing_page::copy_link_row()],
        ));
    }

    if !flag(&bundle, "bundled") {
        sections.push(section(
            tr("ASTRAL_MANAGE"),
            vec![
                row(
                    UNINSTALL,
                    tr("ASTRAL_UNINSTALL"),
                    "res://ic_mana_trash",
                    ROW_DANGER,
                )
                .subtitle(tr("ASTRAL_BUNDLE_UNINSTALL_SUBTITLE")),
            ],
        ));
    }

    page(&listing_texts::name(&bundle), sections)
}

#[optimize(size)]
fn show_kind(part: &str) -> Option<String> {
    let kind = super::DESIGN_KINDS
        .iter()
        .find(|kind| kind.market == part)?;
    *super::DESIGN_KIND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = kind.tab.to_owned();

    Some("..".into())
}

#[optimize(size)]
pub(super) fn action(identifier: &str, key: &str) -> Option<String> {
    if let Some(part) = key.strip_prefix(PART) {
        return show_kind(part);
    }

    match key {
        "switch.use" => {
            toggle(identifier);
            None
        }
        crate::settings::listing_page::COPY_LINK => {
            crate::app::links::copy_site_link(identifier);
            None
        }
        UNINSTALL => {
            host("uninstallBundle", &json!([identifier]));
            Some("..".into())
        }
        _ => None,
    }
}

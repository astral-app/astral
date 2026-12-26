use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::state::{App, DEFAULT_PACK, PackKind};
use super::{own_themes, select_pack, theme, theme_schedule};
use crate::plugins::bundles::{installed, is_part, text};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Theme,
    Pack(PackKind),
}

const PARTS: [Part; 6] = [
    Part::Theme,
    Part::Pack(PackKind::Icons),
    Part::Pack(PackKind::Emoji),
    Part::Pack(PackKind::Fonts),
    Part::Pack(PackKind::Sounds),
    Part::Pack(PackKind::Shaders),
];

impl Part {
    fn key(self) -> &'static str {
        match self {
            Part::Theme => "theme",
            Part::Pack(kind) => kind.setting(),
        }
    }

    fn listed(self, current: &App) -> Vec<Value> {
        match self {
            Part::Theme => own_themes::installed(current),
            Part::Pack(kind) => current.packs(kind).as_array().cloned().unwrap_or_default(),
        }
    }

    fn active(self, current: &App) -> String {
        match self {
            Part::Theme => theme::active(current),
            Part::Pack(kind) => current.active_pack(kind),
        }
    }

    fn show(self, current: &App, identifier: &str) {
        match self {
            Part::Theme => theme::apply(current, identifier),
            Part::Pack(kind) => {
                select_pack(current, kind, identifier);
            }
        }
    }

    fn choose(self, current: &App, identifier: &str) {
        self.show(current, identifier);

        if self == Part::Theme {
            theme_schedule::remember(current, identifier);
        }
    }

    fn reset(self, current: &App) {
        self.choose(current, DEFAULT_PACK);
    }

    /// The bundles that give this part. One does not while an addon installed on its own has the same id.
    fn sources(self, current: &App) -> Vec<String> {
        self.listed(current)
            .iter()
            .filter(|entry| is_part(entry))
            .map(|entry| text(entry, "id"))
            .collect()
    }

    fn is_from(self, current: &App, identifier: &str) -> bool {
        self.sources(current)
            .iter()
            .any(|source| source == identifier)
    }
}

/// A part's state, read once for every bundle, since listing a kind reads all of its files.
struct Offer {
    part: Part,
    sources: Vec<String>,
    active: String,
}

fn offers(current: &App) -> Vec<Offer> {
    PARTS
        .into_iter()
        .map(|part| Offer {
            part,
            sources: part.sources(current),
            active: part.active(current),
        })
        .collect()
}

fn parts_of(current: &App, identifier: &str) -> Vec<Part> {
    PARTS
        .into_iter()
        .filter(|part| part.is_from(current, identifier))
        .collect()
}

fn active_parts(current: &App, identifier: &str) -> Vec<Part> {
    parts_of(current, identifier)
        .into_iter()
        .filter(|part| part.active(current) == identifier)
        .collect()
}

/// The installed bundles, each with the parts it gives, those in use, and whether that is all of them.
pub fn list(current: &App) -> Value {
    let found = installed(current.state.as_bytes(), current.resources.as_bytes());
    let offers = offers(current);

    found
        .into_iter()
        .map(|bundle| {
            let mut entry = bundle.manifest;
            let identifier = text(&entry, "id");
            let parts: Vec<&Offer> = offers
                .iter()
                .filter(|offer| offer.sources.contains(&identifier))
                .collect();
            let used: Vec<&Offer> = parts
                .iter()
                .copied()
                .filter(|offer| offer.active == identifier)
                .collect();

            let keys = |offers: &[&Offer]| {
                json!(
                    offers
                        .iter()
                        .map(|offer| offer.part.key())
                        .collect::<Vec<_>>()
                )
            };

            entry["applied"] = json!(!parts.is_empty() && parts.len() == used.len());
            entry["parts"] = keys(&parts);
            entry["used"] = keys(&used);
            entry["directory"] = json!(String::from_utf8_lossy(&bundle.directory));
            entry["bundled"] = json!(bundle.bundled);
            entry
        })
        .collect()
}

pub fn apply(current: &App, identifier: &str) -> bool {
    let parts = parts_of(current, identifier);

    for part in &parts {
        part.choose(current, identifier);
    }

    super::refresh_settings();
    !parts.is_empty()
}

pub fn stop(current: &App, identifier: &str) {
    for part in active_parts(current, identifier) {
        part.reset(current);
    }

    super::refresh_settings();
}

pub fn uninstall(current: &App, identifier: &str) -> bool {
    let Some(bundle) = installed(current.state.as_bytes(), &[])
        .into_iter()
        .find(|bundle| text(&bundle.manifest, "id") == identifier)
    else {
        return false;
    };

    if Part::Theme.is_from(current, identifier) {
        theme_schedule::forget(current, identifier);
    }

    stop(current, identifier);
    let removed =
        std::fs::remove_dir_all(String::from_utf8_lossy(&bundle.directory).as_ref()).is_ok();
    current.invalidate_packs();
    crate::plugins::signers::uninstalled(&crate::plugins::signers::addon_name(
        astral_sync_format::BUNDLES,
        identifier,
    ));
    super::cloud::addon_uninstalled(astral_sync_format::BUNDLES, identifier);
    super::cloud::local_changed();
    crate::lua::host::emit_event("addons.change");
    super::refresh_settings();
    removed
}

/// Draws an updated bundle's active parts again, and resets those the new version no longer has.
pub fn updated(current: &App, identifier: &str) {
    current.invalidate_packs();

    if own_themes::listed(current, identifier).is_none() {
        theme_schedule::forget(current, identifier);
    }

    for part in PARTS {
        if part.active(current) != identifier {
            continue;
        }

        if part.is_from(current, identifier) {
            part.show(current, identifier);
        } else if !part
            .listed(current)
            .iter()
            .any(|entry| text(entry, "id") == identifier)
        {
            part.reset(current);
        }
    }
}

/// The parts in use for sync. A theme that a day and night schedule picks says nothing about what the user chose.
pub fn used(current: &App) -> BTreeMap<String, String> {
    PARTS
        .into_iter()
        .filter(|part| *part != Part::Theme || !theme_schedule::enabled(current))
        .filter_map(|part| {
            let active = part.active(current);

            part.is_from(current, &active)
                .then(|| (part.key().to_owned(), active))
        })
        .collect()
}

/// Shows the parts another device uses, and says whether this device has the bundles for all of them.
pub fn follow(current: &App, wanted: &BTreeMap<String, String>) -> bool {
    let mut complete = true;

    for part in PARTS {
        if part == Part::Theme && theme_schedule::enabled(current) {
            continue;
        }

        let active = part.active(current);

        match wanted.get(part.key()) {
            Some(identifier) if *identifier == active => {}
            Some(identifier) if part.is_from(current, identifier) => {
                part.show(current, identifier);
            }
            Some(_) => complete = false,
            None if part.is_from(current, &active) => part.show(current, DEFAULT_PACK),
            None => {}
        }
    }

    complete
}

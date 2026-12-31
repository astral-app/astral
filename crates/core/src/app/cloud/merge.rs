use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub use astral_sync_format::{Bucket, Document, Install, KINDS, KindDocument};

use astral_sync_format::{BUNDLES, CORE_BUCKET, settle_store, stays_on_device, used_parts};

pub type RemovedAddons = BTreeSet<(String, String)>;

const THEMES: &str = "themes";
const THEME_SCHEDULE: &str = "theme-schedule";
const FEWEST_MASS_REMOVALS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Install {
        kind: String,
        install: Install,
    },
    Delete {
        kind: String,
        id: String,
    },
    SetEnabled {
        kind: String,
        id: String,
        enabled: bool,
    },
    Apply {
        kind: String,
        id: Option<String>,
    },
    SetSetting {
        store: String,
        key: String,
        value: Option<Value>,
    },
    SetStorage {
        plugin: String,
        key: String,
        value: Option<Value>,
    },
    SetTheme {
        id: String,
        theme: Option<Value>,
    },
}

impl Action {
    /// When to run it. The theme schedule is settled before anything is applied, since a bundle's theme waits for
    /// it, and bundles come after the kinds whose own addon would otherwise replace their parts.
    pub fn order(&self) -> u8 {
        match self {
            Action::Install { .. } => 0,
            Action::Delete { .. } => 1,
            Action::SetEnabled { .. } | Action::SetTheme { .. } => 2,
            Action::SetSetting { store, key, .. }
                if store == CORE_BUCKET && key == THEME_SCHEDULE =>
            {
                2
            }
            Action::Apply { kind, .. } if kind == BUNDLES => 4,
            Action::Apply { .. } => 3,
            Action::SetSetting { .. } => 5,
            Action::SetStorage { .. } => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    Merge,
    Pull,
    Push,
}

#[derive(Debug, PartialEq)]
pub struct Merged {
    pub document: Document,
    pub actions: Vec<Action>,
}

struct MergedValue<T> {
    value: T,
    pull: bool,
}

fn merge_value<T: PartialEq + Clone>(base: &T, local: &T, remote: &T) -> MergedValue<T> {
    if remote == base {
        return MergedValue {
            value: local.clone(),
            pull: false,
        };
    }

    MergedValue {
        value: remote.clone(),
        pull: remote != local,
    }
}

fn by_id(installs: &[Install]) -> BTreeMap<&str, &Install> {
    installs
        .iter()
        .map(|install| (install.id.as_str(), install))
        .collect()
}

fn ordered_ids<'a>(local: &'a [Install], remote: &'a [Install]) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();

    local
        .iter()
        .chain(remote)
        .map(|install| install.id.as_str())
        .filter(|id| seen.insert(*id))
        .collect()
}

fn has_install(kind: &KindDocument, id: &str) -> bool {
    kind.installs.iter().any(|install| install.id == id)
}

/// Whether the cloud has an addon this device never got, so nothing missing here was removed by the user.
fn never_arrived(id: &str, base: &KindDocument, remote: &KindDocument) -> bool {
    has_install(remote, id) && !has_install(base, id)
}

fn merge_kind(
    kind: &str,
    base: &KindDocument,
    local: &KindDocument,
    remote: &KindDocument,
    actions: &mut Vec<Action>,
) -> KindDocument {
    let (previous_ids, local_ids, remote_ids) = (
        by_id(&base.installs),
        by_id(&local.installs),
        by_id(&remote.installs),
    );
    let mut installs = Vec::new();

    for id in ordered_ids(&local.installs, &remote.installs) {
        let (previous, mine, theirs) =
            (previous_ids.get(id), local_ids.get(id), remote_ids.get(id));

        match (mine, theirs) {
            (Some(mine), Some(theirs)) => {
                let url = merge_value(
                    &previous.map(|install| install.url.clone()),
                    &Some(mine.url.clone()),
                    &Some(theirs.url.clone()),
                );
                let enabled = merge_value(
                    &previous.map(|install| install.enabled),
                    &Some(mine.enabled),
                    &Some(theirs.enabled),
                );

                if url.pull {
                    actions.push(Action::Install {
                        kind: kind.to_owned(),
                        install: (*theirs).clone(),
                    });
                }

                let pull_enabled = enabled.pull;
                let enabled = enabled.value.unwrap_or(false);

                if pull_enabled {
                    actions.push(Action::SetEnabled {
                        kind: kind.to_owned(),
                        id: id.to_owned(),
                        enabled,
                    });
                }

                installs.push(Install {
                    id: id.to_owned(),
                    url: url.value.unwrap_or_else(|| mine.url.clone()),
                    enabled,
                });
            }
            (None, Some(theirs)) if previous.is_none() => {
                actions.push(Action::Install {
                    kind: kind.to_owned(),
                    install: (*theirs).clone(),
                });
                installs.push((*theirs).clone());
            }
            (Some(mine), None) if previous.is_none() => installs.push((*mine).clone()),
            (Some(_), None) => actions.push(Action::Delete {
                kind: kind.to_owned(),
                id: id.to_owned(),
            }),
            _ => {}
        }
    }

    let agreed = base
        .applied
        .clone()
        .filter(|id| !never_arrived(id, base, remote));
    let applied = merge_value(&agreed, &local.applied, &remote.applied);

    if applied.pull {
        actions.push(Action::Apply {
            kind: kind.to_owned(),
            id: applied.value.clone(),
        });
    }

    KindDocument {
        installs,
        applied: applied.value,
    }
}

fn scheduled(core: Option<&Bucket>) -> bool {
    core.and_then(|core| core.get(THEME_SCHEDULE))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Settles which theme is applied when a day and night schedule picks it. While the schedule is on, each device
/// follows its own clock, so the theme it shows says nothing about what the user chose.
fn settle_scheduled_theme(
    merged: &mut Merged,
    base: &Document,
    local: &Document,
    remote: &Document,
) {
    let core = |document: &Document| scheduled(document.settings.get(CORE_BUCKET));
    let (stays_on, was_on) = (core(&merged.document), core(local) || core(base));

    if !stays_on && !was_on {
        return;
    }

    let (mine, theirs) = (local.kind(THEMES).applied, remote.kind(THEMES).applied);
    let turned_off_here = !stays_on && !core(local);
    merged
        .actions
        .retain(|action| !matches!(action, Action::Apply { kind, .. } if kind == THEMES));

    if !stays_on && !turned_off_here && theirs != mine {
        merged.actions.push(Action::Apply {
            kind: THEMES.to_owned(),
            id: theirs.clone(),
        });
    }

    merged.document.kind_mut(THEMES).applied = if turned_off_here { mine } else { theirs };
}

fn device_settings(core: Option<&Bucket>) -> Bucket {
    core.into_iter()
        .flatten()
        .filter(|(key, _)| stays_on_device(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Merges astral's own settings. What stays on a device is left in the cloud as an older version put it there.
fn merge_core(
    base: Option<&Bucket>,
    local: Option<&Bucket>,
    remote: Option<&Bucket>,
    actions: &mut Vec<Action>,
) -> Bucket {
    let mut own = Vec::new();
    let mut store = merge_store(CORE_BUCKET, base, local, remote, &mut own);
    own.retain(|action| !matches!(action, Action::SetSetting { key, .. } if stays_on_device(key)));
    actions.extend(own);
    store.retain(|key, _| !stays_on_device(key));
    store.extend(device_settings(remote));

    store
}

fn merge_store(
    name: &str,
    base: Option<&Bucket>,
    local: Option<&Bucket>,
    remote: Option<&Bucket>,
    actions: &mut Vec<Action>,
) -> Bucket {
    let empty = Bucket::new();
    let (base, local, remote) = (
        base.unwrap_or(&empty),
        local.unwrap_or(&empty),
        remote.unwrap_or(&empty),
    );
    let keys: BTreeSet<&String> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    let mut store = Bucket::new();

    for key in keys {
        let merged = merge_value(
            &base.get(key).cloned(),
            &local.get(key).cloned(),
            &remote.get(key).cloned(),
        );

        if merged.pull {
            actions.push(Action::SetSetting {
                store: name.to_owned(),
                key: key.clone(),
                value: merged.value.clone(),
            });
        }

        if let Some(value) = merged.value {
            store.insert(key.clone(), value);
        }
    }

    store
}

pub fn merge(base: &Document, local: &Document, remote: &Document) -> Merged {
    let mut actions = Vec::new();
    let addons = KINDS
        .iter()
        .map(|kind| {
            (
                (*kind).to_owned(),
                merge_kind(
                    kind,
                    &base.kind(kind),
                    &local.kind(kind),
                    &remote.kind(kind),
                    &mut actions,
                ),
            )
        })
        .collect();
    let names: BTreeSet<&String> = base
        .settings
        .keys()
        .chain(local.settings.keys())
        .chain(remote.settings.keys())
        .collect();
    let (known_plugins, cloud_plugins) = (base.kind("plugins"), remote.kind("plugins"));
    let mut settings = BTreeMap::new();

    for name in names {
        let (base, local, remote) = (
            base.settings
                .get(name)
                .filter(|_| !never_arrived(name, &known_plugins, &cloud_plugins)),
            local.settings.get(name),
            remote.settings.get(name),
        );

        let store = if name == CORE_BUCKET {
            merge_core(base, local, remote, &mut actions)
        } else {
            merge_store(name, base, local, remote, &mut actions)
        };

        if !store.is_empty() {
            settings.insert(name.clone(), store);
        }
    }

    let mut merged = Merged {
        document: Document {
            addons,
            settings,
            storage: None,
            themes: None,
        },
        actions,
    };

    settle_scheduled_theme(&mut merged, base, local, remote);

    merged
}

fn is_applied(kind: &str, id: &str, applied: Option<&str>) -> bool {
    if kind == BUNDLES {
        return used_parts(applied).values().any(|bundle| bundle == id);
    }

    applied == Some(id)
}

/// Leaves settings that are too large to sync out of a plan, so the cloud and this device each keep their own.
/// Names the stores it happened to.
pub fn leave_out_unfit_settings(planned: &mut Merged, remote: &Document) -> Vec<String> {
    let mut skipped = Vec::new();

    for (name, store) in &mut planned.document.settings {
        let settled = settle_store(store, remote.settings.get(name));

        if settled.left_out.is_empty() {
            continue;
        }

        planned.actions.retain(|action| {
            !matches!(action, Action::SetSetting { store, key, .. }
                if store == name && settled.left_out.contains(key))
        });
        *store = settled.store;
        skipped.push(name.clone());
    }

    planned
        .document
        .settings
        .retain(|_, store| !store.is_empty());

    skipped
}

/// Leaves out a kind this device has nothing of when the cloud never stored it, as a version of astral that does
/// not know the kind would, so the two never look different.
pub fn drop_unknown_kinds(document: &mut Document, remote: &Document) {
    document
        .addons
        .retain(|kind, held| remote.addons.contains_key(kind) || *held != KindDocument::default());
}

/// Gives the plugins that run on older data after a rollback the settings `source` has, so a sync neither uploads
/// the older ones nor counts them as agreed on.
pub fn hold_settings(document: &mut Document, source: &Document, held: &[String]) {
    for plugin in held {
        match source.settings.get(plugin) {
            Some(settings) => document.settings.insert(plugin.clone(), settings.clone()),
            None => document.settings.remove(plugin),
        };
    }
}

/// Adds back what vanished from this device without being uninstalled, so it is not read as deleted.
pub fn keep_unexplained(
    local: &mut Document,
    base: &Document,
    remote: &Document,
    removed: &RemovedAddons,
) {
    for kind in KINDS {
        let (previous, theirs) = (base.kind(kind), remote.kind(kind));
        let previous_ids = by_id(&previous.installs);
        let mine = local.kind_mut(kind);
        let vanished: Vec<Install> = theirs
            .installs
            .iter()
            .filter(|install| previous_ids.contains_key(install.id.as_str()))
            .filter(|install| !mine.installs.iter().any(|kept| kept.id == install.id))
            .filter(|install| !removed.contains(&(kind.to_owned(), install.id.clone())))
            .cloned()
            .collect();

        let was_applied = vanished
            .iter()
            .any(|install| is_applied(kind, &install.id, theirs.applied.as_deref()));

        if was_applied && mine.applied.is_none() {
            mine.applied.clone_from(&theirs.applied);
        }

        mine.installs.extend(vanished.iter().cloned());

        if kind == "plugins" {
            for install in &vanished {
                if let Some(settings) = remote.settings.get(&install.id) {
                    local.settings.insert(install.id.clone(), settings.clone());
                }
            }
        }
    }
}

/// How many addons a plan deletes here, when that is most of what this device has.
pub fn mass_removal(local: &Document, actions: &[Action]) -> Option<usize> {
    let installed: usize = KINDS
        .iter()
        .map(|kind| local.kind(kind).installs.len())
        .sum();
    let deleted = actions
        .iter()
        .filter(|action| matches!(action, Action::Delete { .. }))
        .count();

    (deleted >= FEWEST_MASS_REMOVALS && deleted * 2 > installed).then_some(deleted)
}

fn pushed(local: &Document, remote: &Document) -> Document {
    let mut document = local.clone();
    let kept = device_settings(remote.settings.get(CORE_BUCKET));

    if !kept.is_empty() {
        document
            .settings
            .entry(CORE_BUCKET.to_owned())
            .or_default()
            .extend(kept);
    }

    document
}

pub fn plan(strategy: Strategy, base: &Document, local: &Document, remote: &Document) -> Merged {
    match strategy {
        Strategy::Push => Merged {
            document: pushed(local, remote),
            actions: Vec::new(),
        },
        Strategy::Pull => merge(local, local, remote),
        Strategy::Merge => merge(base, local, remote),
    }
}

pub fn reconcile_base(document: &Document, previous: &Document, failed: &[Action]) -> Document {
    let mut result = document.clone();

    for action in failed {
        match action {
            Action::Install { kind, install } => {
                result
                    .kind_mut(kind)
                    .installs
                    .retain(|kept| kept.id != install.id);

                if kind == "plugins" {
                    result.settings.remove(&install.id);
                }
            }
            Action::Apply { kind, .. } => {
                result.kind_mut(kind).applied = previous.kind(kind).applied;
            }
            Action::Delete { kind, id } => {
                if let Some(install) = previous
                    .kind(kind)
                    .installs
                    .into_iter()
                    .find(|install| &install.id == id)
                {
                    result.kind_mut(kind).installs.push(install);
                }
            }
            _ => {}
        }
    }

    result
}

use std::collections::BTreeSet;

use serde_json::{Value, json};

use astral_sync_format::{MAX_THEMES, MAX_THEMES_BYTES, Themes, is_portable_theme};

use super::merge::{Action, Strategy};
use crate::app::own_themes::{free_id, free_name, text};

/// The user's own themes on this device, the ones they deleted, and the ones too large to sync.
#[derive(Clone, Debug, Default)]
pub struct LocalThemes {
    pub themes: Themes,
    pub removed: BTreeSet<String>,
    pub too_large: BTreeSet<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct MergedThemes {
    pub themes: Themes,
    pub actions: Vec<Action>,
    pub skipped: BTreeSet<String>,
}

impl LocalThemes {
    pub fn new(themes: Themes, removed: BTreeSet<String>) -> LocalThemes {
        let (themes, too_large): (Themes, Themes) = themes
            .into_iter()
            .partition(|(id, theme)| is_portable_theme(id, theme));

        LocalThemes {
            themes,
            removed,
            too_large: too_large.into_keys().collect(),
        }
    }
}

fn set(id: &str, theme: Option<&Value>) -> Action {
    Action::SetTheme {
        id: id.to_owned(),
        theme: theme.cloned(),
    }
}

fn conflict_copy(theme: &Value, everywhere: &[&Themes]) -> (String, Value) {
    let taken = everywhere.iter().flat_map(|themes| themes.keys()).cloned();
    let names = everywhere
        .iter()
        .flat_map(|themes| themes.values())
        .map(|theme| text(theme, "name").to_owned())
        .collect();
    let id = free_id(&taken.collect());
    let mut copy = theme.clone();
    copy["id"] = json!(id);
    copy["name"] = json!(free_name(text(theme, "name"), &names));

    (id, copy)
}

fn merge(base: &Themes, local: &LocalThemes, cloud: &Themes) -> MergedThemes {
    let mut merged = MergedThemes::default();
    let ids: BTreeSet<&String> = local.themes.keys().chain(cloud.keys()).collect();

    for id in ids {
        let (before, mine, theirs) = (base.get(id), local.themes.get(id), cloud.get(id));

        let kept = match (mine, theirs) {
            (Some(_), Some(_)) if theirs == mine || theirs == before => mine,
            (Some(mine), Some(_)) => {
                merged.actions.push(set(id, theirs));

                if before != Some(mine) {
                    let (copy_id, copy) =
                        conflict_copy(mine, &[&local.themes, cloud, &merged.themes]);
                    merged.actions.push(set(&copy_id, Some(&copy)));
                    merged.themes.insert(copy_id, copy);
                }

                theirs
            }
            (Some(_), None) if mine == before => {
                merged.actions.push(set(id, None));
                None
            }
            (Some(_), None) => mine,
            (None, _) if local.too_large.contains(id) => theirs,
            (None, _) if local.removed.contains(id) && theirs == before => None,
            (None, _) => {
                merged.actions.push(set(id, theirs));
                theirs
            }
        };

        if let Some(kept) = kept {
            merged.themes.insert(id.clone(), kept.clone());
        }
    }

    merged
}

fn size(themes: &Themes) -> usize {
    serde_json::to_string(themes).map_or(usize::MAX, |text| text.len())
}

fn fitted(mut merged: MergedThemes, cloud: &Themes) -> MergedThemes {
    let wanted = std::mem::take(&mut merged.themes);
    let mut kept: Themes = cloud
        .iter()
        .filter(|(id, _)| wanted.contains_key(*id))
        .map(|(id, theme)| (id.clone(), theme.clone()))
        .collect();

    for (id, theme) in wanted {
        let before = kept.insert(id.clone(), theme);

        if kept.len() > MAX_THEMES || size(&kept) > MAX_THEMES_BYTES {
            match before {
                Some(before) => kept.insert(id.clone(), before),
                None => kept.remove(&id),
            };

            merged.skipped.insert(id);
        }
    }

    merged.themes = kept;
    merged
}

fn known(local: &Themes, base: &Themes, cloud: &Themes) -> Themes {
    local
        .iter()
        .filter(|(id, _)| base.contains_key(*id) || cloud.contains_key(*id))
        .map(|(id, theme)| (id.clone(), theme.clone()))
        .collect()
}

/// Merges the user's own themes. One changed on two devices keeps both versions, and a download never
/// deletes a theme the cloud has not seen.
pub fn plan_themes(
    strategy: Strategy,
    base: &Themes,
    local: &LocalThemes,
    cloud: &Themes,
) -> MergedThemes {
    match strategy {
        Strategy::Merge => fitted(merge(base, local, cloud), cloud),
        Strategy::Pull => {
            let replaced = LocalThemes {
                removed: BTreeSet::new(),
                ..local.clone()
            };

            merge(&known(&local.themes, base, cloud), &replaced, cloud)
        }
        Strategy::Push => {
            let mut themes = local.themes.clone();
            themes.extend(
                cloud
                    .iter()
                    .filter(|(id, _)| local.too_large.contains(*id))
                    .map(|(id, theme)| (id.clone(), theme.clone())),
            );

            let pushed = MergedThemes {
                themes,
                ..MergedThemes::default()
            };

            fitted(pushed, cloud)
        }
    }
}

/// What both sides agree on after a sync. A theme that was skipped or failed keeps its earlier state.
pub fn agreed_themes(
    saved: &Themes,
    previous: &Themes,
    skipped: &BTreeSet<String>,
    failed: &[Action],
) -> Themes {
    let mut agreed = saved.clone();
    let unsettled = failed
        .iter()
        .filter_map(|action| match action {
            Action::SetTheme { id, .. } => Some(id),
            _ => None,
        })
        .chain(skipped);

    for id in unsettled {
        match previous.get(id) {
            Some(theme) => agreed.insert(id.clone(), theme.clone()),
            None => agreed.remove(id),
        };
    }

    agreed
}

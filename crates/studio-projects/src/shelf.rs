//! The projects as the sidebar shows them, and where a dragged project or addon lands.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::merge::{Collection, Plugin};

const FIRST_PROJECT: &str = "My addons";
const PLUGIN_ONLY_NAME: &str = "My plugins";
const BUNDLE: &str = "bundle";
const BUNDLE_SAVED_AS: &str = "theme";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub addons: Vec<Plugin>,
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub updated: f64,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A bundle is saved as a theme with parts: a studio from before bundles opens that and keeps the
/// parts, where it would write an emoji pack over a kind it doesn't know.
fn stored_addon(mut addon: Plugin) -> Plugin {
    if addon.rest.get("kind").and_then(Value::as_str) == Some(BUNDLE) {
        addon.rest.insert("kind".into(), json!(BUNDLE_SAVED_AS));
        addon.rest.entry("parts").or_insert_with(|| json!({}));
    }

    addon
}

fn shown_addon(mut addon: Plugin) -> Plugin {
    if addon.rest.get("parts").is_some_and(Value::is_object) {
        addon.rest.insert("kind".into(), json!(BUNDLE));
    }

    addon
}

impl From<Project> for Collection {
    fn from(project: Project) -> Self {
        let mut rest = project.rest;
        rest.insert("name".into(), json!(project.name));
        rest.insert("expanded".into(), json!(project.expanded));

        Self {
            id: project.id,
            updated: project.updated,
            plugins: project.addons.into_iter().map(stored_addon).collect(),
            rest,
        }
    }
}

impl From<Collection> for Project {
    fn from(collection: Collection) -> Self {
        let mut rest = collection.rest;
        let name = match rest.remove("name") {
            Some(Value::String(name)) if name != PLUGIN_ONLY_NAME => name,
            _ => FIRST_PROJECT.to_owned(),
        };
        let expanded = rest
            .remove("expanded")
            .and_then(|expanded| expanded.as_bool())
            .unwrap_or(true);

        Self {
            id: collection.id,
            name,
            addons: collection.plugins.into_iter().map(shown_addon).collect(),
            expanded,
            updated: collection.updated,
            rest,
        }
    }
}

/// A project and its addons by id, which is all that moving one needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelf {
    pub id: String,
    pub addons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Moved {
    pub shelves: Vec<Shelf>,
    pub id: String,
    #[serde(default)]
    pub before: Option<String>,
}

fn place<T>(items: &mut Vec<T>, item: T, before: impl Fn(&T) -> bool) {
    let index = items.iter().position(before).unwrap_or(items.len());
    items.insert(index, item);
}

/// Moves a project in front of another one or to the end; nothing when there is nothing to move.
pub fn move_project(moved: Moved) -> Option<Vec<Shelf>> {
    let Moved {
        mut shelves,
        id,
        before,
    } = moved;

    if before.as_deref() == Some(id.as_str()) {
        return None;
    }

    let from = shelves.iter().position(|shelf| shelf.id == id)?;
    let shelf = shelves.remove(from);
    place(&mut shelves, shelf, |other| {
        Some(other.id.as_str()) == before.as_deref()
    });

    Some(shelves)
}

/// Moves an addon into a project, in front of another addon or to the end; nothing when the addon
/// or the project is gone.
pub fn move_addon(moved: Moved, project: &str) -> Option<Vec<Shelf>> {
    let Moved {
        mut shelves,
        id,
        before,
    } = moved;

    if before.as_deref() == Some(id.as_str())
        || !shelves.iter().any(|shelf| shelf.addons.contains(&id))
    {
        return None;
    }

    let target = shelves.iter().position(|shelf| shelf.id == project)?;

    for shelf in &mut shelves {
        shelf.addons.retain(|addon| *addon != id);
    }

    place(&mut shelves[target].addons, id, |other| {
        Some(other.as_str()) == before.as_deref()
    });

    Some(shelves)
}

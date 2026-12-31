use std::collections::HashSet;

use astral_core::app::{state, theme};
use astral_core::wire::provenance::{self, Claim};
use astral_core::wire::replay::{self, Replay};
use astral_guest::{Guest, Names};
use serde::Serialize;
use serde_json::{Map, Value};

const IDENTIFIER: &str = "accessibilityId";
const PLAIN_THEME: &str = "discord";
const THEME: &str = "the theme";

#[derive(Debug, PartialEq, Serialize)]
pub struct By {
    pub addon: String,
    pub way: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    pub property: String,
    pub from: Value,
    pub to: Value,
    pub by: Vec<By>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Why {
    pub target: Option<String>,
    pub placed: Option<Placed>,
    pub steps: Vec<Step>,
}

/// The table in an addon's code that made a node, and every node on screen that came from it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Placed {
    pub addon: String,
    pub offset: usize,
    pub node: i64,
    pub nodes: Vec<i64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Step {
    pub node: i64,
    pub kind: Value,
    pub identifier: Option<String>,
    pub added: bool,
    pub by: Vec<By>,
    pub changes: Vec<Change>,
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn path_to<'a>(node: &'a Value, wanted: i64, path: &mut Vec<&'a Value>) -> bool {
    path.push(node);

    if node["id"].as_i64() == Some(wanted)
        || children(node).any(|child| path_to(child, wanted, path))
    {
        return true;
    }

    path.pop();

    false
}

fn identifier(node: &Value) -> Option<String> {
    node["props"][IDENTIFIER].as_str().map(str::to_owned)
}

fn named(claims: Vec<Claim>) -> Vec<By> {
    claims
        .into_iter()
        .map(|claim| By {
            addon: claim.owner,
            way: claim.way,
        })
        .collect()
}

fn claims_on(node: &Value) -> Vec<By> {
    let id = node["id"].as_i64().and_then(|id| i32::try_from(id).ok());

    named(id.map(provenance::claims_on).unwrap_or_default())
}

fn place_of(node: &Value) -> Option<(String, usize)> {
    let id = i32::try_from(node["id"].as_i64()?).ok()?;

    provenance::claims_on(id)
        .into_iter()
        .rev()
        .find_map(|claim| Some((claim.owner, claim.place?)))
}

fn placed(tree: &Value, path: &[&Value]) -> Option<Placed> {
    let (node, place) = path
        .iter()
        .rev()
        .find_map(|node| Some((node["id"].as_i64()?, place_of(node)?)))?;
    let mut nodes = Vec::new();
    let mut waiting = vec![tree];

    while let Some(next) = waiting.pop() {
        if place_of(next).as_ref() == Some(&place) {
            nodes.extend(next["id"].as_i64());
        }

        waiting.extend(children(next));
    }

    nodes.sort_unstable();

    Some(Placed {
        addon: place.0,
        offset: place.1,
        node,
        nodes,
    })
}

fn who_answered(shown: &Value) -> Vec<By> {
    named(provenance::who_answered(shown).into_iter().collect())
}

fn is_color(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        text.len() == 9
            && text
                .strip_prefix('#')
                .is_some_and(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()))
    })
}

fn worn_theme() -> Option<By> {
    let worn = theme::active(state::app()?);

    (worn != PLAIN_THEME).then(|| By {
        addon: worn,
        way: THEME.to_owned(),
    })
}

fn who_changed(to: &Value, above: &[&Value]) -> Vec<By> {
    let answered = who_answered(to);

    if !answered.is_empty() {
        return answered;
    }

    let claimed = above
        .iter()
        .rev()
        .map(|node| claims_on(node))
        .find(|claims| !claims.is_empty());

    claimed.unwrap_or_else(|| worn_theme().filter(|_| is_color(to)).into_iter().collect())
}

fn who_added(node: &Value) -> Vec<By> {
    let mut waiting = vec![node];

    while let Some(node) = waiting.pop() {
        let mut found = claims_on(node);

        if found.is_empty() {
            found = who_answered(&node["props"]);
        }

        if !found.is_empty() {
            return found;
        }

        waiting.extend(children(node));
    }

    Vec::new()
}

pub(crate) fn original(guest: &Guest, names: &Names, id: i64) -> Option<Value> {
    let batch = replay::read(&guest.drawn(i32::try_from(id).ok()?)?)?;
    let mut drawn = Replay::with_names(names.table().to_vec());
    drawn.apply_batch(&batch);

    Some(drawn.tree()?["props"].take())
}

fn changes(
    before: &Map<String, Value>,
    after: &Map<String, Value>,
    above: &[&Value],
) -> Vec<Change> {
    let properties: HashSet<&String> = before.keys().chain(after.keys()).collect();
    let mut changed: Vec<Change> = properties
        .into_iter()
        .filter(|property| before.get(*property) != after.get(*property))
        .map(|property| {
            let to = after.get(property).cloned().unwrap_or_default();

            Change {
                property: property.clone(),
                from: before.get(property).cloned().unwrap_or_default(),
                by: who_changed(&to, above),
                to,
            }
        })
        .collect();
    changed.sort_by(|left, right| left.property.cmp(&right.property));

    changed
}

pub fn why(tree: &Value, guest: &Guest, names: &Names, wanted: i64) -> Why {
    let mut path = Vec::new();
    path_to(tree, wanted, &mut path);

    let mut steps: Vec<Step> = Vec::new();

    for (depth, node) in path.iter().enumerate() {
        let id = node["id"].as_i64().unwrap_or_default();
        let before = original(guest, names, id);
        let added = before.is_none();

        if added && steps.last().is_some_and(|above| above.added) {
            continue;
        }

        let changes = before
            .as_ref()
            .and_then(Value::as_object)
            .zip(node["props"].as_object())
            .map(|(before, after)| changes(before, after, &path[..=depth]))
            .unwrap_or_default();

        if added || !changes.is_empty() {
            steps.push(Step {
                node: id,
                kind: node["kind"].clone(),
                identifier: identifier(node),
                added,
                by: if added { who_added(node) } else { Vec::new() },
                changes,
            });
        }
    }

    steps.reverse();

    Why {
        target: path.iter().rev().find_map(|node| identifier(node)),
        placed: placed(tree, &path),
        steps,
    }
}

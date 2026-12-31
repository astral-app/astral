use std::collections::BTreeSet;

use astral_core::render::look_alike::difference;
use astral_layout::Tree;
use astral_layout::draw::{Label, labels, parse_color};
use serde::Serialize;
use serde_json::Value;

use super::movement::{Maker, maker_of};

const LONGEST_NAME: usize = 32;
const FAINTEST: f32 = 0.5;

/// An addon that gives most things a colour of their own means it as a name for them. One with a few colours for
/// many things sorts them into groups, where the same colour twice is on purpose.
const OWN_COLORS: f64 = 0.6;

const FEWEST_THINGS: usize = 3;

/// Two things on the screen whose colours most people take for one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LookAlike {
    pub addon: String,
    pub call: String,
    /// Where in the addon's main file the element is made, in bytes.
    pub offset: Option<usize>,
    pub names: [String; 2],
    pub colors: [u32; 2],
    /// Whether the colours fill a tag around the names, not the letters.
    pub fills: bool,
    pub nodes: Vec<i64>,
}

struct Thing {
    maker: Maker,
    name: String,
    color: u32,
    points: f64,
    fills: bool,
    node: i64,
}

impl Thing {
    fn is_beside(&self, other: &Thing) -> bool {
        self.maker == other.maker && self.fills == other.fills
    }
}

fn argb([red, green, blue, alpha]: [f32; 4]) -> Option<u32> {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;

    (alpha > FAINTEST)
        .then(|| 0xFF00_0000 | channel(red) << 16 | channel(green) << 8 | channel(blue))
}

fn label_of(kind: &Value, props: &Value) -> Option<Label> {
    let tree = Tree {
        kind: kind.as_str()?.to_owned(),
        props: props.as_object()?.clone(),
        children: Vec::new(),
    };

    labels(&tree).remove("")
}

fn ink_of(kind: &Value, props: &Value) -> Option<(Label, u32)> {
    let label = label_of(kind, props)?;
    let runs: BTreeSet<Option<u32>> = label
        .runs
        .iter()
        .filter(|run| !run.text.trim().is_empty())
        .map(|run| argb(run.color.unwrap_or(label.color)))
        .collect();
    let ink = runs.first().copied().flatten()?;

    (runs.len() == 1).then_some((label, ink))
}

fn is_name(text: &str) -> bool {
    text.chars().count() <= LONGEST_NAME && text.chars().any(char::is_alphabetic)
}

fn only_text(node: &Value) -> Option<Label> {
    let children = node["children"].as_array()?;

    match children.as_slice() {
        [child] if child["kind"] == "text" => label_of(&child["kind"], &child["props"]),
        _ => None,
    }
}

type Original<'a> = &'a dyn Fn(i64) -> Option<Value>;

fn thing(node: &Value, maker: Option<&Maker>, original: Original) -> Option<Thing> {
    let id = node["id"].as_i64()?;
    let maker = maker_of(id).or_else(|| maker.cloned())?;
    let props = &node["props"];
    let before = original(id);
    let fill = |props: &Value| parse_color(props["backgroundColor"].as_str()?).and_then(argb);

    if let Some((label, color)) = ink_of(&node["kind"], props) {
        let was = before
            .as_ref()
            .and_then(|before| ink_of(&node["kind"], before))
            .map(|(_, color)| color);

        return (was != Some(color) && is_name(&label.text)).then(|| Thing {
            maker,
            name: label.text.trim().to_owned(),
            color,
            points: f64::from(label.size),
            fills: false,
            node: id,
        });
    }

    let color = fill(props)?;
    let label = only_text(node)?;

    (before.as_ref().and_then(fill) != Some(color) && is_name(&label.text)).then(|| Thing {
        maker,
        name: label.text.trim().to_owned(),
        color,
        points: f64::from(label.size),
        fills: true,
        node: id,
    })
}

fn collect(node: &Value, maker: Option<&Maker>, original: Original, found: &mut Vec<Thing>) {
    let own = node["id"].as_i64().and_then(maker_of);
    let maker = own.as_ref().or(maker);

    found.extend(thing(node, maker, original));

    for child in node["children"].as_array().into_iter().flatten() {
        collect(child, maker, original, found);
    }
}

fn alike(things: &[&Thing]) -> Vec<LookAlike> {
    let names: BTreeSet<&str> = things.iter().map(|thing| thing.name.as_str()).collect();
    let colors: BTreeSet<u32> = things.iter().map(|thing| thing.color).collect();

    if names.len() < FEWEST_THINGS || (colors.len() as f64) < names.len() as f64 * OWN_COLORS {
        return Vec::new();
    }

    let first: Vec<&&Thing> = names
        .iter()
        .filter_map(|name| things.iter().find(|thing| thing.name == *name))
        .collect();

    first
        .iter()
        .enumerate()
        .flat_map(|(index, left)| {
            first[index + 1..]
                .iter()
                .filter(|right| {
                    difference(left.color, right.color, left.points.min(right.points)) < 1.0
                })
                .map(|right| LookAlike {
                    addon: left.maker.addon.clone(),
                    call: left.maker.call.clone(),
                    offset: left.maker.offset,
                    names: [left.name.clone(), right.name.clone()],
                    colors: [left.color, right.color],
                    fills: left.fills,
                    nodes: vec![left.node, right.node],
                })
        })
        .collect()
}

/// Finds things an addon tells apart by colours that most people cannot tell apart.
pub fn find(screen: &Value, original: Original) -> Vec<LookAlike> {
    let mut things = Vec::new();
    collect(screen, None, original, &mut things);
    let mut found = Vec::new();

    while let Some(first) = things.first() {
        let group: Vec<&Thing> = things
            .iter()
            .filter(|thing| thing.is_beside(first))
            .collect();
        found.extend(alike(&group));
        let kept: Vec<bool> = things.iter().map(|thing| !thing.is_beside(first)).collect();
        let mut kept = kept.into_iter();
        things.retain(|_| kept.next() == Some(true));
    }

    found
}

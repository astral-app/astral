use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::Deed;
use crate::controls::first_text;
use crate::routes::{self, Act, Pressed, SCREENS, Touch};
use crate::simulator::{Simulator, is_discords, is_from_discord, locate, name_of};

const MOST_ON_A_SCREEN: usize = 60;
const MOST_ALIKE: usize = 4;
const NUMBERED: [&str; 3] = ["astral.sheet.", "astral.input.", "astral.tap."];
const ASTRAL: &str = "astral";
const ASTRALS_ROW: &str = "settings.row.astral";
const UNNAMED: &str = "unnamed";
const SENTENCE: &str = "I was about to say something important";

/// Whether an addon drew this control itself, in a message or on a sheet.
pub fn is_drawn_by_addon(node: &Value) -> bool {
    let id = routes::id_of(node);

    NUMBERED.iter().any(|prefix| id.starts_with(prefix))
}

/// What a person calls a control. The numbers in the names of an addon's controls change.
fn steady_name(pressed: &Pressed<'_>) -> String {
    if !is_drawn_by_addon(pressed.node) {
        return name_of(pressed);
    }

    let props = &pressed.node["props"];

    [&props["accessibilityLabel"], &props["placeholder"]]
        .into_iter()
        .filter_map(Value::as_str)
        .chain(first_text(pressed.node))
        .find(|name| !name.is_empty())
        .unwrap_or(UNNAMED)
        .to_owned()
}

struct Control {
    label: String,
    hold: bool,
    node: i32,
}

fn is_reachable(pressed: &Pressed<'_>, touch: Touch) -> bool {
    let event = if touch == Touch::Hold {
        "longPress"
    } else {
        "press"
    };

    if !is_from_discord(pressed.node) {
        return routes::looks_pressable(pressed.node, event);
    }

    routes::act(pressed, touch).is_some_and(|act| !matches!(act, Act::Nothing))
}

fn collect<'a>(node: &'a Value, above: &mut Vec<&'a Value>, found: &mut Vec<Control>) {
    let mut nearest_first = above.clone();
    nearest_first.reverse();

    let pressed = Pressed {
        node,
        above: &nearest_first,
    };

    for touch in [Touch::Tap, Touch::Hold] {
        if is_reachable(&pressed, touch)
            && let Some(id) = node["id"].as_i64().and_then(|id| i32::try_from(id).ok())
        {
            found.push(Control {
                label: steady_name(&pressed),
                hold: touch == Touch::Hold,
                node: id,
            });
        }
    }

    above.push(node);

    for child in node["children"].as_array().into_iter().flatten() {
        collect(child, above, found);
    }

    above.pop();
}

fn controls(simulator: &mut Simulator) -> Vec<Control> {
    let mut found = Vec::new();

    if let Some(tree) = simulator.phone().tree() {
        collect(&tree, &mut Vec::new(), &mut found);
    }

    found
}

/// Presses the control an addon or astral put on the screen, or answers false when it is not there.
pub fn press(simulator: &mut Simulator, label: &str, after: usize, hold: bool) -> bool {
    let node = controls(simulator)
        .into_iter()
        .filter(|control| control.label == label && control.hold == hold)
        .nth(after)
        .map(|control| control.node);
    let touch = if hold { Touch::Hold } else { Touch::Tap };

    if let Some(node) = node {
        simulator.touch(&[node], touch);
    }

    node.is_some()
}

fn kind_of(label: &str) -> String {
    label
        .chars()
        .filter(|character| !character.is_ascii_digit())
        .collect()
}

/// A control on the screen with the deed that uses it.
pub struct OwnControl {
    pub deed: Deed,
    pub node: Value,
    pub label: String,
}

/// Controls whose presses are not in `known`, which are then known.
pub fn unpressed(simulator: &mut Simulator, known: &mut BTreeSet<String>) -> Vec<OwnControl> {
    let route = simulator.facts()["route"]
        .as_str()
        .unwrap_or_default()
        .to_owned();

    if route.starts_with(ASTRAL) {
        return Vec::new();
    }

    let tree = simulator.phone().tree().unwrap_or_default();
    let shown = controls(simulator);

    shown
        .iter()
        .enumerate()
        .filter(|(at, control)| *at < MOST_ON_A_SCREEN || !is_discords(i64::from(control.node)))
        .filter_map(|(at, control)| {
            let after = shown[..at]
                .iter()
                .filter(|other| other.label == control.label && other.hold == control.hold)
                .count();
            let is_new = after < MOST_ALIKE
                && known.insert(format!(
                    "{route} {} {after} {}",
                    kind_of(&control.label),
                    control.hold
                ));

            is_new.then(|| OwnControl {
                deed: Deed::Press {
                    label: control.label.clone(),
                    after,
                    hold: control.hold,
                },
                node: locate(&tree, i64::from(control.node), &mut Vec::new())
                    .cloned()
                    .unwrap_or_default(),
                label: control.label.clone(),
            })
        })
        .collect()
}

/// A control on the screen as a person tells it from others.
pub struct Seen {
    pub deed: Deed,
    /// What it is, without the numbers in its name.
    pub kind: String,
    pub identifier: String,
    /// What it says, and its name.
    pub words: String,
}

fn words_of(node: &Value) -> String {
    let spoken = node["props"]["accessibilityLabel"].as_str();

    format!(
        "{} {}",
        routes::id_of(node),
        spoken.or_else(|| first_text(node)).unwrap_or_default()
    )
}

/// Whether the control belongs to astral, such as the switch of an addon in the list.
fn is_astrals(node: &Value) -> bool {
    let id = routes::id_of(node);

    !is_drawn_by_addon(node) && (id.starts_with(ASTRAL) || id.starts_with(ASTRALS_ROW))
}

/// Every control on the screen, except on astral's own pages.
pub fn seen(simulator: &mut Simulator) -> Vec<Seen> {
    if is_astrals_page(simulator) {
        return Vec::new();
    }

    let tree = simulator.phone().tree().unwrap_or_default();
    let mut counted: BTreeMap<(String, bool), usize> = BTreeMap::new();

    controls(simulator)
        .into_iter()
        .filter_map(|control| {
            let after = counted
                .entry((control.label.clone(), control.hold))
                .or_default();

            let deed = Deed::Press {
                label: control.label,
                after: *after,
                hold: control.hold,
            };

            *after += 1;
            let node = locate(&tree, i64::from(control.node), &mut Vec::new())
                .filter(|node| !is_astrals(node))?;
            let touch = if control.hold { "hold" } else { "tap" };

            Some(Seen {
                deed,
                kind: format!("{touch} {}", kind_of(routes::id_of(node))),
                identifier: routes::id_of(node).to_owned(),
                words: words_of(node),
            })
        })
        .collect()
}

/// Whether the screen is one of astral's own pages.
pub fn is_astrals_page(simulator: &Simulator) -> bool {
    simulator.facts()["route"]
        .as_str()
        .is_some_and(|route| route.starts_with(ASTRAL))
}

/// Presses not in `known` that the shown screen allows, which are then known.
pub fn new_presses(simulator: &mut Simulator, known: &mut BTreeSet<String>) -> Vec<Deed> {
    unpressed(simulator, known)
        .into_iter()
        .map(|control| control.deed)
        .collect()
}

fn collect_fields<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    if node["kind"] == "input" {
        found.push(node);
    }

    for child in node["children"].as_array().into_iter().flatten() {
        collect_fields(child, found);
    }
}

/// The text fields on the screen, each with a sentence to type into it.
pub fn fields(simulator: &mut Simulator) -> Vec<OwnControl> {
    let tree = simulator.phone().tree().unwrap_or_default();
    let mut shown = Vec::new();
    collect_fields(&tree, &mut shown);

    shown
        .iter()
        .enumerate()
        .map(|(at, field)| {
            let label = steady_name(&Pressed {
                node: field,
                above: &[],
            });

            OwnControl {
                deed: Deed::Type {
                    label: label.clone(),
                    after: shown[..at]
                        .iter()
                        .filter(|other| {
                            steady_name(&Pressed {
                                node: other,
                                above: &[],
                            }) == label
                        })
                        .count(),
                    text: SENTENCE.to_owned(),
                },
                node: (*field).clone(),
                label,
            }
        })
        .collect()
}

/// The field a deed names, when the screen shows it.
pub fn field(simulator: &mut Simulator, label: &str, after: usize) -> Option<Value> {
    fields(simulator)
        .into_iter()
        .filter(|field| field.label == label)
        .nth(after)
        .map(|field| field.node)
}

/// Types into a text field as a person would, unless it is not there.
pub fn fill(simulator: &mut Simulator, label: &str, after: usize, text: &str) {
    let node = field(simulator, label, after)
        .and_then(|field| field["id"].as_i64())
        .and_then(|id| i32::try_from(id).ok());

    if let Some(node) = node {
        simulator.type_into(node, text);
    }
}

/// The names of the captured screens a hunt opens.
pub fn captures() -> BTreeSet<&'static str> {
    SCREENS.iter().map(|screen| screen.capture).collect()
}

/// Opens every screen whose capture is loaded, one at a time.
pub fn visits(simulator: &Simulator) -> Vec<Vec<Deed>> {
    SCREENS
        .iter()
        .filter(|screen| simulator.has_screen(screen.route))
        .map(|screen| {
            vec![Deed::Open {
                route: screen.route.to_owned(),
            }]
        })
        .collect()
}

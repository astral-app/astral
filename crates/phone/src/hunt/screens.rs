use std::collections::BTreeSet;

use serde_json::Value;

use super::Deed;
use crate::routes::{self, Act, Pressed, SCREENS, Touch};
use crate::simulator::{Simulator, is_from_discord, name_of};

const MOST_ON_A_SCREEN: usize = 60;
const MOST_ALIKE: usize = 4;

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
                label: name_of(&pressed),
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

/// Presses not in `known` that the shown screen allows, which are then known.
pub fn new_presses(simulator: &mut Simulator, known: &mut BTreeSet<String>) -> Vec<Deed> {
    let route = simulator.facts()["route"]
        .as_str()
        .unwrap_or_default()
        .to_owned();

    if route.starts_with("astral") {
        return Vec::new();
    }

    let shown = controls(simulator);

    shown
        .iter()
        .enumerate()
        .take(MOST_ON_A_SCREEN)
        .map(|(at, control)| Deed::Press {
            label: control.label.clone(),
            after: shown[..at]
                .iter()
                .filter(|other| other.label == control.label && other.hold == control.hold)
                .count(),
            hold: control.hold,
        })
        .filter(|press| match press {
            Deed::Press { label, after, hold } if *after < MOST_ALIKE => {
                known.insert(format!("{route} {} {after} {hold}", kind_of(label)))
            }
            _ => false,
        })
        .collect()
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

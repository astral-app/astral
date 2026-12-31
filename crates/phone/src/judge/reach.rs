use std::collections::{BTreeSet, VecDeque};

use astral_core::wire::provenance;
use serde_json::Value;

use super::stage::Stage;
use crate::hunt::{self, Deed, OwnControl};
use crate::routes;
use crate::simulator::{Simulator, is_from_discord};

const MOST_TRIED: usize = 240;
const MOST_BEHIND_DISCORDS: usize = 60;
const DEEPEST: usize = 4;
const DEEPEST_OF_DISCORDS: usize = 1;
const ASTRALS: [&str; 2] = ["astral.", "settings.row.astral"];
const SETTINGS_BUTTON: &str = "astral.row.button.";
const ASTRAL: &str = "astral";

/// Something an addon put on the screen that a person can press or type into, and the way there.
#[derive(Clone, Debug)]
pub struct Reached {
    pub way: Vec<Deed>,
    pub deed: Deed,
    pub label: String,
    /// Where the addon's main file makes it, when it says so.
    pub offset: Option<usize>,
}

/// Whether the addon being tried made a node. Only that addon runs on the stage, so what is neither Discord's nor on
/// one of astral's own pages is its own.
pub fn made_by(plugin: &str, node: &Value) -> Option<Option<usize>> {
    let claimed = node["id"]
        .as_i64()
        .and_then(|id| i32::try_from(id).ok())
        .map(provenance::claims_on)
        .unwrap_or_default()
        .into_iter()
        .find(|claim| claim.owner == plugin);

    match claimed {
        Some(claim) => Some(claim.place),
        None => (!is_from_discord(node)).then_some(None),
    }
}

/// Whether a control is one of astral's own, not something an addon draws or the button it has in its settings.
pub(super) fn is_astrals(node: &Value) -> bool {
    let id = routes::id_of(node);

    ASTRALS.iter().any(|prefix| id.starts_with(prefix))
        && !hunt::is_drawn_by_addon(node)
        && !id.starts_with(SETTINGS_BUTTON)
}

/// The words on the addon's button in its settings.
fn title_of(node: &Value) -> Option<String> {
    if !routes::id_of(node).starts_with(SETTINGS_BUTTON) {
        return None;
    }

    node["props"]["accessibilityLabel"]
        .as_str()
        .map(str::to_owned)
}

fn settings_page() -> Deed {
    Deed::Open {
        route: hunt::OWN_SETTINGS.to_owned(),
    }
}

fn is_own_page(simulator: &Simulator) -> bool {
    simulator.facts()["route"]
        .as_str()
        .is_some_and(|route| route.starts_with(ASTRAL))
}

/// Walks through the screens an addon changes and lists its buttons and text fields.
pub struct Reach {
    waiting: VecDeque<Vec<Deed>>,
    pressed: BTreeSet<String>,
    known: BTreeSet<String>,
    tried: usize,
    behind_discords: usize,
    /// Whether the last way did more than look at a screen.
    has_touched: bool,
    pub buttons: Vec<Reached>,
    pub fields: Vec<Reached>,
}

impl Reach {
    pub fn new(simulator: &Simulator) -> Self {
        Self {
            waiting: [Vec::new(), vec![settings_page()]]
                .into_iter()
                .chain(hunt::visits(simulator))
                .collect(),
            pressed: BTreeSet::new(),
            known: BTreeSet::new(),
            tried: 0,
            behind_discords: 0,
            has_touched: true,
            buttons: Vec::new(),
            fields: Vec::new(),
        }
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() || self.tried >= MOST_TRIED
    }

    /// Goes one way and looks around there.
    pub fn step(&mut self, simulator: &mut Simulator, stage: &mut Stage) {
        let Some(way) = self.waiting.pop_front() else {
            return;
        };

        self.tried += 1;
        let only_looks = way.iter().all(|deed| matches!(deed, Deed::Open { .. }));

        if self.has_touched || !only_looks {
            stage.begin_again(simulator, &[]);
        }

        self.has_touched = !only_looks;
        stage.act_all(simulator, &way);

        if is_own_page(simulator) {
            return;
        }

        let plugin = stage.plugin().to_owned();
        let mut way = way;

        for OwnControl { deed, node, label } in hunt::fields(simulator) {
            if is_astrals(&node) {
                continue;
            }

            let Some(offset) = made_by(&plugin, &node) else {
                continue;
            };

            if self.known.insert(format!("{label} {:?}", deed_kind(&deed))) {
                self.fields.push(Reached {
                    way: way.clone(),
                    deed: deed.clone(),
                    label,
                    offset,
                });
            }

            self.has_touched = true;
            stage.act_all(simulator, std::slice::from_ref(&deed));
            way.push(deed);
        }

        for OwnControl { deed, node, label } in hunt::unpressed(simulator, &mut self.pressed) {
            if is_astrals(&node) {
                continue;
            }

            let Some(offset) = made_by(&plugin, &node) else {
                self.look_behind(&way, deed, false);
                continue;
            };

            if self
                .known
                .insert(format!("{label} {offset:?} {}", is_hold(&deed)))
            {
                self.buttons.push(Reached {
                    way: way.clone(),
                    deed: deed.clone(),
                    label: title_of(&node).unwrap_or(label),
                    offset,
                });
                self.look_behind(&way, deed, true);
            }
        }
    }

    /// An addon's own controls are followed further than Discord's.
    fn look_behind(&mut self, way: &[Deed], deed: Deed, is_own: bool) {
        let presses = way
            .iter()
            .filter(|deed| matches!(deed, Deed::Press { .. }))
            .count();

        if presses >= if is_own { DEEPEST } else { DEEPEST_OF_DISCORDS } {
            return;
        }

        let further = way.iter().cloned().chain([deed]).collect();

        if is_own {
            self.waiting.push_front(further);
        } else if self.behind_discords < MOST_BEHIND_DISCORDS {
            self.behind_discords += 1;
            self.waiting.push_back(further);
        }
    }
}

fn is_hold(deed: &Deed) -> bool {
    matches!(deed, Deed::Press { hold: true, .. })
}

fn deed_kind(deed: &Deed) -> Option<usize> {
    match deed {
        Deed::Type { after, .. } => Some(*after),
        _ => None,
    }
}

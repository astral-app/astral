use std::collections::{BTreeMap, HashMap};

use astral_core::lua::host::activity;
use astral_core::wire::{loops, provenance};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::simulator::is_discords;

const ANIMATE: &str = "ui.animate";
const FEWEST_STEPS: usize = 3;
const STILL_MOVES_MS: f64 = 1000.0;
const LONG_MS: f64 = 5000.0;
const LONGEST_PAUSE_MS: f64 = 2000.0;

const WAYS: [(Way, &[&str]); 4] = [
    (
        Way::Slides,
        &[
            "translateX",
            "translateY",
            "left",
            "top",
            "right",
            "bottom",
            "margin",
            "offsetX",
            "offsetY",
        ],
    ),
    (Way::Turns, &["rotation", "rotate"]),
    (
        Way::Grows,
        &["scale", "scaleX", "scaleY", "width", "height"],
    ),
    (Way::Fades, &["opacity"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    Slides,
    Turns,
    Grows,
    Fades,
}

/// Something of an addon's that kept moving while nobody touched the phone, wherever it is on the screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Movement {
    pub nodes: Vec<i64>,
    pub addon: String,
    pub call: String,
    /// Where in the addon's main file the element is made, in bytes.
    pub offset: Option<usize>,
    pub ways: Vec<Way>,
    pub steps: usize,
    pub lasted_ms: u64,
}

/// What moved since the watch began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Movements {
    /// Whether the phone asks for less motion, so that nothing should move any more.
    pub reduced: bool,
    pub found: Vec<Movement>,
}

/// Where an element is: the element of Discord's above it, and the way down from there. An addon's own elements are
/// made anew with every refresh, so their numbers do not last.
type Place = (i64, Vec<usize>);

struct Track {
    node: i64,
    maker: Maker,
    ways: Vec<Way>,
    steps: usize,
    began_ms: f64,
    last_ms: f64,
    longest_ms: f64,
}

impl Track {
    fn new(node: i64, maker: Maker, now_ms: f64) -> Self {
        Self {
            node,
            maker,
            ways: Vec::new(),
            steps: 0,
            began_ms: now_ms,
            last_ms: now_ms,
            longest_ms: 0.0,
        }
    }

    fn step(&mut self, now_ms: f64, ways: &[Way]) {
        if now_ms - self.last_ms > LONGEST_PAUSE_MS {
            self.began_ms = now_ms;
            self.steps = 0;
        }

        if now_ms > self.last_ms || self.steps == 0 {
            self.steps += 1;
        }

        self.last_ms = now_ms;
        self.longest_ms = self.longest_ms.max(now_ms - self.began_ms);

        for way in ways {
            if !self.ways.contains(way) {
                self.ways.push(*way);
            }
        }
    }

    fn is_told_by(&self, movement: &Movement) -> bool {
        self.maker.addon == movement.addon
            && self.maker.call == movement.call
            && self.maker.offset == movement.offset
            && self.ways == movement.ways
    }

    fn keeps_moving(&self, reduced: bool) -> bool {
        let limit = if reduced { STILL_MOVES_MS } else { LONG_MS };

        self.steps >= FEWEST_STEPS && self.longest_ms >= limit
    }
}

impl Movement {
    fn join(&mut self, track: &Track) {
        self.nodes.push(track.node);
        self.steps = self.steps.max(track.steps);
        self.lasted_ms = self.lasted_ms.max(track.longest_ms as u64);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Maker {
    pub(super) addon: String,
    pub(super) call: String,
    pub(super) offset: Option<usize>,
}

/// A patch names the message it changed, but one call changes them all.
fn without_message(way: &str) -> &str {
    match way.rsplit_once(':') {
        Some((_, id)) if id.chars().all(|digit| digit.is_ascii_digit()) => {
            &way[..way.len() - id.len()]
        }
        _ => way,
    }
}

pub(super) fn maker_of(node: i64) -> Option<Maker> {
    provenance::claims_on(i32::try_from(node).ok()?)
        .pop()
        .map(|claim| Maker {
            addon: claim.owner,
            call: without_message(&claim.way).to_owned(),
            offset: claim.place,
        })
}

fn way_of(property: &str) -> Option<Way> {
    WAYS.iter()
        .find(|(_, names)| names.contains(&property))
        .map(|(way, _)| *way)
}

type Placing = Map<String, Value>;

fn placing_of(node: &Value) -> Placing {
    node["props"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(property, _)| way_of(property).is_some())
        .map(|(property, value)| (property.clone(), value.clone()))
        .collect()
}

fn moved_ways(before: &Placing, after: &Placing) -> Vec<Way> {
    WAYS.iter()
        .filter(|(_, names)| {
            names
                .iter()
                .any(|property| before.get(*property) != after.get(*property))
        })
        .map(|(way, _)| *way)
        .collect()
}

/// Follows where everything on the screen is, for as long as nobody touches the phone.
pub struct Watch {
    seen: HashMap<Place, (Maker, Placing)>,
    tracks: BTreeMap<Place, Track>,
    calls_after: u64,
}

impl Watch {
    pub fn new() -> Self {
        Self {
            seen: HashMap::new(),
            tracks: BTreeMap::new(),
            calls_after: activity::latest(),
        }
    }

    fn note(&mut self, place: Place, node: i64, maker: Maker, now_ms: f64, ways: &[Way]) {
        let track = self
            .tracks
            .entry(place)
            .or_insert_with(|| Track::new(node, maker, now_ms));

        track.node = node;
        track.step(now_ms, ways);
    }

    fn compare(
        &mut self,
        node: &Value,
        around: &Place,
        now_ms: f64,
        drawn_by_discord: &impl Fn(i64) -> Placing,
        shown: &mut HashMap<Place, (Maker, Placing)>,
    ) {
        let discords = node["id"].as_i64().filter(|id| is_discords(*id));
        let place = discords.map_or_else(|| around.clone(), |id| (id, Vec::new()));

        if let Some(id) = node["id"].as_i64()
            && let Some(maker) = maker_of(id)
        {
            let mut placing = placing_of(node);

            if discords.is_some() {
                let own = drawn_by_discord(id);
                placing.retain(|property, value| own.get(property) != Some(value));
            }

            let ways = self
                .seen
                .get(&place)
                .filter(|(made_before, _)| *made_before == maker)
                .map(|(_, before)| moved_ways(before, &placing))
                .unwrap_or_default();

            if !ways.is_empty() {
                self.note(place.clone(), id, maker.clone(), now_ms, &ways);
            }

            shown.insert(place.clone(), (maker, placing));
        }

        for (at, child) in node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let mut below = place.clone();
            below.1.push(at);
            self.compare(child, &below, now_ms, drawn_by_discord, shown);
        }
    }

    pub fn look(&mut self, tree: &Value, now_ms: f64, drawn_by_discord: impl Fn(i64) -> Placing) {
        let mut shown = HashMap::new();
        self.compare(
            tree,
            &Place::default(),
            now_ms,
            &drawn_by_discord,
            &mut shown,
        );
        self.seen.extend(shown);
    }

    /// Phoenix moves these on a thread of its own, so the simulated screen does not show them.
    fn sprung(&self) -> Vec<Track> {
        let mut tracks: BTreeMap<(String, i64, String), Track> = BTreeMap::new();
        let report = activity::handle(&json!({}));

        for entry in report["entries"].as_array().into_iter().flatten() {
            let is_new = entry["id"].as_u64().is_some_and(|id| id > self.calls_after);

            if !is_new || entry["kind"] != "call" || entry["path"] != ANIMATE {
                continue;
            }

            let (Some(addon), Some(at)) = (entry["plugin"].as_str(), entry["at"].as_f64()) else {
                continue;
            };

            let line = entry["line"].as_str().unwrap_or_default().to_owned();
            let node = entry["arguments"][0].as_i64().unwrap_or_default();
            let ways = sprung_ways(&entry["arguments"][1]);

            let maker = Maker {
                addon: addon.to_owned(),
                call: format!("astral.{ANIMATE} {line}").trim_end().to_owned(),
                offset: None,
            };

            tracks
                .entry((addon.to_owned(), node, line.clone()))
                .or_insert_with(|| Track::new(node, maker, at))
                .step(at, &ways);
        }

        tracks.into_values().collect()
    }

    pub fn finish(self) -> Movements {
        let reduced = loops::reduced();
        let sprung = self.sprung();
        let mut found: Vec<Movement> = Vec::new();

        for track in self.tracks.into_values().chain(sprung) {
            if !track.keeps_moving(reduced) {
                continue;
            }

            match found.iter_mut().find(|known| track.is_told_by(known)) {
                Some(known) => known.join(&track),
                None => found.push(told(track)),
            }
        }

        Movements { reduced, found }
    }
}

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

fn sprung_ways(targets: &Value) -> Vec<Way> {
    let named = |name: &str| match name {
        "translate_x" | "translate_y" => Some(Way::Slides),
        "rotation" => Some(Way::Turns),
        "scale" => Some(Way::Grows),
        "opacity" => Some(Way::Fades),
        _ => None,
    };

    targets
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .filter_map(|name| named(name))
        .collect()
}

fn told(track: Track) -> Movement {
    Movement {
        nodes: vec![track.node],
        addon: track.maker.addon,
        call: track.maker.call,
        offset: track.maker.offset,
        ways: track.ways,
        steps: track.steps,
        lasted_ms: track.longest_ms as u64,
    }
}

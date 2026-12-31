//! Finds places where an addon keeps showing something old because it did not ask to be drawn again.

use std::collections::{BTreeMap, BTreeSet};

use astral_core::app;
use astral_core::lua::host::{self, activity, nodes};
use astral_core::wire::provenance;
use astral_core::wire::refresh_scope::{self, Scope};
use serde::Serialize;
use serde_json::{Map, Value};

use super::reach::{is_astrals, made_by};
use super::stage::Stage;
use crate::hunt::{self, Deed};
use crate::refreshed::{self, TargetKind};
use crate::routes;
use crate::simulator::Simulator;
use crate::together::{general, is_alike};

const MOST_PASSES: usize = 40;
const STILL_PASSES: usize = 2;
const PASS_MS: f64 = 10.0;

/// How long an addon may take to notice something by itself, such as with a timer.
const PATIENCE_MS: f64 = 5000.0;

const MORE_REDRAWS: usize = 2;
const MOST_AT_ONCE: usize = 3;

/// How often a difference may be gone after waiting before it is taken for a slow answer.
const MOST_DOUBTS: usize = 3;

const HIDDEN: &str = "hidden";
const LONGEST_SHOWN: usize = 80;
const NOTHING: &str = "nothing";
pub(crate) const WITHOUT_TEXT: &str = " without a text";
const IDENTIFIER: &str = "accessibilityId";
const RADIUS: &str = "radius";
const WORDS: [&str; 2] = ["text", "accessibilityLabel"];

/// The refresh that brings an old part up to date.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Remedy {
    Everything,
    Only { target: TargetKind, value: String },
}

/// Something an addon shows that comes out different when the same screen is drawn again.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Old {
    pub element: String,
    /// The property that differs, or nothing when whole parts are missing or too many.
    pub property: Option<String>,
    pub shows: String,
    pub drawn_again: String,
    pub offset: Option<usize>,
    /// The last one made it old, unless it is so from the start.
    pub deeds: Vec<Deed>,
    /// Whether it is another one every time it is drawn, though nothing happened.
    pub changes_each_time: bool,
    /// Nothing when it changes each time. What no refresh mends is not old, and is left out.
    pub remedy: Option<Remedy>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OldInformation {
    pub done: bool,
    pub screens: usize,
    pub tried: usize,
    pub found: Vec<Old>,
}

/// A part of the screen as it was at one moment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    kind: String,
    identifier: String,
    own_identifier: String,
    props: Map<String, Value>,
    /// Whether the addon made or changed it, and where in its code.
    maker: Option<Option<usize>>,
    children: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Difference {
    pub element: String,
    /// The identifier of the element on this phone.
    identifier: String,
    pub property: Option<String>,
    pub shows: String,
    pub drawn_again: String,
    /// Whether the addon is known to have made or changed it, and where in its code.
    maker: Option<Option<usize>>,
}

impl Difference {
    pub(crate) fn offset(&self) -> Option<usize> {
        self.maker.flatten()
    }

    /// Whether a text or a whole part differs, which can move and resize what is around it.
    pub(crate) fn is_in_words(&self) -> bool {
        self.property
            .as_deref()
            .is_none_or(|property| WORDS.contains(&property))
    }

    pub(crate) fn kind(&self) -> (String, Option<String>) {
        (kind_of(&self.element), self.property.clone())
    }

    /// Whether it can be blamed on the addon: it has a name, and Discord's own elements only count for what they say.
    /// A sheet has none, and drawing the screen again takes it away.
    fn is_the_addons(&self) -> bool {
        !self.element.is_empty() && (self.is_made() || self.is_in_words())
    }

    pub(crate) fn is_made(&self) -> bool {
        self.maker.is_some()
    }

    fn is_at(&self, other: &Self) -> bool {
        self.element == other.element && self.property == other.property
    }
}

fn is_reworded(node: &Value, plugin: &str) -> bool {
    WORDS.iter().any(|name| {
        provenance::who_answered(&node["props"][name]).is_some_and(|claim| claim.owner == plugin)
    })
}

impl Part {
    pub(crate) fn of(node: &Value, plugin: &str) -> Self {
        let mut props = node["props"].as_object().cloned().unwrap_or_default();
        props.remove(IDENTIFIER);

        if props.get(RADIUS).is_some_and(|radius| radius == 0) {
            props.remove(RADIUS);
        }

        Self {
            kind: node["kind"].as_str().unwrap_or_default().to_owned(),
            identifier: general(routes::id_of(node)),
            own_identifier: routes::id_of(node).to_owned(),
            props,
            maker: made_by(plugin, node).or_else(|| is_reworded(node, plugin).then_some(None)),
            children: node["children"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|child| Self::of(child, plugin))
                .collect(),
        }
    }

    /// What it says, without a text it only repeats for a screen reader.
    pub(crate) fn words(&self) -> String {
        let own = WORDS
            .iter()
            .filter_map(|name| self.props.get(*name))
            .map(plain)
            .find(|words| !words.is_empty())
            .unwrap_or_default();
        let inside = self
            .children
            .iter()
            .map(Self::words)
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        if own == inside {
            own
        } else {
            format!("{own} {inside}").trim().to_owned()
        }
    }

    pub(crate) fn has_maker(&self) -> bool {
        self.first_maker().is_some()
    }

    fn first_maker(&self) -> Option<Option<usize>> {
        self.maker
            .or_else(|| self.children.iter().find_map(Self::first_maker))
    }

    /// The places in the addon's code this part comes from, or the kind of element where they are unknown.
    fn collect_sources(&self, around: &str, found: &mut BTreeSet<String>) {
        let element = if self.identifier.is_empty() {
            around
        } else {
            &self.identifier
        };

        match self.maker {
            Some(Some(offset)) => found.insert(offset.to_string()),
            Some(None) => found.insert(kind_of(element)),
            None => false,
        };

        for child in &self.children {
            child.collect_sources(element, found);
        }
    }

    fn is_like(&self, other: &Self) -> bool {
        self.kind == other.kind && self.identifier == other.identifier
    }
}

pub(crate) fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().map(|part| plain(&part["text"])).collect(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn is_same(left: Option<&Value>, right: Option<&Value>) -> bool {
    left == right
        || left
            .zip(right)
            .is_some_and(|(left, right)| match (left, right) {
                (Value::String(left), Value::String(right)) => is_alike(left, right),
                _ => false,
            })
}

pub(crate) fn shortened(text: &str) -> String {
    if text.is_empty() {
        return NOTHING.to_owned();
    }

    text.chars().take(LONGEST_SHOWN).collect()
}

fn told(parts: &[Part]) -> String {
    let words: Vec<_> = parts.iter().map(Part::words).collect();

    if parts.is_empty() || words.iter().any(|words| !words.is_empty()) {
        return shortened(words.join(" ").trim());
    }

    format!("{}{WITHOUT_TEXT}", parts.len())
}

/// How two drawings of a screen differ in what the addon made or changed.
fn compare<'a>(before: &'a Part, after: &'a Part, around: &'a Part, found: &mut Vec<Difference>) {
    let element = if after.identifier.is_empty() {
        around
    } else {
        after
    };

    if before.props != after.props {
        let maker = after.maker.or(before.maker);
        let names: BTreeSet<&String> = before.props.keys().chain(after.props.keys()).collect();

        found.extend(
            names
                .into_iter()
                .filter(|name| !is_same(before.props.get(*name), after.props.get(*name)))
                .map(|name| {
                    let [shows, drawn_again] = [before, after].map(|part| {
                        shortened(&part.props.get(name).map(plain).unwrap_or_default())
                    });

                    Difference {
                        element: element.identifier.clone(),
                        identifier: element.own_identifier.clone(),
                        property: Some(name.clone()),
                        shows,
                        drawn_again,
                        maker,
                    }
                }),
        );
    }

    let alike = |(left, right): &(&Part, &Part)| left.is_like(right);
    let (left, right) = (&before.children, &after.children);
    let first = left.iter().zip(right).take_while(alike).count();
    let last = left[first..]
        .iter()
        .rev()
        .zip(right[first..].iter().rev())
        .take_while(alike)
        .count();

    let kept = left[..first].iter().zip(&right[..first]).chain(
        left[left.len() - last..]
            .iter()
            .zip(&right[right.len() - last..]),
    );

    for (before, after) in kept {
        compare(before, after, element, found);
    }

    let [gone, come] = [left, right].map(|parts| &parts[first..parts.len() - last]);

    if !gone.is_empty() || !come.is_empty() {
        found.push(Difference {
            element: element.identifier.clone(),
            identifier: element.own_identifier.clone(),
            property: None,
            shows: told(gone),
            drawn_again: told(come),
            maker: come.iter().chain(gone).find_map(Part::first_maker),
        });
    }
}

pub(crate) fn changed_from(before: &Part, after: &Part) -> Vec<Difference> {
    let mut found = Vec::new();
    compare(before, after, after, &mut found);

    found
}

pub(crate) fn look(simulator: &mut Simulator, plugin: &str) -> Part {
    Part::of(&simulator.phone().tree().unwrap_or_default(), plugin)
}

fn draw_again(simulator: &mut Simulator) {
    nodes::forget_decorations();
    simulator.phone().draw_again();
}

fn scope_of(target: TargetKind, value: &str) -> Option<Scope> {
    let id = || Some([value.parse().ok()?].into());

    Some(match target {
        TargetKind::Message => Scope {
            messages: id()?,
            ..Scope::default()
        },
        TargetKind::User => Scope {
            users: id()?,
            ..Scope::default()
        },
        TargetKind::Element => Scope {
            elements: [value.as_bytes().to_vec()].into(),
            ..Scope::default()
        },
    })
}

/// Tries everything that can happen on every screen where the addon shows something new, and draws the screen again after each.
pub struct Search {
    stage: Stage,
    ways: Vec<Vec<Deed>>,
    /// What can happen on a screen. After the first screen, only what the addon reacted to.
    steps: Vec<Deed>,
    heeded: Vec<Deed>,
    pressed: BTreeSet<String>,
    known_controls: BTreeSet<(String, Option<usize>)>,
    /// The addon's parts that were watched through every step already.
    watched: BTreeSet<String>,
    screen: usize,
    /// The deeds left on this screen, next one last.
    left: Vec<Deed>,
    /// What was done on this screen since it was opened.
    done: Vec<Deed>,
    is_open: bool,
    tried: usize,
    /// The properties of elements that never rest, or that Discord itself draws differently.
    ignored: BTreeSet<(String, Option<String>)>,
    doubts: BTreeMap<(String, Option<String>), usize>,
    found: Vec<Old>,
}

fn steps(simulator: &Simulator, plugin: &str) -> Vec<Deed> {
    let settings = hunt::choices(plugin).into_iter().flat_map(|choice| {
        let usual = choice.values.first().cloned();

        choice
            .values
            .into_iter()
            .skip(1)
            .chain(usual)
            .map(move |value| Deed::Setting {
                key: choice.key.clone(),
                value,
                free: false,
            })
    });

    settings.chain(hunt::happenings(simulator)).collect()
}

/// Something typed into every field on the screen that is not astral's own, and taken out again.
fn typing(simulator: &mut Simulator) -> Vec<Deed> {
    hunt::fields(simulator)
        .into_iter()
        .filter(|field| !is_astrals(&field.node))
        .flat_map(|field| {
            let emptied = match &field.deed {
                Deed::Type { label, after, .. } => Some(Deed::Type {
                    label: label.clone(),
                    after: *after,
                    text: String::new(),
                }),
                _ => None,
            };

            core::iter::once(field.deed).chain(emptied)
        })
        .collect()
}

impl Search {
    pub fn new(simulator: &mut Simulator, plugin: &str) -> Result<Self, String> {
        let stage = Stage::new(simulator, plugin)?;
        Ok(Self {
            ways: [Vec::new()]
                .into_iter()
                .chain(hunt::visits(simulator))
                .collect(),
            steps: steps(simulator, plugin),
            heeded: Vec::new(),
            stage,
            pressed: BTreeSet::new(),
            known_controls: BTreeSet::new(),
            watched: BTreeSet::new(),
            screen: 0,
            left: Vec::new(),
            done: Vec::new(),
            is_open: false,
            tried: 0,
            ignored: BTreeSet::new(),
            doubts: BTreeMap::new(),
            found: Vec::new(),
        })
    }

    /// Whether nothing changed but what never rests, such as a pulsing dot.
    fn is_still(&mut self, before: &Part, now: &Part) -> bool {
        before == now
            || changed_from(before, now)
                .iter()
                .all(|moved| self.ignored.contains(&moved.kind()))
    }

    /// Waits until the screen stays the same. What still moves then never rests.
    fn at_rest(&mut self, simulator: &mut Simulator) -> Part {
        let mut before = look(simulator, self.stage.plugin());
        let mut still = 0;
        let mut moved = Vec::new();

        for _ in 0..MOST_PASSES {
            self.stage.pass(simulator, PASS_MS);
            let now = look(simulator, self.stage.plugin());
            let is_still = self.is_still(&before, &now) && !app::decorations_pending();
            still = if is_still { still + 1 } else { 0 };

            moved = if is_still {
                Vec::new()
            } else {
                changed_from(&before, &now)
            };

            before = now;

            if still == STILL_PASSES {
                return before;
            }
        }

        self.ignored.extend(moved.iter().map(Difference::kind));

        before
    }

    /// How the screen differs from the same one drawn again.
    fn check(&mut self, simulator: &mut Simulator) -> Vec<Difference> {
        let shown = self.at_rest(simulator);
        draw_again(simulator);
        let drawn = self.at_rest(simulator);

        changed_from(&shown, &drawn)
            .into_iter()
            .filter(Difference::is_the_addons)
            .filter(|found| !self.ignored.contains(&found.kind()))
            .collect()
    }

    fn wait(&mut self, simulator: &mut Simulator) {
        self.stage.wait(simulator, PATIENCE_MS, |_, _| false);
    }

    fn do_all(&mut self, simulator: &mut Simulator, deeds: &[Deed]) {
        self.stage.begin_again(simulator, &[]);

        for deed in deeds {
            self.stage.act(simulator, deed);
            self.at_rest(simulator);
        }
    }

    /// The same difference after doing everything from the start and waiting for slow answers.
    fn repeated(
        &mut self,
        simulator: &mut Simulator,
        deeds: &[Deed],
        wanted: &Difference,
    ) -> Option<Difference> {
        self.do_all(simulator, deeds);
        self.wait(simulator);

        self.check(simulator)
            .into_iter()
            .find(|found| found.is_at(wanted))
    }

    fn happens_without_addon(
        &mut self,
        simulator: &mut Simulator,
        deeds: &[Deed],
        wanted: &Difference,
    ) -> bool {
        self.stage.begin_again(simulator, &[]);
        let plugin = self.stage.plugin().to_owned();
        host::set_enabled(&plugin, false);

        for deed in deeds {
            self.stage.act(simulator, deed);
            self.at_rest(simulator);
        }

        self.check(simulator)
            .iter()
            .any(|found| found.is_at(wanted))
    }

    /// Whether another drawing without anything happening differs again.
    fn changes_each_time(&mut self, simulator: &mut Simulator, wanted: &Difference) -> bool {
        (0..MORE_REDRAWS).all(|_| {
            self.check(simulator)
                .iter()
                .any(|found| found.is_at(wanted))
        })
    }

    /// Whether neither this part nor another one of its kind is old any more.
    fn is_brought_up_to_date(&mut self, simulator: &mut Simulator, wanted: &Difference) -> bool {
        self.at_rest(simulator);

        !self
            .check(simulator)
            .iter()
            .any(|found| found.kind() == wanted.kind())
    }

    /// The smallest refresh that brings the part up to date, each one tried.
    fn remedy(
        &mut self,
        simulator: &mut Simulator,
        deeds: &[Deed],
        wanted: &Difference,
    ) -> Option<Remedy> {
        self.do_all(simulator, deeds);
        refresh_scope::record(true);
        app::refresh_decorations();
        self.at_rest(simulator);
        let asked = refresh_scope::take_asked();
        refresh_scope::record(false);

        if !self.is_brought_up_to_date(simulator, wanted) {
            return None;
        }

        let smaller = refreshed::sum_up(&asked)
            .and_then(|refreshed| refreshed.smaller)
            .map(|smaller| (smaller.kind, smaller.value));
        let itself = (!wanted.identifier.is_empty())
            .then(|| (TargetKind::Element, wanted.identifier.clone()));

        smaller
            .into_iter()
            .chain(itself)
            .find(|(kind, value)| self.is_enough(simulator, deeds, wanted, *kind, value))
            .map(|(target, value)| Remedy::Only { target, value })
            .or(Some(Remedy::Everything))
    }

    fn is_enough(
        &mut self,
        simulator: &mut Simulator,
        deeds: &[Deed],
        wanted: &Difference,
        target: TargetKind,
        value: &str,
    ) -> bool {
        let Some(scope) = scope_of(target, value) else {
            return false;
        };

        self.do_all(simulator, deeds);
        host::redraw_parts(scope);

        self.is_brought_up_to_date(simulator, wanted)
    }

    /// The fewest deeds after which the difference is there again, or nothing when it never comes back.
    fn fewest(
        &mut self,
        simulator: &mut Simulator,
        wanted: &Difference,
    ) -> Option<(Vec<Deed>, Difference)> {
        let way = self.ways[self.screen].clone();
        let last = self.done.last().cloned();
        let short: Vec<Deed> = way.iter().cloned().chain(last).collect();

        if let Some(found) = self.repeated(simulator, &short, wanted) {
            return Some((short, found));
        }

        if self.done.len() < 2 {
            return None;
        }

        let mut deeds: Vec<Deed> = way.iter().chain(&self.done).cloned().collect();
        let mut found = self.repeated(simulator, &deeds, wanted)?;
        let mut size = self.done.len() / 2;

        while size > 0 {
            let mut end = deeds.len();

            while end >= way.len() + size {
                let mut fewer = deeds.clone();
                fewer.drain(end - size..end);

                if let Some(again) = self.repeated(simulator, &fewer, wanted) {
                    deeds = fewer;
                    found = again;
                }

                end -= size;
            }

            size /= 2;
        }

        Some((deeds, found))
    }

    fn is_known(&self, found: &Difference) -> bool {
        self.found.iter().any(|known| {
            if known.offset.is_some() || found.offset().is_some() {
                known.offset == found.offset()
            } else {
                kind_of(&known.element) == kind_of(&found.element)
            }
        })
    }

    fn confirm(&mut self, simulator: &mut Simulator, found: &Difference) {
        let Some((deeds, found)) = self.fewest(simulator, found) else {
            let doubts = self.doubts.entry(found.kind()).or_default();
            *doubts += 1;

            if *doubts >= MOST_DOUBTS {
                self.ignored.insert(found.kind());
            }

            return;
        };

        if found.maker.is_none() && self.happens_without_addon(simulator, &deeds, &found) {
            self.ignored.insert(found.kind());
            return;
        }

        let changes_each_time = self.changes_each_time(simulator, &found);

        let remedy = if changes_each_time {
            None
        } else {
            self.remedy(simulator, &deeds, &found)
        };

        if remedy.is_none() && !changes_each_time {
            self.ignored.insert(found.kind());
            return;
        }

        self.found.push(Old {
            element: found.element,
            property: found.property,
            shows: found.shows,
            drawn_again: found.drawn_again,
            offset: found.maker.flatten(),
            deeds,
            changes_each_time,
            remedy,
        });
    }

    /// Looks for differences now, and goes back to where the search was when one took it elsewhere.
    fn judge(&mut self, simulator: &mut Simulator) {
        let found = self.check(simulator);
        let says_something = found.iter().any(Difference::is_in_words);

        let mut new: Vec<_> = found
            .into_iter()
            .filter(|found| found.is_in_words() == says_something && !self.is_known(found))
            .collect();
        new.sort_by_key(|found| found.property.as_deref() != Some(HIDDEN));
        new.truncate(MOST_AT_ONCE);

        for found in &new {
            if !self.is_known(found) && !self.ignored.contains(&found.kind()) {
                self.confirm(simulator, found);
            }
        }

        if !new.is_empty() {
            self.reopen(simulator);
        }
    }

    fn reopen(&mut self, simulator: &mut Simulator) {
        let way = self.ways[self.screen].clone();
        self.done.clear();
        self.do_all(simulator, &way);
    }

    fn open(&mut self, simulator: &mut Simulator) {
        self.reopen(simulator);
        self.is_open = true;
        self.judge(simulator);

        let mut sources = BTreeSet::new();
        look(simulator, self.stage.plugin()).collect_sources("", &mut sources);
        let known = self.watched.len();
        self.watched.append(&mut sources);

        if self.screen == 0 || self.watched.len() > known {
            self.left = self.with_typing(&typing(simulator));
        }
    }

    /// Everything that can happen, with something typed first and again under every other setting. The next deed is last.
    fn with_typing(&self, typed: &[Deed]) -> Vec<Deed> {
        let usual = hunt::fallbacks(self.stage.plugin());

        let mut left: Vec<Deed> = self
            .steps
            .iter()
            .flat_map(|step| {
                let is_changed = matches!(
                    step,
                    Deed::Setting { key, value, .. }
                        if !usual.iter().any(|(known, usual)| known == key && usual == value)
                );
                let typed = if is_changed { typed } else { &[] };

                core::iter::once(step)
                    .chain(typed)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect();

        left.splice(0..0, typed.iter().cloned());
        left.reverse();

        left
    }

    /// Does something and answers whether the addon can have changed what it knows.
    fn act(&mut self, simulator: &mut Simulator, deed: &Deed) -> bool {
        let ran = activity::latest();
        self.stage.act(simulator, deed);
        self.stage.pass(simulator, PASS_MS);
        let is_heeded = activity::latest() != ran || matches!(deed, Deed::Setting { .. });

        if is_heeded && self.screen == 0 && !matches!(deed, Deed::Press { .. } | Deed::Type { .. })
        {
            self.heeded.push(deed.clone());
        }

        is_heeded
    }

    fn presses(&mut self, simulator: &mut Simulator) -> Vec<Deed> {
        let plugin = self.stage.plugin().to_owned();

        hunt::unpressed(simulator, &mut self.pressed)
            .into_iter()
            .filter(|control| !is_astrals(&control.node))
            .filter_map(|control| {
                let offset = made_by(&plugin, &control.node)?;

                self.known_controls
                    .insert((kind_of(&control.label), offset))
                    .then_some(control.deed)
            })
            .collect()
    }

    /// Opens the next screen, or does the next thing on this one.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if self.is_done() {
            return;
        }

        if !self.is_open {
            self.open(simulator);
            return;
        }

        let presses = self.presses(simulator);
        self.left.extend(presses);

        let Some(deed) = self.left.pop() else {
            if self.screen == 0 {
                self.steps = std::mem::take(&mut self.heeded);
            }

            self.screen += 1;
            self.is_open = false;
            return;
        };

        self.tried += 1;
        self.done.push(deed.clone());

        if self.act(simulator, &deed) {
            self.judge(simulator);
        }

        if matches!(deed, Deed::Press { .. }) {
            self.reopen(simulator);
        }
    }

    fn is_done(&self) -> bool {
        self.screen >= self.ways.len()
    }

    pub fn report(&self) -> OldInformation {
        OldInformation {
            done: self.is_done(),
            screens: self.screen,
            tried: self.tried,
            found: self.found.clone(),
        }
    }
}

pub(crate) fn kind_of(element: &str) -> String {
    element
        .chars()
        .filter(|letter| !letter.is_ascii_digit())
        .collect()
}

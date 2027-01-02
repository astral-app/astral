//! Looks for the fewest steps after which a phone with an addon differs from one without it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use astral_core::lua::host;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::mutate::simpler;
use super::place::Place;
use super::samples::samples;
use super::{Attempt, Deed, Hunt, screens};

use crate::judge::old_information::{
    Difference, Part, WITHOUT_TEXT, changed_from, kind_of, look, plain, shortened,
};

use crate::judge::reach::made_by;
use crate::judge::stage::Outbox;
use crate::routes;
use crate::simulator::Simulator;
use crate::together::general;

const MOST_DOUBTS: usize = 2;
const MOST_SIMPLIFIED: usize = 12;
const MOST_STEPS: usize = 5;
const COST_OF_A_STEP: usize = 12;
const COST_OF_ANOTHER_ALIKE: usize = 20;
const COST_OF_ANOTHER_FRESH: usize = 8;
const COST_OF_ANOTHER_WANTED: usize = 1;
const COST_OF_ANOTHER_NAMED: usize = 5;
const COST_OF_A_SAMPLE: usize = 4;
const COST_OF_A_NAMED_VISIT: usize = 8;
const COST_OF_A_SETTING: usize = 24;
const COST_OF_A_VISIT: usize = 36;
const SAMPLES_FOR_ONE: usize = 4;
const VISITS_FOR_ONE: usize = 4;
const PLACES_FOR_ONE: usize = 3;

/// Every so many tries follow what the addon's own conditions ask for.
const TRIES_FOR_A_HUNTED: usize = 4;

/// Longer than a toast stays.
const PATIENCE_MS: f64 = 4000.0;

/// Longer than an addon usually lets several changes gather before it draws.
const GLANCE_MS: f64 = 300.0;

/// How often a patient phone looks after each step.
const PATIENT_LOOKS: usize = 2;

const TICKS_OF_A_WAIT: usize = 3;
const HELD_MESSAGE: &str = "hold message-row";
const MENU_FUNCTION: &str = "message_action";
const SHORTEST_IDENTIFIER: usize = 4;

const STYLED_WORDS: &str = "spans";

/// What a person sees of a part, without what only moves or measures it.
const SEEN: [&str; 11] = [
    "background",
    "backgroundGradient",
    "blur",
    "borderColor",
    "color",
    "height",
    "hidden",
    "radius",
    "tint",
    "uri",
    "value",
];

/// What a phone does that a person notices away from its screen.
const FELT: [&str; 12] = [
    "alert",
    "announce",
    "clipboard",
    "clipboardImage",
    "composer",
    "haptic",
    "motion",
    "notification",
    "share",
    "sound",
    "speak",
    "tooltip",
];

/// What differs between the phone without the addon and the one with it after the same steps.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Contrast {
    Screen {
        element: String,
        property: Option<String>,
        without: String,
        with: String,
        /// Where the addon's main file makes it, when it is known.
        offset: Option<usize>,
    },
    /// Sounds, vibrations, notes and other things only one phone did.
    Felt {
        without: Vec<String>,
        with: Vec<String>,
    },
    /// Requests only one phone sent.
    Sent {
        without: Vec<String>,
        with: Vec<String>,
    },
}

impl Contrast {
    /// Whether it is the same but for numbers, such as the time of a message.
    fn is_like(&self, other: &Self) -> bool {
        let without_numbers = |lists: [&Vec<String>; 2]| {
            lists.map(|list| list.iter().map(|one| kind_of(one)).collect::<Vec<_>>())
        };

        match (self, other) {
            (
                Self::Screen {
                    element,
                    property,
                    without,
                    with,
                    ..
                },
                Self::Screen {
                    element: other_element,
                    property: other_property,
                    without: other_without,
                    with: other_with,
                    ..
                },
            ) => {
                property == other_property
                    && [element, without, with].map(|text| kind_of(text))
                        == [other_element, other_without, other_with].map(|text| kind_of(text))
            }
            (
                Self::Felt { without, with },
                Self::Felt {
                    without: other_without,
                    with: other_with,
                },
            )
            | (
                Self::Sent { without, with },
                Self::Sent {
                    without: other_without,
                    with: other_with,
                },
            ) => without_numbers([without, with]) == without_numbers([other_without, other_with]),
            _ => false,
        }
    }

    fn is_noticed(&self) -> bool {
        !matches!(self, Self::Sent { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Effect {
    pub attempt: Attempt,
    pub contrasts: Vec<Contrast>,
    /// Where it was found.
    pub place: Place,
}

impl Effect {
    /// Whether a person sees, hears or feels it.
    pub fn is_noticed(&self) -> bool {
        self.contrasts.iter().any(Contrast::is_noticed)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    pub tries: usize,
    /// An effect that only changes requests stays here until a better one is found.
    pub found: Option<Effect>,
    pub done: bool,
}

/// The screen and everything else after one step.
#[derive(Clone, Debug)]
struct Look {
    screen: Option<Part>,
    felt: Vec<String>,
    sent: Vec<String>,
}

/// An element, its property, and what it says on both phones, all without numbers.
type Sign = (String, Option<String>, String, String);

type Noise = BTreeSet<Sign>;

fn sign_of(difference: &Difference) -> Sign {
    (
        kind_of(&difference.element),
        difference.property.clone(),
        kind_of(&difference.shows),
        kind_of(&difference.drawn_again),
    )
}

/// What only `all` holds. The same thing with another number, such as a time, is not different.
fn only_in(all: &[String], others: &[String]) -> Vec<String> {
    let mut left = others.to_vec();

    all.iter()
        .filter(
            |one| match left.iter().position(|other| kind_of(other) == kind_of(one)) {
                Some(place) => {
                    left.swap_remove(place);
                    false
                }
                None => true,
            },
        )
        .cloned()
        .collect()
}

fn unlike(without: &[String], with: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let [gone, come] = [only_in(without, with), only_in(with, without)];

    (!gone.is_empty() || !come.is_empty()).then_some((gone, come))
}

impl Look {
    fn has_something_new(&self) -> bool {
        !self.felt.is_empty()
            || !self.sent.is_empty()
            || self.screen.as_ref().is_some_and(Part::has_maker)
    }

    fn on_screen(&self, with: &Self) -> Vec<Difference> {
        let (Some(before), Some(after)) = (&self.screen, &with.screen) else {
            return Vec::new();
        };

        let mut found = changed_from(before, after);
        found.retain(is_the_addons);

        found
    }

    fn contrasts(&self, with: &Self, noise: &Noise) -> Vec<Contrast> {
        let mut differences = self.on_screen(with);
        differences.retain(|difference| !noise.contains(&sign_of(difference)));
        differences.sort_by_key(|difference| !difference.is_made());
        let says_something = differences.iter().any(is_in_words);

        let on_screen = differences
            .into_iter()
            .filter(|difference| is_in_words(difference) == says_something)
            .map(|difference| Contrast::Screen {
                offset: difference.offset(),
                element: difference.element,
                property: difference.property,
                without: difference.shows,
                with: difference.drawn_again,
            });
        let felt =
            unlike(&self.felt, &with.felt).map(|(without, with)| Contrast::Felt { without, with });
        let sent =
            unlike(&self.sent, &with.sent).map(|(without, with)| Contrast::Sent { without, with });

        on_screen.chain(felt).chain(sent).collect()
    }
}

/// The first step after which the two phones differ, and how. What a person notices goes before requests.
fn first_contrast(
    without: &[Look],
    with: &[Look],
    noise: &Noise,
) -> Option<(usize, Vec<Contrast>)> {
    let each: Vec<Vec<Contrast>> = without
        .iter()
        .zip(with)
        .map(|(without, with)| without.contrasts(with, noise))
        .collect();
    let noticed = each
        .iter()
        .position(|contrasts| contrasts.iter().any(Contrast::is_noticed));
    let step = noticed.or_else(|| each.iter().position(|contrasts| !contrasts.is_empty()))?;

    Some((step, each[step].clone()))
}

fn is_in_words(difference: &Difference) -> bool {
    difference.is_in_words() || difference.property.as_deref() == Some(STYLED_WORDS)
}

/// Whether the addon is known to have made it, or a person sees more than another time.
fn is_the_addons(difference: &Difference) -> bool {
    let is_same_part = difference.property.is_none()
        && !difference.shows.is_empty()
        && difference.shows == difference.drawn_again;

    if is_same_part {
        return false;
    }

    let is_only_later = difference.shows != difference.drawn_again
        && kind_of(&difference.shows) == kind_of(&difference.drawn_again);

    let is_seen = is_in_words(difference)
        || difference
            .property
            .as_deref()
            .is_some_and(|property| SEEN.contains(&property));

    is_seen && (difference.is_made() || !is_only_later)
}

fn is_felt(effect: &Value) -> bool {
    effect["kind"]
        .as_str()
        .is_some_and(|kind| FELT.contains(&kind))
}

/// Whether a person who only holds the phone can do or see this.
fn is_showable(deed: &Deed) -> bool {
    !matches!(
        deed,
        Deed::Shown { .. } | Deed::Restart | Deed::Timer { .. } | Deed::Unstored
    )
}

/// Whether it can bring texts that were not on the phone before.
fn is_content(deed: &Deed) -> bool {
    matches!(
        deed,
        Deed::Gateway { .. } | Deed::Say { .. } | Deed::Type { .. } | Deed::Answer(_)
    )
}

fn is_the_addons_alone(deed: &Deed) -> bool {
    matches!(
        deed,
        Deed::Setting { .. } | Deed::Restart | Deed::Timer { .. } | Deed::Shown { .. }
    )
}

/// Every other choice of the addon's settings, each before a message with something of everything.
fn set_first(hunt: &Hunt, sample: Vec<Deed>) -> Vec<Vec<Deed>> {
    hunt.settings
        .iter()
        .flat_map(|setting| {
            setting.values.iter().skip(1).map(|value| Deed::Setting {
                key: setting.key.clone(),
                value: value.clone(),
                free: setting.free,
            })
        })
        .map(|changed| core::iter::once(changed).chain(sample.clone()).collect())
        .collect()
}

fn source_of(plugin: &str) -> String {
    let _held = host::lock();

    host::find(plugin)
        .map(|found| String::from_utf8_lossy(unsafe { &(*found).package.source }).into_owned())
        .unwrap_or_default()
}

fn named_in(source: &str) -> BTreeSet<String> {
    source
        .split('"')
        .skip(1)
        .step_by(2)
        .map(|word| word.trim_end_matches(':').to_owned())
        .filter(|word| {
            word.len() >= SHORTEST_IDENTIFIER
                && word
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || "._-".contains(letter))
        })
        .collect()
}

/// One phone that does the same steps with an addon and without it.
pub struct Search {
    hunt: Hunt,
    /// What to try, the likeliest and shortest first.
    planned: BTreeMap<(usize, usize), Attempt>,
    /// How often each kind of control was planned to be pressed, wherever it is.
    alike: BTreeMap<(String, bool), usize>,
    /// The words between quotes in the addon's code, among them the elements it changes.
    named: BTreeSet<String>,
    /// Whether it adds something to the menu of a held message.
    adds_to_menus: bool,
    /// What the controls of the first screen say.
    usual: BTreeSet<String>,
    planned_before: usize,
    doubts: BTreeMap<Sign, usize>,
    noise: Noise,
    tries: usize,
    place: Place,
    found: Option<Effect>,
    deadline: Option<Instant>,
    only_screen: bool,
}

impl Search {
    pub fn begin(simulator: &mut Simulator, plugin: &str, seed: u64) -> Result<Self, String> {
        simulator.set_unseen(true);
        simulator.count_requests(Some(Outbox::default()));
        let hunt = Hunt::begin(simulator, plugin, seed)?;

        let source = source_of(plugin);
        let named = named_in(&source);
        let samples = samples(simulator, &hunt.events);
        let first_sample = samples.first().cloned().unwrap_or_default();
        let visits = screens::visits(simulator);

        let mut search = Self {
            hunt,
            planned: BTreeMap::new(),
            alike: BTreeMap::new(),
            named,
            adds_to_menus: source.contains(MENU_FUNCTION),
            usual: BTreeSet::new(),
            planned_before: 0,
            doubts: BTreeMap::new(),
            noise: Noise::new(),
            tries: 0,
            place: Place::of(simulator),
            found: None,
            deadline: None,
            only_screen: false,
        };

        search.plan(0, Attempt::from_start(Vec::new()));

        for (place, deeds) in samples.into_iter().enumerate() {
            search.plan(
                COST_OF_A_SAMPLE + place / SAMPLES_FOR_ONE,
                Attempt::from_start(deeds),
            );
        }

        for (place, deeds) in set_first(&search.hunt, first_sample)
            .into_iter()
            .enumerate()
        {
            search.plan(COST_OF_A_SETTING + place, Attempt::from_start(deeds));
        }

        for (place, deeds) in visits.into_iter().enumerate() {
            let is_named = matches!(
                deeds.as_slice(),
                [Deed::Open { route }] if simulator.screen_shows_any(route, &search.named)
            );

            let cost = if is_named {
                COST_OF_A_NAMED_VISIT
            } else {
                COST_OF_A_VISIT
            };

            search.plan(cost + place / VISITS_FOR_ONE, Attempt::from_start(deeds));
        }

        Ok(search)
    }

    fn plan(&mut self, cost: usize, attempt: Attempt) {
        self.planned.insert((cost, self.planned_before), attempt);
        self.planned_before += 1;
    }

    fn look(&mut self, simulator: &mut Simulator) -> Look {
        let plugin = self.hunt.plugin.clone();
        let sent = simulator
            .take_sent()
            .into_iter()
            .filter(|sent| !sent.only_reads())
            .map(|sent| format!("{} {} {}", sent.method, sent.address, sent.body))
            .collect();
        let felt = core::mem::take(&mut self.hunt.effects)
            .iter()
            .filter(|effect| is_felt(effect))
            .map(Value::to_string)
            .collect();

        Look {
            screen: (!screens::is_astrals_page(simulator)).then(|| look(simulator, &plugin)),
            felt: if self.only_screen { Vec::new() } else { felt },
            sent: if self.only_screen { Vec::new() } else { sent },
        }
    }

    /// Looks soon after something happened, and once more after slow answers can have come when it is patient.
    fn look_after(&mut self, simulator: &mut Simulator, is_patient: bool, looks: &mut Vec<Look>) {
        self.hunt.wait(simulator, GLANCE_MS);
        looks.push(self.look(simulator));

        if is_patient {
            self.hunt.wait(simulator, PATIENCE_MS);
            looks.push(self.look(simulator));
        }
    }

    /// Does `attempt` and looks after every step. A patient phone first lets the addon end what it still holds back.
    fn see(
        &mut self,
        simulator: &mut Simulator,
        attempt: &Attempt,
        with_addon: bool,
        is_patient: bool,
    ) -> Vec<Look> {
        if is_patient {
            host::set_enabled(&self.hunt.plugin, false);
            self.hunt.wait(simulator, GLANCE_MS);
        }

        self.hunt.reset_without(simulator, attempt.seed, true);

        if with_addon {
            host::set_enabled(&self.hunt.plugin, true);
        }

        let mut looks = Vec::new();
        self.look_after(simulator, is_patient, &mut looks);

        for deed in &attempt.deeds {
            if with_addon || !is_the_addons_alone(deed) {
                self.hunt.perform(simulator, deed);
            }

            self.look_after(simulator, is_patient, &mut looks);
        }

        looks
    }

    /// What `attempt` does differently every time, with what differs between two runs of one phone left out.
    /// The second pair runs in the other order, so that something that only comes with time does not repeat.
    fn compared(&mut self, simulator: &mut Simulator, attempt: &Attempt) -> Option<Effect> {
        let [without, with, with_again, without_again] = [false, true, true, false]
            .map(|with_addon| self.see(simulator, attempt, with_addon, true));
        let without = [without, without_again];
        let with = [with, with_again];
        let mut noise = self.noise.clone();

        for [first, second] in [&without, &with] {
            for (left, right) in first.iter().zip(second) {
                noise.extend(left.on_screen(right).iter().map(sign_of));
            }
        }

        let [once, again] = [0, 1].map(|run| first_contrast(&without[run], &with[run], &noise));
        let ((step, once), (step_again, again)) = once.zip(again)?;
        let contrasts: Vec<_> = once
            .into_iter()
            .filter(|contrast| again.iter().any(|other| contrast.is_like(other)))
            .collect();

        let step = step / PATIENT_LOOKS;

        if step != step_again / PATIENT_LOOKS || contrasts.is_empty() {
            return None;
        }

        Some(Effect {
            attempt: attempt.with(attempt.deeds[..step].to_vec()),
            contrasts,
            place: self.place.clone(),
        })
    }

    /// Fewer steps that still show something as noticeable.
    fn shrunk(&mut self, simulator: &mut Simulator, mut smallest: Effect) -> Effect {
        let mut place = smallest.attempt.deeds.len();

        while place > 0 && smallest.attempt.deeds.len() > 1 && !self.is_late() {
            place -= 1;
            let mut fewer = smallest.attempt.clone();
            fewer.deeds.remove(place);

            if let Some(found) = self.compared(simulator, &fewer)
                && found.is_noticed() >= smallest.is_noticed()
            {
                place = place.min(found.attempt.deeds.len());
                smallest = found;
            }
        }

        self.simplified(simulator, smallest)
    }

    /// The same steps with shorter texts.
    fn simplified(&mut self, simulator: &mut Simulator, mut smallest: Effect) -> Effect {
        let mut left: usize = MOST_SIMPLIFIED;

        for place in 0..smallest.attempt.deeds.len() {
            while let Some(found) = simpler(&smallest.attempt.deeds[place])
                .into_iter()
                .filter_map(|deed| {
                    left = left.checked_sub(1).filter(|_| !self.is_late())?;
                    let mut changed = smallest.attempt.clone();
                    changed.deeds[place] = deed;
                    self.compared(simulator, &changed)
                })
                .find(|found| {
                    found.is_noticed() >= smallest.is_noticed()
                        && found.attempt.deeds.len() == smallest.attempt.deeds.len()
                })
            {
                smallest = found;
            }
        }

        smallest
    }

    fn doubt(&mut self, contrasts: &[Contrast]) {
        for contrast in contrasts {
            let Contrast::Screen {
                element,
                property,
                without,
                with,
                ..
            } = contrast
            else {
                continue;
            };

            let sign = (
                kind_of(element),
                property.clone(),
                kind_of(without),
                kind_of(with),
            );
            let doubts = self.doubts.entry(sign.clone()).or_default();
            *doubts += 1;

            if *doubts >= MOST_DOUBTS {
                self.noise.insert(sign);
            }
        }
    }

    /// Plans to press what the screen shows after `attempt`.
    fn look_around(&mut self, simulator: &mut Simulator, attempt: &Attempt) {
        if attempt.deeds.len() >= MOST_STEPS {
            return;
        }

        let seen = screens::seen(simulator);

        if attempt.deeds.is_empty() {
            self.usual = seen.iter().map(|control| control.words.clone()).collect();
        }

        let brings_content = attempt.deeds.last().is_some_and(is_content);

        let steps = attempt
            .deeds
            .iter()
            .filter(|deed| !matches!(deed, Deed::Open { .. }))
            .count();

        for (place, control) in seen.into_iter().enumerate() {
            let is_fresh = brings_content && !self.usual.contains(&control.words);
            let is_named = self
                .named
                .contains(control.identifier.split(':').next().unwrap_or_default())
                || (self.adds_to_menus && control.kind == HELD_MESSAGE);

            let of_another_alike = match (is_fresh, is_named) {
                (true, true) => COST_OF_ANOTHER_WANTED,
                (false, true) => COST_OF_ANOTHER_NAMED,
                (true, false) => COST_OF_ANOTHER_FRESH,
                (false, false) => COST_OF_ANOTHER_ALIKE,
            };

            let alike = self.alike.entry((control.kind, is_fresh)).or_default();
            let cost = steps * COST_OF_A_STEP
                + if is_named { 0 } else { COST_OF_A_STEP }
                + if is_fresh { 0 } else { place / PLACES_FOR_ONE }
                + *alike * of_another_alike;
            *alike += 1;

            let mut further = attempt.clone();
            further.deeds.push(control.deed);
            self.plan(cost, further);
        }
    }

    fn next(&mut self) -> Attempt {
        if !self.tries.is_multiple_of(TRIES_FOR_A_HUNTED)
            && let Some((_, attempt)) = self.planned.pop_first()
        {
            return attempt;
        }

        self.hunt.next()
    }

    /// Whether a found effect cannot get any better.
    pub fn is_done(&self) -> bool {
        self.found.as_ref().is_some_and(Effect::is_noticed)
    }

    /// Tries one more thing with the addon and without it.
    pub fn step(&mut self, simulator: &mut Simulator) {
        if self.is_done() {
            return;
        }

        self.tries += 1;
        let attempt = self.next();
        self.hunt.trials += 1;
        let with = self.see(simulator, &attempt, true, false);
        let has_something_new = with.iter().any(Look::has_something_new);
        self.hunt.learn(simulator, &attempt);

        if self.hunt.failure().is_some() {
            return;
        }

        self.look_around(simulator, &attempt);

        if !attempt.deeds.iter().all(is_showable) {
            return;
        }

        let brings_content = attempt.deeds.is_empty() || attempt.deeds.iter().any(is_content);

        if !brings_content && !has_something_new {
            return;
        }

        let without = self.see(simulator, &attempt, false, false);

        let Some((step, doubted)) = first_contrast(&without, &with, &self.noise) else {
            return;
        };

        if self.found.is_some() && !doubted.iter().any(Contrast::is_noticed) {
            return;
        }

        let suspect = attempt.with(attempt.deeds[..step].to_vec());

        match self.compared(simulator, &suspect) {
            Some(found) => self.keep(simulator, found),
            None => {
                self.doubt(&doubted);
            }
        }
    }

    fn keep(&mut self, simulator: &mut Simulator, found: Effect) {
        if self.found.is_none() || found.is_noticed() {
            self.found = Some(self.shrunk(simulator, found));
        }
    }

    pub fn finish_by(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    pub fn look_only(&mut self) {
        self.only_screen = true;
    }

    pub fn pass_over(&mut self) {
        let Some(found) = self.found.take() else {
            return;
        };

        for _ in 0..MOST_DOUBTS {
            self.doubt(&found.contrasts);
        }
    }

    fn is_late(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() > deadline)
    }

    pub fn report(&self) -> Shown {
        Shown {
            tries: self.tries,
            found: self.found.clone(),
            done: self.is_done(),
        }
    }

    pub fn show(&mut self, simulator: &mut Simulator, attempt: &Attempt, with_addon: bool) {
        self.see(simulator, attempt, with_addon, true);
    }

    pub fn end(self, simulator: &mut Simulator) {
        simulator.count_requests(None);
        self.hunt.end(simulator);
        simulator.set_unseen(false);
    }
}

impl Hunt {
    fn wait(&mut self, simulator: &mut Simulator, length_ms: f64) {
        for _ in 0..TICKS_OF_A_WAIT {
            let step = length_ms / TICKS_OF_A_WAIT as f64;
            simulator.phone().skip(step);
            self.now_ms += step;
            let mut tick = simulator.tick(self.now_ms);
            self.effects.append(&mut tick.effects);
        }
    }
}

struct Outlined<'a> {
    plugin: &'a str,
    element: &'a str,
    property: Option<&'a str>,
    with: &'a str,
}

impl Outlined<'_> {
    fn is_changed(&self, node: &Value, element: &str) -> bool {
        self.property.is_some_and(|property| {
            kind_of(element) == kind_of(self.element)
                && shortened(&plain(&node["props"][property])) == self.with
        })
    }

    /// Whether the addon put this part into the element, and it says what was found.
    fn is_added(&self, node: &Value, parent: &str) -> bool {
        self.property.is_none()
            && kind_of(parent) == kind_of(self.element)
            && made_by(self.plugin, node).is_some()
            && self.says(&Part::of(node, self.plugin).words())
    }

    fn says(&self, words: &str) -> bool {
        self.with.ends_with(WITHOUT_TEXT) || (!words.is_empty() && self.with.contains(words))
    }

    fn collect(&self, node: &Value, parent: &str, found: &mut Vec<i64>) {
        let own = general(routes::id_of(node));
        let element = if own.is_empty() { parent } else { &own };

        if self.is_changed(node, element) || self.is_added(node, parent) {
            found.extend(node["id"].as_i64());
            return;
        }

        for child in node["children"].as_array().into_iter().flatten() {
            self.collect(child, element, found);
        }
    }
}

/// The parts of the shown screen that `contrasts` are about.
pub fn outlined(simulator: &mut Simulator, plugin: &str, contrasts: &[Contrast]) -> Vec<i64> {
    let tree = simulator.phone().tree().unwrap_or_default();
    let mut found = Vec::new();

    for contrast in contrasts {
        if let Contrast::Screen {
            element,
            property,
            with,
            ..
        } = contrast
        {
            Outlined {
                plugin,
                element,
                property: property.as_deref(),
                with,
            }
            .collect(&tree, "", &mut found);
        }
    }

    found.sort_unstable();
    found.dedup();

    found
}

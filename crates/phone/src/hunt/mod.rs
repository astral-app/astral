//! Looks for events, messages and settings that make a plugin fail, guided by which way each of
//! its conditions went and by the values they compared.

mod answers;
pub mod effect;
mod mutate;
pub mod place;
mod samples;
mod screens;
mod seeds;
pub mod shorten;
mod shown;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use astral_core::app;
use astral_core::lua::branches::{self, BranchKind, Operand, Site};
use astral_core::lua::host::{self, activity};
use astral_pluto_vm::randomness;
use astral_world::Dice;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::addon_test::{Rules, Standing};
use crate::simulator::{Moment, Simulator};
use crate::web::WebAnswer;
use mutate::{Material, mutated, simpler, substitutions};

const MOST_WAITING: usize = 4000;
const MOST_KEPT: usize = 60;
const MOST_SHRINKS: usize = 200;
const MOST_PRESSES: usize = 5;
const MOST_TICKS: usize = 4;
const TICK_MS: f64 = 50.0;
const SHOWN_PAIRS: usize = 4;
const MOST_OTHER_KINDS: usize = 40;
const REPLAYED_ANSWERS_MS: f64 = 10_000.0;
const LONGEST_WAIT_TICKS: usize = 200;
const RULE: &str = "rule";
const OUT_OF_BUDGET: &str = "exceeded its instruction budget";

/// One thing done to the plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Deed {
    Gateway {
        event: Value,
    },
    Say {
        text: String,
    },
    Setting {
        key: String,
        value: Value,
        #[serde(default)]
        free: bool,
    },
    Timer {
        nth: usize,
    },
    System {
        event: String,
    },
    Open {
        route: String,
    },
    Press {
        label: String,
        #[serde(default)]
        after: usize,
        #[serde(default)]
        hold: bool,
    },
    Type {
        label: String,
        #[serde(default)]
        after: usize,
        text: String,
    },
    Link {
        url: String,
    },
    Sent {
        op: i64,
        data: Value,
    },
    Shown {
        id: String,
        element: String,
    },
    Restart,
    /// Discord draws messages that are not in its store.
    Unstored,
    /// A server answers requests for one address, those that wait for it included.
    Answer(WebAnswer),
}

/// The route of the settings page of the addon that is tried.
pub const OWN_SETTINGS: &str = "addon.settings";

/// A setting of the plugin, its default first among the values worth trying.
struct Setting {
    key: String,
    values: Vec<Value>,
    free: bool,
}

impl Setting {
    fn deed(&self, dice: &mut Dice) -> Option<Deed> {
        Some(Deed::Setting {
            key: self.key.clone(),
            value: dice.pick(&self.values)?.clone(),
            free: self.free,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Failure {
    pub stage: String,
    pub message: String,
    pub chunk: String,
    pub line: Option<usize>,
}

impl Failure {
    fn new(stage: &str, message: &str) -> Self {
        let place = message.lines().next().and_then(|first| {
            first.match_indices(':').find_map(|(at, _)| {
                let digits: String = first[at + 1..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                let ends = first[at + 1 + digits.len()..].starts_with(':');

                (ends && !digits.is_empty()).then(|| (first[..at].to_owned(), digits.parse().ok()))
            })
        });
        let (chunk, line) = place.unwrap_or_default();

        Self {
            stage: stage.to_owned(),
            message: message.to_owned(),
            chunk,
            line,
        }
    }

    /// What two failures with the same cause have in common.
    fn key(&self) -> String {
        if self.message.contains(OUT_OF_BUDGET) {
            return self.cause();
        }

        format!("{}:{:?}", self.cause(), self.line)
    }

    /// What stays the same when the code around it changes.
    fn cause(&self) -> String {
        let mut quoted = false;
        let said: String = self
            .message
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|character| {
                if matches!(character, '\'' | '"') {
                    quoted = !quoted;
                }

                !quoted && !character.is_ascii_digit()
            })
            .collect();

        if self.message.contains(OUT_OF_BUDGET) {
            return format!("{}:{OUT_OF_BUDGET}", self.chunk);
        }

        format!("{}:{said}", self.chunk)
    }
}

/// Deeds with the start of the random numbers the plugin gets while they are done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub seed: u32,
    pub deeds: Vec<Deed>,
}

impl Attempt {
    fn from_start(deeds: Vec<Deed>) -> Self {
        Self { seed: 0, deeds }
    }

    fn with(&self, deeds: Vec<Deed>) -> Self {
        Self {
            seed: self.seed,
            deeds,
        }
    }

    /// What happens after the plugin's last start, with the random numbers it got then.
    fn since_last_start(&self) -> Option<Self> {
        let place = self.deeds.iter().rposition(|deed| *deed == Deed::Restart)?;
        let starts = self.deeds[..=place]
            .iter()
            .filter(|deed| **deed == Deed::Restart)
            .count();

        Some(Self {
            seed: self.seed.wrapping_add(starts as u32),
            deeds: self.deeds[place + 1..].to_vec(),
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Crash {
    pub failure: Failure,
    pub attempt: Attempt,
    pub trial: usize,
}

/// A way of a condition nothing took yet, with the values it compared.
#[derive(Debug, Serialize)]
pub struct MissedWay {
    pub chunk: String,
    pub line: usize,
    pub text: String,
    pub side: bool,
    pub compared: Vec<(Operand, Operand)>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub trials: usize,
    pub ways: usize,
    pub taken: usize,
    pub missed: Vec<MissedWay>,
    pub crashes: Vec<Crash>,
    /// Failures that did not happen again when the same things were done once more.
    pub unrepeated: Vec<Crash>,
}

pub struct Hunt {
    plugin: String,
    dice: Dice,
    events: Vec<Value>,
    settings: Vec<Setting>,
    entries: Vec<Attempt>,
    /// What earlier hunts learned, done before anything else.
    known: VecDeque<Attempt>,
    waiting: VecDeque<Attempt>,
    leads: VecDeque<Attempt>,
    /// Things to press on screens that earlier tries opened, deepest first.
    presses: VecDeque<Attempt>,
    /// What servers could answer to the requests that earlier tries made.
    answers: VecDeque<Attempt>,
    reached: BTreeSet<(usize, bool)>,
    pairs: BTreeMap<usize, Vec<(Operand, Operand)>>,
    sites: Vec<Site>,
    /// The addresses asked and the fields missed so far.
    asked: BTreeSet<String>,
    /// The last answer from each address that led somewhere new.
    useful: BTreeMap<String, WebAnswer>,
    /// Failures that only showed a wrong guess about the kind of a field.
    misguessed: BTreeSet<String>,
    touched: BTreeSet<String>,
    pressed: BTreeSet<String>,
    strayed: bool,
    crashes: BTreeMap<String, Crash>,
    unrepeated: BTreeMap<String, Crash>,
    trials: usize,
    /// What the phone did since the last start.
    effects: Vec<Value>,
    now_ms: f64,
    start: Moment,
    /// What the addon's author says must hold.
    rules: Vec<Rules>,
}

fn settings_of(plugin: &str) -> Vec<Setting> {
    let _held = host::lock();

    let Some(plugin) = host::find(plugin) else {
        return Vec::new();
    };

    let plugin = unsafe { &*plugin };
    let chosen = plugin.switches.iter().map(|switch| {
        let values = if switch.number {
            vec![
                json!(switch.fallback_number),
                json!(switch.minimum),
                json!(switch.maximum),
            ]
        } else if switch.options.is_empty() {
            vec![json!(switch.fallback), json!(!switch.fallback)]
        } else {
            core::iter::once(&switch.fallback_choice)
                .chain(switch.options.iter().map(|option| &option.value))
                .map(|value| json!(value))
                .collect()
        };

        Setting {
            key: switch.key.clone(),
            values,
            free: switch.number,
        }
    });
    let written = plugin.text_settings.iter().map(|text| Setting {
        key: text.key.clone(),
        values: vec![
            json!(text.fallback),
            json!(""),
            json!("a"),
            json!("%"),
            json!("1, 2"),
        ],
        free: true,
    });

    chosen.chain(written).collect()
}

/// A setting with every value worth trying, its default first.
#[derive(Clone, Debug)]
pub(crate) struct Choices {
    pub key: String,
    pub values: Vec<Value>,
}

pub(crate) fn choices(plugin: &str) -> Vec<Choices> {
    settings_of(plugin)
        .into_iter()
        .map(|Setting { key, values, .. }| Choices { key, values })
        .collect()
}

/// The settings of `plugin` with their defaults.
pub(crate) fn fallbacks(plugin: &str) -> Vec<(String, Value)> {
    settings_of(plugin)
        .into_iter()
        .filter_map(|setting| Some((setting.key, setting.values.into_iter().next()?)))
        .collect()
}

pub(crate) fn set(plugin: &str, key: &str, value: &Value) {
    match value {
        Value::Bool(on) => host::ui::set_switch(plugin, key, *on),
        Value::Number(number) => {
            host::ui::set_number(plugin, key, number.as_f64().unwrap_or_default());
        }
        Value::String(text) => {
            let is_choice = {
                let _held = host::lock();
                host::find(plugin).is_some_and(|plugin| {
                    unsafe { &*plugin }
                        .switches
                        .iter()
                        .any(|switch| switch.key == key)
                })
            };

            if is_choice {
                host::ui::set_choice(plugin, key, text);
            } else {
                host::ui::set_text(plugin, key, text);
            }
        }
        _ => {}
    }
}

impl Hunt {
    /// Reloads `plugin` with its branches marked. The same `seed` always hunts the same way, and
    /// every try starts from how Discord is now.
    pub fn begin(simulator: &mut Simulator, plugin: &str, seed: u64) -> Result<Self, String> {
        {
            let _held = host::lock();
            let found = host::find(plugin).ok_or_else(|| format!("{plugin} is not installed"))?;

            if unsafe { (*found).signed } {
                return Err(format!(
                    "{plugin} is a released copy; open its source first"
                ));
            }
        }

        branches::set_hunting(true);
        activity::record(true);
        simulator.web.keep_everything(true);
        restart(plugin);
        let events = seeds::events(simulator.server(), simulator.channel());
        let settings = settings_of(plugin);
        let mut waiting: VecDeque<_> = seeds::first_deeds(&events).into();

        for setting in &settings {
            for value in setting.values.iter().skip(1) {
                let changed = Deed::Setting {
                    key: setting.key.clone(),
                    value: value.clone(),
                    free: setting.free,
                };

                waiting.push_back(
                    core::iter::once(changed)
                        .chain(events.first().map(|event| Deed::Gateway {
                            event: event.clone(),
                        }))
                        .collect(),
                );
            }
        }

        waiting.extend(seeds::LINKS.map(|url| {
            vec![Deed::Link {
                url: url.to_owned(),
            }]
        }));
        waiting.extend(
            seeds::sent(simulator.server(), simulator.channel())
                .into_iter()
                .chain(shown::elements(plugin))
                .map(|deed| vec![deed]),
        );
        waiting.extend(screens::visits(simulator));

        let mut dice = Dice::new(seed);
        let waiting = waiting
            .into_iter()
            .map(|deeds| Attempt {
                seed: dice.roll() as u32,
                deeds,
            })
            .collect();

        Ok(Self {
            plugin: plugin.to_owned(),
            dice,
            events,
            settings,
            entries: Vec::new(),
            known: VecDeque::new(),
            waiting,
            leads: VecDeque::new(),
            presses: VecDeque::new(),
            answers: VecDeque::new(),
            reached: BTreeSet::new(),
            pairs: BTreeMap::new(),
            sites: Vec::new(),
            asked: BTreeSet::new(),
            useful: BTreeMap::new(),
            misguessed: BTreeSet::new(),
            touched: BTreeSet::new(),
            pressed: BTreeSet::new(),
            strayed: false,
            crashes: BTreeMap::new(),
            unrepeated: BTreeMap::new(),
            trials: 0,
            effects: Vec::new(),
            now_ms: simulator.now_ms(),
            start: simulator.save_moment(),
            rules: Vec::new(),
        })
    }

    fn reset(&mut self, simulator: &mut Simulator, seed: u32, watches: bool) {
        self.reset_without(simulator, seed, watches);
        host::set_enabled(&self.plugin, true);
    }

    /// Puts everything back and leaves the plugin turned off.
    fn reset_without(&mut self, simulator: &mut Simulator, seed: u32, watches: bool) {
        let has_sheet = app::phoenix_sheets::close_all();
        let strayed = core::mem::take(&mut self.strayed) || has_sheet || app::page_open();

        if strayed {
            simulator.close_pages();
        }

        simulator.put_back(&self.start, strayed);

        for key in core::mem::take(&mut self.touched) {
            if let Some(setting) = self.settings.iter().find(|setting| setting.key == key) {
                set(&self.plugin, &key, &setting.values[0]);
            }
        }

        host::api::remove_storage(&self.plugin);
        host::set_enabled(&self.plugin, false);
        activity::clear();
        self.effects.clear();
        simulator.web.forget(watches);
        randomness::choose(Some(seed));
    }

    fn perform(&mut self, simulator: &mut Simulator, deed: &Deed) {
        if let Deed::Setting { key, .. } = deed {
            self.touched.insert(key.clone());
        }

        self.strayed |= matches!(
            deed,
            Deed::Open { .. } | Deed::Press { .. } | Deed::Type { .. }
        );

        act(simulator, &self.plugin, deed);
        self.pass(simulator);
    }

    /// Lets what was just done play out.
    fn pass(&mut self, simulator: &mut Simulator) {
        for _ in 0..MOST_TICKS {
            self.now_ms += TICK_MS;
            let mut tick = simulator.tick(self.now_ms);
            self.effects.append(&mut tick.effects);

            if tick.frames.is_empty()
                && tick.next.is_none_or(|next| next > TICK_MS)
                && !simulator.web.is_coming()
            {
                break;
            }
        }
    }

    fn failure(&self) -> Option<Failure> {
        activity::handle(&json!({}))["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["plugin"] == self.plugin && entry["error"].is_string())
            .map(|entry| {
                Failure::new(
                    entry["stage"].as_str().unwrap_or_default(),
                    entry["error"].as_str().unwrap_or_default(),
                )
            })
    }

    fn run(&mut self, simulator: &mut Simulator, attempt: &Attempt) -> Option<Failure> {
        self.run_watching(simulator, attempt, false)
    }

    fn run_watching(
        &mut self,
        simulator: &mut Simulator,
        attempt: &Attempt,
        watches: bool,
    ) -> Option<Failure> {
        self.reset(simulator, attempt.seed, watches);

        for rules in &mut self.rules {
            rules.forget();
        }

        let mut waits = false;

        for deed in &attempt.deeds {
            self.perform(simulator, deed);

            match self.standing(simulator) {
                Standing::Broken(problem) => {
                    return self.failure().or_else(|| Some(broken(&problem)));
                }
                standing => waits = standing == Standing::Waiting,
            }
        }

        if waits || attempt.deeds.is_empty() {
            self.wait_for_rules(simulator)
        } else {
            self.failure()
        }
    }

    fn standing(&mut self, simulator: &mut Simulator) -> Standing {
        let mut waits = false;

        for rules in &mut self.rules {
            match rules.check(simulator) {
                Standing::Kept => {}
                Standing::Waiting => waits = true,
                broken @ Standing::Broken(_) => return broken,
            }
        }

        if waits {
            Standing::Waiting
        } else {
            Standing::Kept
        }
    }

    /// Lets time pass until what has to come soon is there or late.
    fn wait_for_rules(&mut self, simulator: &mut Simulator) -> Option<Failure> {
        for _ in 0..LONGEST_WAIT_TICKS {
            match self.standing(simulator) {
                Standing::Kept => break,
                Standing::Broken(problem) => {
                    return self.failure().or_else(|| Some(broken(&problem)));
                }
                Standing::Waiting => self.tick(simulator),
            }
        }

        self.failure()
    }

    fn tick(&mut self, simulator: &mut Simulator) {
        self.now_ms += TICK_MS;
        self.effects
            .append(&mut simulator.tick(self.now_ms).effects);
    }

    /// Takes a test file's rules, which every try is then checked against.
    pub fn watch(
        &mut self,
        simulator: &mut Simulator,
        file: &str,
        source: &str,
    ) -> Result<(), String> {
        let Some(rules) = Rules::read(simulator, &self.plugin, file, source)? else {
            return Ok(());
        };

        if self.rules.is_empty() {
            self.known.push_front(Attempt::from_start(Vec::new()));
        }

        self.rules.push(rules);

        Ok(())
    }

    fn is_mine(&self, site: usize) -> bool {
        self.sites.get(site).is_some_and(|site| {
            site.chunk
                .strip_prefix(&self.plugin)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    fn learn(&mut self, simulator: &mut Simulator, attempt: &Attempt) {
        let reached = branches::drain();
        self.sites = branches::sites();
        let mut is_new = false;

        for side in reached.sides {
            is_new |= self.is_mine(side.0) && self.reached.insert(side);
        }

        for (site, left, right) in reached.pairs {
            if !self.is_mine(site) {
                continue;
            }

            is_new = true;

            if left != right && self.leads.len() < MOST_WAITING {
                let kind = self.sites[site].kind;
                self.leads.extend(
                    substitutions(&attempt.deeds, &left, &right, kind)
                        .into_iter()
                        .map(|deeds| attempt.with(deeds)),
                );
            }

            self.pairs.entry(site).or_default().push((left, right));
        }

        let unanswered = simulator.web.unanswered();
        let grown: Vec<_> = simulator
            .web
            .missing()
            .into_iter()
            .map(|(url, missing)| {
                (
                    answers::name_of(&url, &missing),
                    answers::grown(&attempt.deeds, &url, &missing),
                )
            })
            .filter(|(_, grown)| !grown.is_empty())
            .collect();

        for url in &unanswered {
            is_new |= self.asked.insert(answers::kind_of(url));
        }

        for (name, _) in &grown {
            is_new |= self.asked.insert(name.clone());
        }

        if is_new {
            self.entries.push(attempt.clone());
            let grown = grown.into_iter().flat_map(|(_, grown)| grown).collect();
            self.guess_answers(attempt, &unanswered, grown);
        }
    }

    /// Plans what the servers could say in a situation that led somewhere new.
    fn guess_answers(
        &mut self,
        attempt: &Attempt,
        unanswered: &BTreeSet<String>,
        mut further: Vec<Vec<Deed>>,
    ) {
        for deed in &attempt.deeds {
            if let Deed::Answer(answer) = deed {
                self.useful
                    .insert(answers::kind_of(&answer.url), answer.clone());
            }
        }

        if self.answers.len() >= MOST_WAITING {
            return;
        }

        for url in unanswered {
            let known = self.useful.get(&answers::kind_of(url)).map(|answer| {
                Deed::Answer(WebAnswer {
                    url: url.clone(),
                    ..answer.clone()
                })
            });

            further.extend(
                known
                    .into_iter()
                    .chain(answers::answers(url))
                    .map(|answer| {
                        let mut deeds = attempt.deeds.clone();
                        deeds.push(answer);
                        deeds
                    }),
            );
        }

        self.answers
            .extend(further.into_iter().map(|deeds| attempt.with(deeds)));
    }

    /// Whether `failure` goes away when a made-up field is given another kind of value.
    fn is_misguessed(
        &mut self,
        simulator: &mut Simulator,
        attempt: &Attempt,
        failure: &Failure,
    ) -> bool {
        answers::other_kinds(&attempt.deeds, &failure.message)
            .into_iter()
            .take(MOST_OTHER_KINDS)
            .any(|deeds| self.run(simulator, &attempt.with(deeds)).is_none())
    }

    fn next(&mut self) -> Attempt {
        if let Some(known) = self.known.pop_front() {
            return known;
        }

        let mut queues = [
            &mut self.leads,
            &mut self.waiting,
            &mut self.presses,
            &mut self.answers,
        ];
        let first = self.trials % queues.len();
        queues.rotate_left(first);
        let planned = queues.into_iter().find_map(VecDeque::pop_front);

        planned.unwrap_or_else(|| {
            mutated(
                &mut self.dice,
                &Material {
                    events: &self.events,
                    settings: &self.settings,
                    entries: &self.entries,
                },
            )
        })
    }

    fn shrunk(&mut self, simulator: &mut Simulator, attempt: Attempt, key: &str) -> Attempt {
        let mut smallest = attempt;
        let mut left = MOST_SHRINKS;

        let mut still_fails = |hunt: &mut Self, simulator: &mut Simulator, attempt: &Attempt| {
            left = left.saturating_sub(1);
            left > 0
                && hunt
                    .run(simulator, attempt)
                    .is_some_and(|failure| failure.key() == key)
        };

        let unseeded = Attempt {
            seed: 0,
            deeds: smallest.deeds.clone(),
        };

        if still_fails(self, simulator, &unseeded) {
            smallest = unseeded;
        }

        for place in (0..smallest.deeds.len()).rev() {
            let mut fewer = smallest.clone();
            fewer.deeds.remove(place);

            if still_fails(self, simulator, &fewer) {
                smallest = fewer;
            }
        }

        if let Some(started) = smallest.since_last_start()
            && still_fails(self, simulator, &started)
        {
            smallest = started;
        }

        for place in 0..smallest.deeds.len() {
            while let Some(simpler) = simpler(&smallest.deeds[place])
                .into_iter()
                .find_map(|deed| {
                    let mut changed = smallest.clone();
                    changed.deeds[place] = deed;
                    still_fails(self, simulator, &changed).then_some(changed)
                })
            {
                smallest = simpler;
            }
        }

        smallest
    }

    /// Remembers to press what the screen now shows, after doing `attempt` again.
    fn look_around(&mut self, simulator: &mut Simulator, attempt: &Attempt) {
        if attempt.deeds.len() >= MOST_PRESSES || self.presses.len() >= MOST_WAITING {
            return;
        }

        for press in screens::new_presses(simulator, &mut self.pressed) {
            let mut further = attempt.clone();
            further.deeds.push(press);
            self.presses.push_front(further);
        }
    }

    fn try_next(&mut self, simulator: &mut Simulator) {
        let attempt = self.next();
        let failure = self.run_watching(simulator, &attempt, true);
        self.trials += 1;
        self.learn(simulator, &attempt);

        let Some(failure) = failure else {
            self.look_around(simulator, &attempt);
            return;
        };

        let key = failure.key();

        if self.crashes.contains_key(&key) || self.misguessed.contains(&key) {
            return;
        }

        let repeats = self
            .run(simulator, &attempt)
            .is_some_and(|again| again.key() == key);

        let trial = self.trials;

        if !repeats {
            self.unrepeated.entry(key).or_insert(Crash {
                failure,
                attempt,
                trial,
            });
            return;
        }

        let attempt = self.shrunk(simulator, attempt, &key);

        if self.is_misguessed(simulator, &attempt, &failure) {
            self.misguessed.insert(key);
            return;
        }

        self.crashes.insert(
            key,
            Crash {
                failure,
                attempt,
                trial,
            },
        );
    }

    pub fn step(&mut self, simulator: &mut Simulator, trials: usize) {
        simulator.set_unseen(true);

        for _ in 0..trials {
            self.try_next(simulator);
        }

        simulator.set_unseen(false);
    }

    /// Does `attempt` once from the saved moment, without counting it as a try.
    pub fn try_out(&mut self, simulator: &mut Simulator, attempt: &Attempt) -> Option<Failure> {
        self.run(simulator, attempt)
    }

    /// Does what earlier hunts learned first.
    pub fn remember(&mut self, known: Vec<Attempt>) {
        self.known.extend(known);
    }

    /// The first attempts that led somewhere new. What was remembered and leads nowhere now is not among them.
    pub fn learned(&self) -> Vec<Attempt> {
        self.entries.iter().take(MOST_KEPT).cloned().collect()
    }

    pub fn crashes(&self) -> impl Iterator<Item = &Crash> {
        self.crashes.values()
    }

    pub fn report(&self) -> Report {
        let mine: Vec<(usize, &Site)> = self
            .sites
            .iter()
            .enumerate()
            .filter(|(id, site)| self.is_mine(*id) && site.is_branch())
            .collect();
        let sides = [false, true];
        let missed: Vec<MissedWay> = mine
            .iter()
            .flat_map(|(id, site)| sides.map(|side| (*id, *site, side)))
            .filter(|(id, _, side)| !self.reached.contains(&(*id, *side)))
            .map(|(_, site, side)| {
                let compared = self
                    .sites
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| {
                        matches!(other.kind, BranchKind::Comparison | BranchKind::Search)
                            && other.chunk == site.chunk
                            && other.line == site.line
                    })
                    .filter_map(|(id, _)| self.pairs.get(&id))
                    .flatten()
                    .take(SHOWN_PAIRS)
                    .cloned()
                    .collect();

                MissedWay {
                    chunk: site.chunk.clone(),
                    line: site.line,
                    text: site.text.clone(),
                    side,
                    compared,
                }
            })
            .collect();

        Report {
            trials: self.trials,
            ways: mine.len() * sides.len(),
            taken: mine.len() * sides.len() - missed.len(),
            missed,
            crashes: self.crashes.values().cloned().collect(),
            unrepeated: self
                .unrepeated
                .iter()
                .filter(|(key, _)| !self.crashes.contains_key(*key))
                .map(|(_, crash)| crash.clone())
                .collect(),
        }
    }

    /// Puts the plugin's settings back and runs it unmarked again.
    pub fn end(mut self, simulator: &mut Simulator) {
        self.reset(simulator, 0, false);
        simulator.web.keep_everything(false);
        randomness::choose(None);
        branches::set_hunting(false);
        activity::record(false);
        restart(&self.plugin);
    }
}

fn fire_timer(plugin: &str, nth: usize) {
    let report = activity::handle(&json!({ "seen": 0 }));
    let timer = report["timers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|timer| timer["plugin"] == plugin)
        .nth(nth)
        .and_then(|timer| timer["id"].as_u64());

    if let Some(timer) = timer {
        activity::handle(&json!({ "fire": timer }));
    }
}

/// Does one thing to the addon or the phone.
pub fn act(simulator: &mut Simulator, plugin: &str, deed: &Deed) {
    match deed {
        Deed::Gateway { event } => simulator.gateway(event.clone()),
        Deed::Say { text } => simulator.say(text),
        Deed::System { event } => simulator.announce(event),
        Deed::Restart => restart(plugin),
        Deed::Unstored => simulator.lose_stored_messages(),
        Deed::Link { url } => {
            host::events::open_link(url);
        }
        Deed::Sent { op, data } => {
            host::outgoing::process_outgoing_gateway(
                json!({ "op": op, "d": data }).to_string().as_bytes(),
            );
        }
        Deed::Shown { id, element } => shown::show(id, element),
        Deed::Open { route } if route == OWN_SETTINGS => simulator.open_settings_of(plugin),
        Deed::Open { route } => {
            simulator.visit(route);
        }
        Deed::Press { label, after, hold } => {
            screens::press(simulator, label, *after, *hold);
        }
        Deed::Type { label, after, text } => screens::fill(simulator, label, *after, text),
        Deed::Setting { key, value, .. } => set(plugin, key, value),
        Deed::Answer(answer) => simulator.web.give(answer.clone()),
        Deed::Timer { nth } => fire_timer(plugin, *nth),
    }
}

pub use screens::captures;

pub(crate) use screens::{OwnControl, field, fields, is_drawn_by_addon, press, unpressed, visits};

/// What Discord and the phone can report while a screen is open.
pub(crate) fn happenings(simulator: &Simulator) -> Vec<Deed> {
    let events = seeds::events(simulator.server(), simulator.channel());

    seeds::first_deeds(&events)
        .into_iter()
        .flatten()
        .chain(seeds::sent(simulator.server(), simulator.channel()))
        .collect()
}

/// Gets a phone someone is looking at ready to do again what was found on another one.
pub fn prepare(simulator: &mut Simulator, plugin: &str, attempt: &Attempt) {
    simulator.web.keep_everything(false);

    for deed in &attempt.deeds {
        if let Deed::Answer(answer) = deed {
            simulator.web.expect(&answer.url);
        }
    }

    randomness::choose(Some(attempt.seed));
    restart(plugin);
}

/// Leaves the phone to whoever is looking at it.
pub fn finish(simulator: &mut Simulator) {
    randomness::choose(None);
    let ends_ms = simulator.now_ms() + REPLAYED_ANSWERS_MS;
    simulator.web.end_at(ends_ms);
}

/// Does again what a hunt found, on a phone someone is looking at.
pub fn replay(simulator: &mut Simulator, plugin: &str, attempt: &Attempt) {
    prepare(simulator, plugin, attempt);

    for deed in &attempt.deeds {
        act(simulator, plugin, deed);
    }

    finish(simulator);
}

fn broken(problem: &str) -> Failure {
    Failure::new(RULE, problem)
}

pub(crate) fn restart(plugin: &str) {
    host::set_enabled(plugin, false);
    host::set_enabled(plugin, true);
}

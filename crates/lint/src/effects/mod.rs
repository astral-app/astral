mod api;
mod read;
mod resolve;
mod waits;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use api::DRAWS;
pub use api::{MESSAGE_TEXT, NETWORK, REDRAW, SENDING, STORAGE};
use read::{Call, Given, Unit, read};
use resolve::Memory;
pub use waits::waiting_hooks;

const MOST_ROUNDS: usize = 12;
const MOST_MODULES: usize = 200;
const PASSES_PARAMETERS_ON: &str = "astral.async";

pub type Modules<'a> = &'a dyn Fn(&str) -> Option<String>;

type Id = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum When {
    Now,
    Later,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub effect: String,
    pub call: String,
    pub line: usize,
    pub module: Option<String>,
    pub through: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    pub now: Vec<Use>,
    pub later: Vec<Use>,
    pub unknown: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlowDraw {
    pub is_certain: bool,
    pub line: usize,
    pub call: String,
    pub registrar: String,
    pub through: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    Function(Id),
    Api(String),
    Handle,
    Library(String),
    Parameter(Id, usize),
    Plain,
    Unknown(String),
}

#[derive(Clone, Debug)]
enum Fact {
    Api {
        path: String,
        line: usize,
        when: When,
        is_guarded: bool,
    },
    Call {
        to: Id,
        line: usize,
        when: When,
        is_guarded: bool,
    },
    Parameter {
        of: Id,
        index: usize,
    },
    Unknown(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Taken {
    when: When,
    is_called: bool,
}

#[derive(Default)]
struct Notes {
    facts: Vec<Fact>,
    takes: Vec<(Id, usize, Taken)>,
}

struct Step {
    id: Id,
    when: When,
    through: Vec<String>,
    line_here: usize,
    is_guarded: bool,
}

struct Program {
    units: Vec<Unit>,
    modules: Vec<Option<String>>,
    index: HashMap<String, usize>,
    callbacks: HashSet<Id>,
    takes: HashMap<Id, BTreeMap<usize, Taken>>,
    facts: HashMap<Id, Vec<Fact>>,
    memory: RefCell<Memory>,
}

impl Program {
    fn load(source: &str, modules: Modules) -> Program {
        let mut program = Program {
            units: vec![read(source)],
            modules: vec![None],
            index: HashMap::new(),
            callbacks: HashSet::new(),
            takes: HashMap::new(),
            facts: HashMap::new(),
            memory: RefCell::default(),
        };

        let mut next = 0;

        while next < program.units.len() {
            for module in program.units[next].modules.clone() {
                if program.units.len() < MOST_MODULES
                    && !program.index.contains_key(&module)
                    && let Some(source) = modules(&module)
                {
                    program.index.insert(module.clone(), program.units.len());
                    program.units.push(read(&source));
                    program.modules.push(Some(module));
                }
            }

            next += 1;
        }

        program.find_callbacks();
        program.follow_calls();
        program
    }

    fn ids(&self) -> Vec<Id> {
        self.units
            .iter()
            .enumerate()
            .flat_map(|(unit, read)| (0..read.functions.len()).map(move |body| (unit, body)))
            .collect()
    }

    fn find_callbacks(&mut self) {
        for _ in 0..MOST_ROUNDS {
            let mut callbacks = HashSet::new();

            for id @ (unit, body) in self.ids() {
                for call in &self.units[unit].functions[body].calls {
                    let is_ours = self.callees(id, call).iter().any(|target| match target {
                        Target::Api(path) => {
                            path != PASSES_PARAMETERS_ON && !api::is_list_call(path)
                        }
                        Target::Handle => true,
                        _ => false,
                    });

                    if is_ours {
                        callbacks.extend(call.given().flat_map(|(_, given)| {
                            self.handed_over(unit, &given.meaning)
                                .into_iter()
                                .filter_map(|(target, _)| match target {
                                    Target::Function(id) => Some(id),
                                    _ => None,
                                })
                        }));
                    }
                }
            }

            if !self.next_round() && callbacks == self.callbacks {
                return;
            }

            self.callbacks = callbacks;
        }
    }

    fn callees(&self, (unit, _): Id, call: &Call) -> Vec<Target> {
        self.resolve(unit, &call.callee)
            .into_iter()
            .map(|target| match (&target, &call.method) {
                (Target::Unknown(_) | Target::Plain, Some(method)) => {
                    api::text_method(method).map_or(target, Target::Library)
                }
                _ => target,
            })
            .collect()
    }

    fn follow_calls(&mut self) {
        for _ in 0..MOST_ROUNDS {
            let mut facts = HashMap::new();
            let mut takes: HashMap<Id, BTreeMap<usize, Taken>> = HashMap::new();

            for id @ (unit, body) in self.ids() {
                let mut notes = Notes::default();

                for call in &self.units[unit].functions[body].calls {
                    self.note_call(id, call, &mut notes);
                }

                for (owner, index, taken) in notes.takes {
                    let known = takes
                        .entry(owner)
                        .or_default()
                        .entry(index)
                        .or_insert(taken);
                    known.when = taken.when.min(known.when);
                    known.is_called |= taken.is_called;
                }

                facts.insert(id, notes.facts);
            }

            self.facts = facts;

            if takes == self.takes {
                return;
            }

            self.takes = takes;
        }
    }

    fn note_call(&self, id: Id, call: &Call, notes: &mut Notes) {
        for target in self.callees(id, call) {
            match target {
                Target::Function(to) => {
                    notes.facts.push(Fact::Call {
                        to,
                        line: call.line,
                        when: When::Now,
                        is_guarded: call.is_guarded,
                    });

                    for (index, given) in call.given() {
                        let taken = self
                            .takes
                            .get(&to)
                            .and_then(|takes| takes.get(&index))
                            .copied();
                        let taken = taken.unwrap_or(Taken {
                            when: When::Later,
                            is_called: false,
                        });
                        self.note_given(id, call, given, taken, notes);
                    }
                }
                Target::Api(path) => {
                    let when = if api::runs_arguments_now(&path) {
                        When::Now
                    } else {
                        When::Later
                    };

                    for (index, given) in call.given() {
                        let is_called = api::takes_function(&path, index);
                        self.note_given(id, call, given, Taken { when, is_called }, notes);
                    }

                    notes.facts.push(Fact::Api {
                        path,
                        line: call.line,
                        when: When::Now,
                        is_guarded: call.is_guarded,
                    });
                }
                Target::Library(path) => {
                    let when = if api::library_runs_arguments_now(&path) {
                        When::Now
                    } else {
                        When::Later
                    };

                    for (index, given) in call.given() {
                        let is_called = index == 0 && api::library_calls_its_first_argument(&path);
                        self.note_given(id, call, given, Taken { when, is_called }, notes);
                    }
                }
                Target::Parameter(of, index) => {
                    notes.facts.push(Fact::Parameter { of, index });
                    notes.takes.push((
                        of,
                        index,
                        Taken {
                            when: if of == id { When::Now } else { When::Later },
                            is_called: true,
                        },
                    ));
                    self.note_all_given(id, call, notes);
                }
                Target::Unknown(_) => {
                    notes.facts.push(Fact::Unknown(call.text.clone()));
                    self.note_all_given(id, call, notes);
                }
                Target::Handle | Target::Plain => self.note_all_given(id, call, notes),
            }
        }
    }

    fn note_all_given(&self, id: Id, call: &Call, notes: &mut Notes) {
        for (_, given) in call.given() {
            self.note_given(
                id,
                call,
                given,
                Taken {
                    when: When::Later,
                    is_called: false,
                },
                notes,
            );
        }
    }

    fn note_given(
        &self,
        id: Id,
        call: &Call,
        given: &Given,
        Taken { when, is_called }: Taken,
        notes: &mut Notes,
    ) {
        for (target, in_table) in self.handed_over(id.0, &given.meaning) {
            let when = if in_table { When::Later } else { when };

            match target {
                Target::Function(to) => notes.facts.push(Fact::Call {
                    to,
                    line: call.line,
                    when,
                    is_guarded: call.is_guarded,
                }),
                Target::Api(path) => notes.facts.push(Fact::Api {
                    when: if api::is_event(&path) {
                        When::Now
                    } else {
                        when
                    },
                    path,
                    line: call.line,
                    is_guarded: call.is_guarded,
                }),
                Target::Parameter(of, index) if is_called || !in_table => {
                    if is_called {
                        notes.facts.push(Fact::Parameter { of, index });
                    }

                    notes.takes.push((
                        of,
                        index,
                        Taken {
                            when: if of == id { when } else { When::Later },
                            is_called,
                        },
                    ));
                }
                Target::Unknown(_) if is_called && !in_table => {
                    notes.facts.push(Fact::Unknown(given.text.clone()));
                }
                _ => {}
            }
        }
    }

    fn name(&self, (unit, body): Id) -> String {
        let function = &self.units[unit].functions[body];

        function
            .name
            .clone()
            .unwrap_or_else(|| format!("the function at line {}", function.line))
    }

    fn walk(&self, start: Id, mut visit: impl FnMut(&Step, &Fact, &HashSet<Id>)) {
        let mut waiting = VecDeque::from([Step {
            id: start,
            when: When::Now,
            through: Vec::new(),
            line_here: 0,
            is_guarded: false,
        }]);
        let mut seen = HashSet::from([(start, When::Now, false)]);
        let mut entered = HashSet::new();

        while let Some(step) = waiting.pop_front() {
            entered.insert(step.id);

            for fact in self.facts.get(&step.id).into_iter().flatten() {
                visit(&step, fact, &entered);

                if let Fact::Call {
                    to,
                    line,
                    when,
                    is_guarded,
                } = fact
                {
                    let when = step.when.max(*when);

                    let is_guarded = step.is_guarded || *is_guarded;

                    if seen.insert((*to, when, is_guarded)) {
                        let mut through = step.through.clone();
                        through.push(self.name(*to));
                        waiting.push_back(Step {
                            id: *to,
                            when,
                            through,
                            line_here: if step.id.0 == 0 {
                                *line
                            } else {
                                step.line_here
                            },
                            is_guarded,
                        });
                    }
                }
            }
        }
    }

    fn reach(&self, start: Id, reach: &mut Reach) {
        self.walk(start, |step, fact, entered| match fact {
            Fact::Api {
                path, line, when, ..
            } => {
                let uses = match step.when.max(*when) {
                    When::Now => &mut reach.now,
                    When::Later => &mut reach.later,
                };

                for effect in api::effects(path) {
                    if uses.iter().all(|known| known.effect != effect) {
                        uses.push(Use {
                            effect,
                            call: path.clone(),
                            line: *line,
                            module: self.modules[step.id.0].clone(),
                            through: step.through.clone(),
                        });
                    }
                }
            }
            Fact::Unknown(text) => {
                reach.unknown.insert(text.clone());
            }
            Fact::Parameter { of, index } if *of == start || !entered.contains(of) => {
                let function = &self.units[of.0].functions[of.1];
                let name = index
                    .checked_sub(usize::from(function.takes_self))
                    .and_then(|index| function.parameters.get(index))
                    .map_or("self", |symbol| self.units[of.0].names[*symbol].as_str());
                reach.unknown.insert(name.to_owned());
            }
            Fact::Parameter { .. } | Fact::Call { .. } => {}
        });
    }

    fn slow_draws(&self) -> Vec<SlowDraw> {
        let mut found: Vec<SlowDraw> = Vec::new();

        for (body, function) in self.units[0].functions.iter().enumerate() {
            for call in &function.calls {
                for target in self.callees((0, body), call) {
                    let Target::Api(registrar) = target else {
                        continue;
                    };

                    let given = DRAWS
                        .iter()
                        .find(|(known, _)| *known == registrar)
                        .and_then(|(_, index)| call.arguments.get(*index));

                    for target in given
                        .into_iter()
                        .flat_map(|given| self.resolve(0, &given.meaning))
                    {
                        if let Target::Function(id) = target {
                            self.slow_calls(id, &registrar, call.line, &mut found);
                        }
                    }
                }
            }
        }

        found
    }

    fn slow_calls(&self, start: Id, registrar: &str, drawn: usize, found: &mut Vec<SlowDraw>) {
        self.walk(start, |step, fact, _| {
            let Fact::Api {
                path,
                line,
                when: When::Now,
                is_guarded,
            } = fact
            else {
                return;
            };

            if step.when == When::Later || !api::is_slow(path) {
                return;
            }

            let slow = SlowDraw {
                line: match (step.id.0, step.line_here) {
                    (0, _) => *line,
                    (_, 0) => drawn,
                    (_, line) => line,
                },
                call: path.clone(),
                registrar: registrar.to_owned(),
                through: step.through.clone(),
                is_certain: step.through.is_empty() || !(step.is_guarded || *is_guarded),
            };

            let is_known = found.iter().any(|known| {
                known.line == slow.line
                    && known.call == slow.call
                    && known.registrar == slow.registrar
                    && known.is_certain >= slow.is_certain
            });

            if !is_known {
                found.push(slow);
            }
        });
    }
}

pub fn reach_at(source: &str, offset: usize, modules: Modules) -> Option<Reach> {
    let program = Program::load(source, modules);
    let (_, meaning) = program.units[0]
        .spots
        .iter()
        .filter(|(span, _)| span.contains(offset))
        .min_by_key(|(span, _)| span.end - span.start)?;
    let mut reach = Reach::default();
    let mut is_function = false;

    for target in program.resolve(0, meaning) {
        match target {
            Target::Function(id) => {
                is_function = true;
                program.reach(id, &mut reach);
            }
            Target::Unknown(text) => {
                reach.unknown.insert(text);
            }
            _ => {}
        }
    }

    is_function.then_some(reach)
}

pub fn slow_draws(source: &str, modules: Modules) -> Vec<SlowDraw> {
    if !DRAWS.iter().any(|(registrar, _)| {
        registrar
            .rsplit('.')
            .next()
            .is_some_and(|name| source.contains(name))
    }) {
        return Vec::new();
    }

    Program::load(source, modules).slow_draws()
}

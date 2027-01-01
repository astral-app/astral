//! Plays the springs addons start. Phoenix moves them on the phone's own animation thread, so nothing else says where a view is halfway.

use std::collections::{BTreeMap, BTreeSet};

use astral_core::wire::cursor::Cursor;
use astral_core::wire::out::{Out, PropertyOut, WIRE_VERSION};
use astral_core::wire::springs::{Channel, Spring, set_words, spring_words, trailer_of};
use astral_core::wire::tag::{Op, Tag};

use astral_guest::Names;

const FIRST_SLOT: u32 = (1 << 16) - 4096;
const PROGRAM_HEADER: usize = 2;
const ENTRY_WORDS: usize = 6;
const COLOR_SLOTS: usize = 4;
const RELEASE: u32 = 9;
const RELEASE_WORDS: usize = 2;
const RESTED: f64 = 0.001;
const CRITICAL: f64 = 1e-6;
const LONGEST_SECONDS: f64 = 60.0;
const FRAME_MS: f64 = 16.0;

const PROPERTIES: [(Channel, &str); 10] = [
    (Channel::TranslateX, "translateX"),
    (Channel::TranslateY, "translateY"),
    (Channel::Scale, "scaleFactor"),
    (Channel::Rotation, "rotation"),
    (Channel::Opacity, "opacity"),
    (Channel::Background, "backgroundColor"),
    (Channel::BorderColor, "borderColor"),
    (Channel::BorderWidth, "borderWidth"),
    (Channel::Height, "height"),
    (Channel::Width, "width"),
];

#[derive(Clone, Copy)]
struct Run {
    from: f64,
    target: f64,
    spring: Spring,
    began_ms: Option<f64>,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    value: f64,
    run: Option<Run>,
    has_sprung: bool,
}

struct Binding {
    channel: u32,
    slots: [u32; COLOR_SLOTS],
}

/// Which views move, and where each of their numbers is now.
#[derive(Default)]
pub struct Sprung {
    worklet: Option<u16>,
    properties: BTreeMap<u32, (u16, bool)>,
    views: BTreeMap<i32, Vec<Binding>>,
    slots: BTreeMap<u32, Slot>,
    stale: BTreeSet<i32>,
}

/// How much of the way a spring still has to go.
fn remaining(spring: Spring, seconds: f64) -> f64 {
    let mass = f64::from(spring.mass);
    let decay = f64::from(spring.damping) / mass / 2.0;
    let swing = f64::from(spring.stiffness) / mass - decay * decay;
    let speed = swing.abs().sqrt();

    if swing.abs() < CRITICAL {
        (-decay * seconds).exp() * (1.0 + decay * seconds)
    } else if swing > 0.0 {
        let (sine, cosine) = (speed * seconds).sin_cos();
        (-decay * seconds).exp() * (cosine + decay / speed * sine)
    } else {
        let (slow, fast) = (decay - speed, decay + speed);
        (fast * (-slow * seconds).exp() - slow * (-fast * seconds).exp()) / (fast - slow)
    }
}

impl Slot {
    fn step(&mut self, now_ms: f64) {
        let Some(run) = &mut self.run else {
            return;
        };

        let began = *run.began_ms.get_or_insert(now_ms);
        let seconds = (now_ms - began).max(0.0) / 1000.0;
        let left = remaining(run.spring, seconds);
        let next = remaining(run.spring, seconds + FRAME_MS / 1000.0);

        if seconds > LONGEST_SECONDS || (left.abs() < RESTED && next.abs() < RESTED) {
            self.value = run.target;
            self.run = None;
        } else {
            self.value = run.target + (run.from - run.target) * left;
        }
    }
}

fn words(cursor: &mut Cursor) -> Vec<u32> {
    let count = cursor.read32();
    let mut words = Vec::new();

    for _ in 0..count {
        let word = cursor.read32();

        if cursor.failed() {
            break;
        }

        words.push(word);
    }

    words
}

fn bindings(program: &[u32]) -> Vec<Binding> {
    if trailer_of(program).is_none() {
        return Vec::new();
    }

    program[PROGRAM_HEADER..]
        .as_chunks::<ENTRY_WORDS>()
        .0
        .iter()
        .take(program[1] as usize)
        .filter(|entry| entry[2] >= FIRST_SLOT)
        .map(|&[channel, _, slots @ ..]| Binding { channel, slots })
        .collect()
}

impl Sprung {
    /// Looks up the names of what moves, which come with Discord's screens.
    pub fn learn(&mut self, names: &Names) {
        self.worklet = names.id("worklet");
        self.properties = PROPERTIES
            .iter()
            .filter_map(|(channel, name)| {
                let is_color = matches!(channel, Channel::Background | Channel::BorderColor);

                Some((*channel as u32, (names.id(name)?, is_color)))
            })
            .collect();
    }

    fn read_props(&mut self, view: i32, cursor: &mut Cursor) {
        if self.views.contains_key(&view) {
            self.stale.insert(view);
        }

        for _ in 0..cursor.read16() {
            let property = cursor.read16();

            if Some(property) != self.worklet {
                cursor.skip_tagged(0);
                continue;
            }

            let tag = cursor.read8();

            let found = if tag == Tag::Words as u8 {
                bindings(&words(cursor))
            } else {
                cursor.skip_value(tag, 0);
                Vec::new()
            };

            if found.is_empty() {
                self.views.remove(&view);
            } else {
                self.views.insert(view, found);
                self.stale.insert(view);
            }
        }
    }

    fn follow(&mut self, mut words: &[u32]) {
        const SET_WORDS: usize = 3;
        const SPRING_WORDS: usize = 13;
        let set = set_words(0, 0.0)[0];
        let spring = spring_words(0, 0.0, Spring::PHOENIX);

        loop {
            let length = match words {
                [code, slot, value, ..] if *code == set => {
                    self.slots.entry(*slot).or_default().value = f64::from(f32::from_bits(*value));
                    self.slots.entry(*slot).or_default().run = None;
                    SET_WORDS
                }
                [
                    code,
                    slot,
                    _,
                    kind,
                    mode,
                    target,
                    mass,
                    stiffness,
                    damping,
                    ..,
                ] if [*code, *kind, *mode] == [spring[0], spring[3], spring[4]] => {
                    let slot = self.slots.entry(*slot).or_default();
                    slot.has_sprung = true;
                    slot.run = Some(Run {
                        from: slot.value,
                        target: f64::from(f32::from_bits(*target)),
                        spring: Spring {
                            mass: f32::from_bits(*mass),
                            stiffness: f32::from_bits(*stiffness),
                            damping: f32::from_bits(*damping),
                        },
                        began_ms: None,
                    });
                    SPRING_WORDS
                }
                [RELEASE, slot, ..] => {
                    self.slots.remove(slot);
                    RELEASE_WORDS
                }
                _ => return,
            };

            words = words.get(length..).unwrap_or_default();
        }
    }

    /// Follows what a batch starts, stops and redraws.
    pub fn observe(&mut self, batch: &[u8]) {
        let mut cursor = Cursor::new(batch, 0);

        if cursor.read8() != WIRE_VERSION {
            return;
        }

        while !cursor.at_end() && !cursor.failed() {
            let Some(op) = Op::parse(cursor.read8()) else {
                return;
            };

            match op {
                Op::Create => {
                    let view = cursor.read32().cast_signed();
                    let length = usize::from(cursor.read16());
                    cursor.skip(length);
                    self.views.remove(&view);
                    self.read_props(view, &mut cursor);
                }
                Op::Update => {
                    let view = cursor.read32().cast_signed();
                    self.read_props(view, &mut cursor);
                }
                Op::Remove => {
                    for view in words(&mut cursor) {
                        self.views.remove(&view.cast_signed());
                    }
                }
                Op::SharedValues => {
                    let instructions = words(&mut cursor);
                    self.follow(&instructions);
                }
                _ => cursor.skip_parts(op.layout()),
            }
        }
    }

    fn level(&self, binding: &Binding) -> Option<(u16, bool, [f64; COLOR_SLOTS])> {
        let (property, is_color) = *self.properties.get(&binding.channel)?;
        let mut values = [0.0; COLOR_SLOTS];

        for (value, slot) in values.iter_mut().zip(binding.slots) {
            *value = self.slots.get(&slot).filter(|slot| slot.has_sprung)?.value;
        }

        Some((property, is_color, values))
    }

    /// Where the views that moved since the last frame are now, as a batch.
    pub fn frame(&mut self, now_ms: f64) -> Option<Vec<u8>> {
        let moving: BTreeSet<u32> = self
            .slots
            .iter()
            .filter(|(_, slot)| slot.run.is_some())
            .map(|(id, _)| *id)
            .collect();

        for id in &moving {
            if let Some(slot) = self.slots.get_mut(id) {
                slot.step(now_ms);
            }
        }

        let stale = std::mem::take(&mut self.stale);
        let changed: Vec<(i32, Vec<_>)> = self
            .views
            .iter()
            .filter(|(view, bindings)| {
                stale.contains(view)
                    || bindings
                        .iter()
                        .any(|binding| binding.slots.iter().any(|slot| moving.contains(slot)))
            })
            .map(|(view, bindings)| {
                let levels = bindings.iter().filter_map(|binding| self.level(binding));
                (*view, levels.collect())
            })
            .filter(|(_, levels): &(i32, Vec<_>)| !levels.is_empty())
            .collect();

        if changed.is_empty() {
            return None;
        }

        let mut out = Out::batch();

        for (view, levels) in changed {
            out.update(view, u16::try_from(levels.len()).unwrap_or_default());

            for (property, is_color, values) in levels {
                if is_color {
                    let argb = u32::from_be_bytes(values.map(|value| value.round() as u8));
                    out.prop_long(property, i64::from(argb));
                } else {
                    out.prop_number(property, values[0]);
                }
            }
        }

        let batch = out.to_vec();
        out.discard();

        Some(batch)
    }

    /// The milliseconds until the next frame, or `None` while nothing moves.
    pub fn next_ms(&self) -> Option<f64> {
        self.slots
            .values()
            .any(|slot| slot.run.is_some())
            .then_some(FRAME_MS)
    }
}

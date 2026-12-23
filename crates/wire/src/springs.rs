use core::ffi::c_int;
use std::sync::Mutex;

use super::fast_map::{HashMap, HashSet};
use super::format::{Span, find_words, spans_of};
use super::out::{AstralWireBuffer, Out};
use super::properties;
use super::tag::Op;

const MAGIC: u32 = 0x9524_55ed;
const HEADER_WORDS: usize = 2;
const ENTRY_WORDS: usize = 6;
const SLOTS_PER_ENTRY: usize = 4;
const SLOT_END: i32 = 1 << 16;
const SLOT_START: i32 = SLOT_END - 4096;
const SET: u32 = 8;
const SPRING: u32 = 2;
const RELEASE: u32 = 9;
const SPRING_KIND: u32 = 7;
const SPRING_MODE: u32 = 2;
const REST_THRESHOLD: f32 = 0.01;
const SPRING_TRAILER: f32 = 2.0;
const MAX_ANIMATED: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    TranslateX = 1,
    TranslateY = 2,
    Scale = 3,
    Rotation = 6,
    Opacity = 7,
    Background = 8,
    BorderColor = 10,
    BorderWidth = 16,
    Height = 18,
    Width = 19,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Number(f32),
    Color(u32),
}

impl From<f32> for Level {
    fn from(value: f32) -> Level {
        Level::Number(value)
    }
}

impl Level {
    fn parts(self) -> Vec<f32> {
        match self {
            Level::Number(value) => vec![value],
            Level::Color(argb) => argb.to_be_bytes().map(f32::from).to_vec(),
        }
    }
}

impl Channel {
    pub fn parse(name: &str) -> Option<Channel> {
        match name {
            "translate_x" => Some(Channel::TranslateX),
            "translate_y" => Some(Channel::TranslateY),
            "scale" => Some(Channel::Scale),
            "rotation" => Some(Channel::Rotation),
            "opacity" => Some(Channel::Opacity),
            "background" => Some(Channel::Background),
            "border_color" => Some(Channel::BorderColor),
            "border_width" => Some(Channel::BorderWidth),
            "height" => Some(Channel::Height),
            "width" => Some(Channel::Width),
            _ => None,
        }
    }

    pub fn is_color(self) -> bool {
        matches!(self, Channel::Background | Channel::BorderColor)
    }

    fn rest(self) -> Option<Level> {
        match self {
            Channel::Scale | Channel::Opacity => Some(Level::Number(1.0)),
            Channel::TranslateX
            | Channel::TranslateY
            | Channel::Rotation
            | Channel::BorderWidth => Some(Level::Number(0.0)),
            Channel::Background | Channel::BorderColor | Channel::Height | Channel::Width => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub mass: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub const PHOENIX: Spring = Spring {
        mass: 1.0,
        stiffness: 300.0,
        damping: 27.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoTrailer,
    NativeWorklet,
    NoSlots,
    TooMany,
    NoStart,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::NoTrailer => "Phoenix has not sent a worklet program yet",
            Refusal::NativeWorklet => "the node already runs one of Phoenix's own animations",
            Refusal::NoSlots => "every motion slot is in use",
            Refusal::TooMany => "too many nodes are animated at once",
            Refusal::NoStart => "a colour or size needs a `from` value the first time",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub channel: Channel,
    pub slots: Vec<i32>,
    level: Level,
}

impl Binding {
    pub fn new(channel: Channel, slots: Vec<i32>, level: Level) -> Binding {
        Binding {
            channel,
            slots,
            level,
        }
    }

    fn set(&self, commands: &mut Vec<u32>) {
        for (slot, value) in self.slots.iter().zip(self.level.parts()) {
            commands.extend(set_words(*slot, value));
        }
    }

    fn spring(&self, spring: Spring, commands: &mut Vec<u32>) {
        for (slot, target) in self.slots.iter().zip(self.level.parts()) {
            commands.extend(spring_words(*slot, target, spring));
        }
    }
}

struct Bound {
    channels: Vec<Binding>,
}

#[derive(Default)]
struct State {
    trailer: Option<Vec<u32>>,
    native: HashSet<i32>,
    bound: HashMap<i32, Bound>,
    free: Vec<i32>,
    next: Option<i32>,
    programs: Vec<(i32, Vec<u32>)>,
    commands: Vec<u32>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> T {
    let mut guard = STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    work(guard.get_or_insert_with(State::default))
}

pub fn trailer_of(words: &[u32]) -> Option<&[u32]> {
    let (&magic, rest) = words.split_first()?;
    let (&count, _) = rest.split_first()?;
    let table = (count as usize).checked_mul(ENTRY_WORDS)?;

    (magic == MAGIC).then(|| words.get(HEADER_WORDS + table..))?
}

pub fn program(channels: &[Binding], trailer: &[u32]) -> Vec<u32> {
    let mut words = vec![MAGIC, channels.len() as u32];

    for binding in channels {
        words.extend([
            binding.channel as u32,
            u32::from(binding.channel.is_color()),
        ]);
        words.extend(
            binding
                .slots
                .iter()
                .cycle()
                .take(SLOTS_PER_ENTRY)
                .map(|slot| *slot as u32),
        );
    }

    words.extend_from_slice(trailer);
    words
}

pub fn set_words(slot: i32, value: f32) -> [u32; 3] {
    [SET, slot as u32, value.to_bits()]
}

pub fn spring_words(slot: i32, target: f32, spring: Spring) -> [u32; 13] {
    [
        SPRING,
        slot as u32,
        0,
        SPRING_KIND,
        SPRING_MODE,
        target.to_bits(),
        spring.mass.to_bits(),
        spring.stiffness.to_bits(),
        spring.damping.to_bits(),
        0,
        REST_THRESHOLD.to_bits(),
        SPRING_TRAILER.to_bits(),
        0,
    ]
}

impl State {
    fn available(&self) -> usize {
        let unused = self.next.unwrap_or(SLOT_END) - SLOT_START;

        self.free.len() + usize::try_from(unused).unwrap_or_default()
    }

    fn take_slot(&mut self) -> Option<i32> {
        if let Some(slot) = self.free.pop() {
            return Some(slot);
        }

        let next = self.next.unwrap_or(SLOT_END) - 1;

        if next < SLOT_START {
            return None;
        }

        self.next = Some(next);
        Some(next)
    }

    fn release(&mut self, node: i32) {
        let Some(bound) = self.bound.remove(&node) else {
            return;
        };

        for slot in bound.channels.into_iter().flat_map(|binding| binding.slots) {
            self.commands.extend([RELEASE, slot as u32]);
            self.free.push(slot);
        }
    }

    fn animate(
        &mut self,
        node: i32,
        from: &[(Channel, Level)],
        targets: &[(Channel, Level)],
        spring: Spring,
    ) -> Result<(), Refusal> {
        let trailer = self.trailer.clone().ok_or(Refusal::NoTrailer)?;

        if self.native.contains(&node) {
            return Err(Refusal::NativeWorklet);
        }

        if !self.bound.contains_key(&node) && self.bound.len() >= MAX_ANIMATED {
            return Err(Refusal::TooMany);
        }

        let mut channels = self
            .bound
            .get(&node)
            .map(|bound| bound.channels.clone())
            .unwrap_or_default();
        let start = |channel: Channel| {
            from.iter()
                .find(|(known, _)| *known == channel)
                .map(|(_, level)| *level)
                .or_else(|| channel.rest())
                .ok_or(Refusal::NoStart)
        };
        let missing: Vec<(Channel, Level)> = targets
            .iter()
            .map(|(channel, _)| *channel)
            .filter(|channel| !channels.iter().any(|binding| binding.channel == *channel))
            .map(|channel| Ok((channel, start(channel)?)))
            .collect::<Result<_, Refusal>>()?;
        let needed: usize = missing.iter().map(|(_, level)| level.parts().len()).sum();

        if needed > self.available() {
            return Err(Refusal::NoSlots);
        }

        let rebind = !missing.is_empty();

        for (channel, level) in missing {
            let slots = level
                .parts()
                .iter()
                .map(|_| self.take_slot().ok_or(Refusal::NoSlots))
                .collect::<Result<_, _>>()?;
            let binding = Binding::new(channel, slots, level);

            binding.set(&mut self.commands);
            channels.push(binding);
        }

        for (channel, level) in from {
            if let Some(binding) = channels.iter_mut().find(|known| known.channel == *channel)
                && binding.level != *level
            {
                binding.level = *level;
                binding.set(&mut self.commands);
            }
        }

        if rebind {
            self.programs.push((node, program(&channels, &trailer)));
        }

        for (channel, target) in targets {
            if let Some(binding) = channels.iter_mut().find(|known| known.channel == *channel) {
                binding.level = *target;
                binding.spring(spring, &mut self.commands);
            }
        }

        self.bound.insert(node, Bound { channels });
        Ok(())
    }

    fn pending(&self) -> bool {
        !self.programs.is_empty() || !self.commands.is_empty()
    }
}

fn levels(values: &[(Channel, impl Into<Level> + Copy)]) -> Vec<(Channel, Level)> {
    values
        .iter()
        .map(|(channel, level)| (*channel, (*level).into()))
        .collect()
}

pub fn animate(
    node: i32,
    targets: &[(Channel, impl Into<Level> + Copy)],
    spring: Spring,
) -> Result<(), Refusal> {
    with_state(|state| state.animate(node, &[], &levels(targets), spring))
}

pub fn animate_from(
    node: i32,
    from: &[(Channel, impl Into<Level> + Copy)],
    targets: &[(Channel, impl Into<Level> + Copy)],
    spring: Spring,
) -> Result<(), Refusal> {
    with_state(|state| state.animate(node, &levels(from), &levels(targets), spring))
}

pub fn pending() -> bool {
    with_state(|state| state.pending())
}

fn removed_ids(bytes: &[u8], span: &Span) -> Vec<i32> {
    let start = span.children;
    let length = (span.child_count as usize).saturating_mul(4);

    bytes
        .get(start..start.saturating_add(length))
        .unwrap_or_default()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|id| i32::from_le_bytes(*id))
        .collect()
}

pub fn observe(bytes: &[u8], spans: &[Span], worklet: u16) {
    with_state(|state| {
        for span in spans {
            if span.op == Op::Remove {
                for node in removed_ids(bytes, span) {
                    state.native.remove(&node);
                    state.release(node);
                }

                continue;
            }

            if span.op != Op::Create && span.op != Op::Update {
                continue;
            }

            if span.op == Op::Create {
                state.native.remove(&span.id);
                state.release(span.id);
            }

            let Some(words) = find_words(&bytes[..span.end], span, worklet) else {
                continue;
            };

            if state.trailer.is_none()
                && let Some(trailer) = trailer_of(&words)
            {
                state.trailer = Some(trailer.to_vec());
            }

            state.native.insert(span.id);
        }
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn wire_observe_springs(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    length: usize,
) {
    if bytes.is_null() || length == 0 {
        return;
    }

    let Some(worklet) = properties::property_named("worklet") else {
        return;
    };

    let bytes = unsafe { core::slice::from_raw_parts(bytes, length) };
    observe(bytes, spans_of(pointer, count), worklet);
}

pub fn take_batch(worklet: u16) -> Option<Out> {
    let (programs, commands) = with_state(|state| {
        (
            std::mem::take(&mut state.programs),
            std::mem::take(&mut state.commands),
        )
    });

    if programs.is_empty() && commands.is_empty() {
        return None;
    }

    let mut out = Out::batch();

    for (node, words) in programs {
        out.update(node, 1);
        out.prop_words(worklet, &words);
    }

    if !commands.is_empty() {
        out.put_op(Op::SharedValues);
        out.put32(commands.len() as u32);

        for word in commands {
            out.put32(word);
        }
    }

    Some(out)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_wire_take_springs(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    properties::property_named("worklet")
        .and_then(take_batch)
        .map_or(0, |out| c_int::from(out.finish(buffer)))
}

pub fn reset() {
    *STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

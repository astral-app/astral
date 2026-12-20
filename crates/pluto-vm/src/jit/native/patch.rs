use super::layout::{Layout, table_layout};
use super::stencils::{ALL, Hole, Stencil};

const LOAD_STORE_MASK: u32 = 0xFFC0_0000;
const LOAD_64: u32 = 0xF940_0000;
const STORE_64: u32 = 0xF900_0000;
const BRANCH_MASK: u32 = 0xFC00_0000;
const BRANCH: u32 = 0x1400_0000;
const CONDITIONAL_MASK: u32 = 0xFF00_0010;
const CONDITIONAL: u32 = 0x5400_0000;
const COMPARE_ZERO_MASK: u32 = 0x7E00_0000;
const COMPARE_ZERO: u32 = 0x3400_0000;
const MOVE_WIDE_MASK: u32 = 0x1F80_0000;
const MOVE_WIDE: u32 = 0x1280_0000;
const NOP: u32 = 0xD503_201F;
const LOAD_BYTE: u32 = 0x3940_0000;
const MOVE_REGISTER: u32 = 0xAA00_03E0;
const REGISTER_FIELD: u32 = 0x1F;

const MAX_SCALED_OFFSET: u16 = 4095;
const BASE_FIELD: u32 = 0x1F << 5;
const OFFSET_FIELD: u32 = 0xFFF << 10;
const IMMEDIATE16_FIELD: u32 = 0xFFFF << 5;
const IMMEDIATE19_FIELD: u32 = 0x7FFFF << 5;
const IMMEDIATE26_FIELD: u32 = 0x03FF_FFFF;
const CONDITION_FIELD: u32 = 0xF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Base {
    Registers = 19,
    Constants = 20,
    Pool = 21,
}

#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub base: Base,
    pub index: u16,
}

impl Slot {
    pub(super) fn register(index: usize) -> Slot {
        Slot {
            base: Base::Registers,
            index: index as u16,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Pc(usize),
    Exit(usize),
    Epilogue,
}

#[derive(Clone, Copy)]
pub(super) enum Condition {
    Equal = 0,
    Less = 11,
    Greater = 12,
    LessOrEqual = 13,
    GreaterOrEqual = 10,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Fill {
    pub left: Option<Slot>,
    pub right: Option<Slot>,
    pub dest: Option<u16>,
    pub a: Option<u16>,
    pub exit: Option<Target>,
    pub after: Option<Target>,
    pub skip: Option<Target>,
    pub skip_condition: u32,
    pub next: Option<Target>,
    pub jump: Option<Target>,
    pub pc: u32,
    pub word: u32,
    pub address: u64,
    pub machine: u32,
    pub key: Option<Slot>,
}

#[derive(Default)]
pub(super) struct Cache(Vec<(u16, u32)>);

impl Cache {
    pub(super) fn new(pinned: Vec<(u16, u32)>) -> Cache {
        Cache(pinned)
    }

    pub(super) fn machine(&self, slot: u16) -> Option<u32> {
        self.0
            .iter()
            .find(|(pinned, _)| *pinned == slot)
            .map(|(_, machine)| *machine)
    }

    pub(super) fn pinned(&self) -> &[(u16, u32)] {
        &self.0
    }
}

impl Condition {
    pub(super) fn when(self, wanted: bool) -> u32 {
        if wanted { self as u32 } else { self as u32 ^ 1 }
    }
}

pub(super) fn fits(slot: Slot) -> bool {
    slot.index <= MAX_SCALED_OFFSET
}

fn expected(hole: Hole) -> &'static [(u32, u32)] {
    match hole {
        Hole::Left | Hole::Right | Hole::Dest | Hole::SlotA | Hole::SlotA1 | Hole::SlotA2 => {
            &[(LOAD_STORE_MASK, LOAD_64), (LOAD_STORE_MASK, STORE_64)]
        }
        Hole::Exit | Hole::Skip => &[
            (CONDITIONAL_MASK, CONDITIONAL),
            (COMPARE_ZERO_MASK, COMPARE_ZERO),
        ],
        Hole::After => &[(COMPARE_ZERO_MASK, COMPARE_ZERO)],
        Hole::Next | Hole::Jump | Hole::Epilogue => &[(BRANCH_MASK, BRANCH)],
        Hole::PcLow | Hole::PcHigh | Hole::WordLow | Hole::WordHigh | Hole::Address(_) => {
            &[(MOVE_WIDE_MASK, MOVE_WIDE)]
        }
        Hole::Cache => &[(LOAD_STORE_MASK, LOAD_64)],
        Hole::Key => &[(LOAD_STORE_MASK, LOAD_64)],
        Hole::TableFlag
        | Hole::TableMeta
        | Hole::ArrayLength
        | Hole::ArrayPointer
        | Hole::ArrayCapacity
        | Hole::EntriesLength => &[(LOAD_STORE_MASK, LOAD_64), (LOAD_STORE_MASK, STORE_64)],
        Hole::TableAbsent => &[(LOAD_STORE_MASK, LOAD_BYTE)],
        Hole::MirrorDest | Hole::MirrorA | Hole::MirrorA2 | Hole::Reload => &[(u32::MAX, NOP)],
    }
}

pub(super) fn stencils_match() -> bool {
    ALL.iter().all(|stencil| {
        let words = stencil.words();
        stencil.holes().all(|(index, hole)| {
            expected(hole)
                .iter()
                .any(|(mask, value)| words[index] & mask == *value)
        })
    })
}

fn slot_word(word: u32, base: Base, index: u16) -> u32 {
    (word & !(BASE_FIELD | OFFSET_FIELD)) | ((base as u32) << 5) | (u32::from(index) << 10)
}

fn move_register(target: u32, source: u32) -> u32 {
    MOVE_REGISTER | (source << 16) | target
}

fn load(target: u32, slot: u16) -> u32 {
    LOAD_64 | (u32::from(slot) << 10) | ((Base::Registers as u32) << 5) | target
}

fn immediate16(word: u32, value: u64) -> u32 {
    (word & !IMMEDIATE16_FIELD) | (((value & 0xFFFF) as u32) << 5)
}

fn branch19(word: u32, from: usize, to: usize) -> Option<u32> {
    let distance = (to as i64 - from as i64) / 4;
    (-(1 << 18)..(1 << 18))
        .contains(&distance)
        .then_some((word & !IMMEDIATE19_FIELD) | (((distance as u32) & 0x7FFFF) << 5))
}

fn branch26(word: u32, from: usize, to: usize) -> Option<u32> {
    let distance = (to as i64 - from as i64) / 4;
    (-(1 << 25)..(1 << 25))
        .contains(&distance)
        .then_some((word & !IMMEDIATE26_FIELD) | ((distance as u32) & IMMEDIATE26_FIELD))
}

pub(super) struct Context<'a> {
    pub resolve: &'a dyn Fn(Target) -> usize,
    pub cache: &'a Cache,
}

pub(super) fn emit(
    stencil: &Stencil,
    fill: &Fill,
    elide_next: bool,
    context: &Context,
    output: &mut Vec<u32>,
) -> Option<()> {
    let at = output.len() * 4;
    let words = stencil.words();
    let length = if elide_next {
        words.len() - 1
    } else {
        words.len()
    };

    for (index, &word) in words[..length].iter().enumerate() {
        let here = at + index * 4;
        let patched = match stencil.tags[index] {
            None => word,
            Some(hole) => patch(hole, word, fill, here, context, output.last().copied())?,
        };
        output.push(patched);
    }

    Some(())
}

fn slot_for(hole: Hole, fill: &Fill) -> Option<(Base, u16)> {
    let register = |index: Option<u16>| index.map(|index| (Base::Registers, index));
    match hole {
        Hole::Left => fill.left.map(|slot| (slot.base, slot.index)),
        Hole::Key => fill.key.map(|slot| (slot.base, slot.index)),
        Hole::Right => fill.right.map(|slot| (slot.base, slot.index)),
        Hole::Dest => register(fill.dest),
        Hole::SlotA => register(fill.a),
        Hole::SlotA1 => register(fill.a.map(|a| a + 1)),
        Hole::SlotA2 => register(fill.a.map(|a| a + 2)),
        _ => None,
    }
}

fn layout_offset(hole: Hole, layout: &Layout) -> Option<usize> {
    Some(match hole {
        Hole::TableFlag => layout.flag,
        Hole::TableMeta => layout.meta,
        Hole::ArrayLength => layout.length,
        Hole::ArrayPointer => layout.pointer,
        Hole::ArrayCapacity => layout.capacity,
        Hole::EntriesLength => layout.entries_length,
        _ => return None,
    })
}

fn mirror(slot: Option<u16>, cache: &Cache, previous: Option<u32>) -> Option<u32> {
    let Some(machine) = slot.and_then(|slot| cache.machine(slot)) else {
        return Some(NOP);
    };
    Some(move_register(machine, previous? & REGISTER_FIELD))
}

fn patch(
    hole: Hole,
    word: u32,
    fill: &Fill,
    here: usize,
    context: &Context,
    previous: Option<u32>,
) -> Option<u32> {
    let resolve = context.resolve;
    let cache = context.cache;
    match hole {
        Hole::Left
        | Hole::Right
        | Hole::Key
        | Hole::Dest
        | Hole::SlotA
        | Hole::SlotA1
        | Hole::SlotA2 => {
            let (base, index) = slot_for(hole, fill)?;
            if index > MAX_SCALED_OFFSET {
                return None;
            }
            let cached = (base == Base::Registers && word & LOAD_STORE_MASK == LOAD_64)
                .then(|| cache.machine(index))
                .flatten();
            Some(match cached {
                Some(machine) => move_register(word & REGISTER_FIELD, machine),
                None => slot_word(word, base, index),
            })
        }
        Hole::Cache => {
            let slot = fill.dest?;
            (slot <= MAX_SCALED_OFFSET).then(|| load(fill.machine, slot))
        }
        Hole::TableFlag
        | Hole::TableMeta
        | Hole::ArrayLength
        | Hole::ArrayPointer
        | Hole::ArrayCapacity
        | Hole::EntriesLength => {
            let offset = layout_offset(hole, &table_layout()?)?;
            Some((word & !OFFSET_FIELD) | (((offset / 8) as u32) << 10))
        }
        Hole::TableAbsent => {
            let offset = table_layout()?.absent;
            Some((word & !OFFSET_FIELD) | ((offset as u32) << 10))
        }
        Hole::MirrorDest => mirror(fill.dest, cache, previous),
        Hole::MirrorA => mirror(fill.a, cache, previous),
        Hole::MirrorA2 => mirror(fill.a.map(|a| a + 2), cache, previous),
        Hole::Reload => Some(
            fill.dest
                .and_then(|slot| cache.machine(slot).map(|machine| load(machine, slot)))
                .unwrap_or(NOP),
        ),
        Hole::Exit => branch19(word, here, resolve(fill.exit?)),
        Hole::After => branch19(word, here, resolve(fill.after?)),
        Hole::Skip => branch19(word, here, resolve(fill.skip?))
            .map(|word| (word & !CONDITION_FIELD) | fill.skip_condition),
        Hole::Next => branch26(word, here, resolve(fill.next?)),
        Hole::Jump => branch26(word, here, resolve(fill.jump?)),
        Hole::Epilogue => branch26(word, here, resolve(Target::Epilogue)),
        Hole::PcLow => Some(immediate16(word, u64::from(fill.pc))),
        Hole::PcHigh => Some(immediate16(word, u64::from(fill.pc) >> 16)),
        Hole::WordLow => Some(immediate16(word, u64::from(fill.word))),
        Hole::WordHigh => Some(immediate16(word, u64::from(fill.word) >> 16)),
        Hole::Address(part) => Some(immediate16(word, fill.address >> (16 * u32::from(part)))),
    }
}

use std::collections::{BTreeMap, BTreeSet};

use super::helpers::{Helper, append_growing, get_index, get_table, set_index, set_table};
use super::layout::table_layout;
use super::memory::Executable;
use super::patch::{Base, Cache, Condition, Context, Fill, Slot, Target, emit, fits};

use super::stencils::{
    ABS, ADD, CACHE, COMPARE, EPILOGUE, EXIT, FORLOOP, GET_ARRAY, GUARD, GUARD_CELL, GUARD_PATH,
    HELPER, IDIV, JUMP, MAX, MIN, MOD, MUL, PROLOGUE, SET_ARRAY, STORE, SUB, Stencil, TEST, WHOLE,
};

use crate::jit::{Frame, Intrinsic};
use crate::load::Proto;
use crate::op::*;
use crate::shared::Hint;
use crate::value::{CellRef, Kind, Upvalue, Value};

const MAX_BODY: usize = 256;
const INT_TAG: u64 = 0xFFFF;
const TAG_SHIFT: u32 = 48;
const CACHE_REGISTERS: [u32; 6] = [23, 24, 25, 26, 27, 28];
const LOOP_STATE_WEIGHT: usize = 4;

const MAX_SIDE_EXITS: u32 = 64;
const MAX_FUNCTION: usize = 1024;
const MAX_INLINED: usize = 48;
const MAX_ARGUMENT_SETUP: usize = 32;
const SITE_SHIFT: u32 = 20;

const INLINABLE: [&Stencil; 10] = [
    &STORE, &ADD, &SUB, &MUL, &MOD, &IDIV, &COMPARE, &TEST, &JUMP, &GET_ARRAY,
];

#[derive(Clone, Copy)]
enum Region {
    Loop { start: usize },
    Function,
}

pub(super) struct Compiled {
    memory: Executable,
    pool: Box<[u64]>,
    entries: Vec<(usize, usize)>,
    planned_exits: BTreeSet<usize>,
    start: usize,
    finish: usize,
    extent: usize,
    side_exits: std::cell::Cell<u32>,
    _held: Held,
}

#[derive(Default)]
struct Held {
    callees: Vec<Value>,
    cells: Vec<CellRef>,
    #[expect(clippy::vec_box)]
    paths: Vec<Box<LookupPath>>,
}

struct LookupPath {
    environment: CellRef,
    keys: Vec<PathKey>,
    expected: u64,
}

struct PathKey {
    name: Value,
    hash: u64,
    hint: Hint,
}

impl LookupPath {
    fn resolve(&self) -> Option<Value> {
        let cell = self.environment.try_borrow().ok()?;

        let Upvalue::Closed(environment) = &*cell else {
            return None;
        };

        let mut value = environment.duplicate();
        drop(cell);

        for key in &self.keys {
            let next = value.table()?.try_borrow().ok()?.get(&key.name);
            value = next;
        }

        Some(value)
    }

    fn holds(&self) -> bool {
        let Ok(Upvalue::Closed(environment)) = (unsafe { self.environment.try_borrow_unguarded() })
        else {
            return false;
        };

        let mut current: *const Value = environment;

        for key in &self.keys {
            let Some(table) = (unsafe { &*current }).table() else {
                return false;
            };

            let Ok(table) = (unsafe { table.try_borrow_unguarded() }) else {
                return false;
            };

            let Some(found) = table.find_hinted(&key.name, key.hash, &key.hint) else {
                return false;
            };

            current = found;
        }

        unsafe { &*current }.bits() == self.expected
    }
}

unsafe extern "C" fn lookup_path_holds(path: *const LookupPath) -> u32 {
    unsafe { &*path }.holds().into()
}

type Entry = unsafe extern "C" fn(*mut Value, *const Value, *const u64, *const u8) -> usize;

impl Compiled {
    pub(super) fn region(&self) -> std::ops::RangeInclusive<usize> {
        self.start..=self.finish - 1
    }

    pub(super) fn entry_pcs(&self) -> impl Iterator<Item = usize> + '_ {
        self.entries.iter().map(|(pc, _)| *pc)
    }

    pub(super) fn retired(&self) -> bool {
        self.side_exits.get() > MAX_SIDE_EXITS
    }

    fn ready(&self, proto: &Proto, frame: &Frame) -> bool {
        if self.extent > frame.room {
            return false;
        }

        for slot in proto.max_stack..self.extent {
            let value = unsafe { &mut *frame.regs.add(slot) };

            if !value.is_scalar() {
                *value = Value::Nil;
            }
        }

        true
    }

    fn enter(&self, frame: &Frame, offset: usize) -> usize {
        let entry: Entry = unsafe { std::mem::transmute(self.memory.at(0)) };

        unsafe {
            entry(
                frame.regs,
                frame.consts,
                self.pool.as_ptr(),
                self.memory.at(offset),
            )
        }
    }

    fn count(&self, planned: bool) {
        if planned {
            self.side_exits.set(0);
        } else {
            self.side_exits.set(self.side_exits.get() + 1);
        }
    }

    pub(super) fn run(&self, proto: &Proto, frame: &Frame) -> Option<usize> {
        if !self.ready(proto, frame) {
            return None;
        }

        let exit = self.enter(frame, self.entries[0].1);
        self.count(exit == self.finish);
        Some(exit)
    }

    pub(super) fn run_at(&self, proto: &Proto, frame: &Frame, pc: usize) -> Option<usize> {
        let at = self
            .entries
            .binary_search_by_key(&pc, |(entry, _)| *entry)
            .ok()?;

        if !self.ready(proto, frame) {
            return None;
        }

        let exit = self.enter(frame, self.entries[at].1);
        self.count(self.planned_exits.contains(&exit));
        Some(exit)
    }
}

#[derive(Clone, Copy)]
struct Step {
    pc: usize,
    stencil: &'static Stencil,
    fill: Fill,
}

enum Plan {
    Lay(Step),
    Skip,
}

struct Pool(Vec<u64>);

impl Pool {
    fn new() -> Pool {
        Pool(vec![Value::Nil.bits(), Value::Bool(false).bits()])
    }

    fn slot(&mut self, value: Value) -> Slot {
        self.bits(value.bits())
    }

    fn bits(&mut self, bits: u64) -> Slot {
        self.0.push(bits);

        Slot {
            base: Base::Pool,
            index: (self.0.len() - 1) as u16,
        }
    }
}

fn small_int(value: &Value) -> Option<i64> {
    (value.bits() >> TAG_SHIFT == INT_TAG).then(|| ((value.bits() << 16) as i64) >> 16)
}

fn constant(proto: &Proto, index: usize) -> Option<(Slot, &Value)> {
    let slot = Slot {
        base: Base::Constants,
        index: u16::try_from(index).ok()?,
    };

    Some((slot, proto.constants.get(index)?)).filter(|(slot, _)| fits(*slot))
}

fn int_constant(proto: &Proto, index: usize) -> Option<(Slot, i64)> {
    let (slot, value) = constant(proto, index)?;
    Some((slot, small_int(value)?))
}

fn jump_target(pc: usize, jump: u32) -> usize {
    (pc as i64 + 1 + arg_sj(jump)) as usize
}

fn is_metamethod_fallback(instruction: u32) -> bool {
    matches!(opcode(instruction), OP_MMBIN | OP_MMBINI | OP_MMBINK)
}

fn arithmetic(stencil: &'static Stencil, pc: usize, left: Slot, right: Slot, dest: usize) -> Plan {
    Plan::Lay(Step {
        pc,
        stencil,
        fill: Fill {
            left: Some(left),
            right: Some(right),
            dest: Some(dest as u16),
            exit: Some(Target::Exit(pc)),
            next: Some(Target::Pc(pc + 2)),
            ..Fill::default()
        },
    })
}

fn store(pc: usize, source: Slot, dest: usize) -> Plan {
    Plan::Lay(Step {
        pc,
        stencil: &STORE,
        fill: Fill {
            left: Some(source),
            dest: Some(dest as u16),
            exit: Some(Target::Exit(pc)),
            next: Some(Target::Pc(pc + 1)),
            ..Fill::default()
        },
    })
}

fn helper(pc: usize, instruction: u32, call: Helper, writes: Option<usize>) -> Plan {
    Plan::Lay(Step {
        pc,
        stencil: &HELPER,
        fill: Fill {
            dest: writes.map(|slot| slot as u16),
            word: instruction,
            address: call as usize as u64,
            exit: Some(Target::Exit(pc)),
            next: Some(Target::Pc(pc + 1)),
            ..Fill::default()
        },
    })
}

fn branch(
    code: &[u32],
    pc: usize,
    stencil: &'static Stencil,
    fill: Fill,
    condition: Condition,
    skip_when: bool,
) -> Option<Plan> {
    let jump = *code.get(pc + 1)?;

    if opcode(jump) != OP_JMP {
        return None;
    }

    Some(Plan::Lay(Step {
        pc,
        stencil,
        fill: Fill {
            exit: Some(Target::Exit(pc)),
            skip: Some(Target::Pc(pc + 2)),
            skip_condition: condition.when(skip_when),
            jump: Some(Target::Pc(jump_target(pc + 1, jump))),
            ..fill
        },
    }))
}

fn compare(code: &[u32], pc: usize, left: Slot, right: Slot, condition: Condition) -> Option<Plan> {
    let fill = Fill {
        left: Some(left),
        right: Some(right),
        ..Fill::default()
    };

    branch(code, pc, &COMPARE, fill, condition, !arg_k(code[pc]))
}

fn table_access(proto: &Proto, pool: &mut Pool, pc: usize, instruction: u32) -> Option<Plan> {
    let a = arg_a(instruction);
    let b = arg_b(instruction);
    let c = arg_c(instruction);

    let fill = match opcode(instruction) {
        OP_GETTABLE => Fill {
            left: Some(Slot::register(b)),
            key: Some(Slot::register(c)),
            dest: Some(a as u16),
            ..Fill::default()
        },
        OP_GETI => Fill {
            left: Some(Slot::register(b)),
            key: Some(pool.slot(Value::Int(c as i64))),
            dest: Some(a as u16),
            ..Fill::default()
        },
        OP_SETTABLE | OP_SETI => {
            let value = if arg_k(instruction) {
                constant(proto, c)?.0
            } else {
                Slot::register(c)
            };

            let key = if opcode(instruction) == OP_SETI {
                pool.slot(Value::Int(b as i64))
            } else {
                Slot::register(b)
            };

            Fill {
                left: Some(Slot::register(a)),
                key: Some(key),
                right: Some(value),
                word: instruction,
                address: append_growing as Helper as usize as u64,
                ..Fill::default()
            }
        }
        _ => return None,
    };

    let stencil = if fill.dest.is_some() {
        &GET_ARRAY
    } else {
        &SET_ARRAY
    };

    Some(Plan::Lay(Step {
        pc,
        stencil,
        fill: Fill {
            exit: Some(Target::Exit(pc)),
            next: Some(Target::Pc(pc + 1)),
            ..fill
        },
    }))
}

fn arithmetic_plan(proto: &Proto, pool: &mut Pool, pc: usize, instruction: u32) -> Option<Plan> {
    if !proto
        .code
        .get(pc + 1)
        .is_some_and(|next| is_metamethod_fallback(*next))
    {
        return None;
    }

    let a = arg_a(instruction);
    let left = Slot::register(arg_b(instruction));
    let register_right = Slot::register(arg_c(instruction));

    let plan = match opcode(instruction) {
        OP_ADD => arithmetic(&ADD, pc, left, register_right, a),
        OP_SUB => arithmetic(&SUB, pc, left, register_right, a),
        OP_MUL => arithmetic(&MUL, pc, left, register_right, a),
        OP_MOD => arithmetic(&MOD, pc, left, register_right, a),
        OP_IDIV => arithmetic(&IDIV, pc, left, register_right, a),
        OP_ADDI => arithmetic(
            &ADD,
            pc,
            left,
            pool.slot(Value::Int(arg_sc(instruction))),
            a,
        ),
        OP_ADDK => arithmetic(
            &ADD,
            pc,
            left,
            int_constant(proto, arg_c(instruction))?.0,
            a,
        ),
        OP_SUBK => arithmetic(
            &SUB,
            pc,
            left,
            int_constant(proto, arg_c(instruction))?.0,
            a,
        ),
        OP_MULK => arithmetic(
            &MUL,
            pc,
            left,
            int_constant(proto, arg_c(instruction))?.0,
            a,
        ),
        OP_MODK | OP_IDIVK => {
            let (slot, divisor) = int_constant(proto, arg_c(instruction))?;

            if divisor <= 0 {
                return None;
            }

            let stencil = if opcode(instruction) == OP_MODK {
                &MOD
            } else {
                &IDIV
            };

            arithmetic(stencil, pc, left, slot, a)
        }
        _ => return None,
    };

    Some(plan)
}

fn plan(proto: &Proto, pool: &mut Pool, pc: usize, region: Region) -> Option<Plan> {
    let code = &proto.code;
    let instruction = code[pc];
    let a = arg_a(instruction);
    let register_a = Slot::register(a);

    let plan = match opcode(instruction) {
        OP_MOVE => store(pc, Slot::register(arg_b(instruction)), a),
        OP_LOADI => store(pc, pool.slot(Value::Int(arg_sbx(instruction))), a),
        OP_LOADF => store(pc, pool.slot(Value::Float(arg_sbx(instruction) as f64)), a),
        OP_LOADFALSE => store(pc, pool.slot(Value::Bool(false)), a),
        OP_LOADTRUE => store(pc, pool.slot(Value::Bool(true)), a),
        OP_LOADNIL if arg_b(instruction) == 0 && !arg_k(instruction) => {
            store(pc, pool.slot(Value::Nil), a)
        }
        OP_LOADK => {
            let (slot, value) = constant(proto, arg_bx(instruction))?;

            if !value.is_scalar() {
                return None;
            }

            store(pc, slot, a)
        }
        OP_ADD | OP_SUB | OP_MUL | OP_MOD | OP_IDIV | OP_ADDI | OP_ADDK | OP_SUBK | OP_MULK
        | OP_MODK | OP_IDIVK => arithmetic_plan(proto, pool, pc, instruction)?,
        OP_MMBIN | OP_MMBINI | OP_MMBINK => Plan::Skip,
        OP_GETTABLE | OP_GETI | OP_SETTABLE | OP_SETI if table_layout().is_some() => {
            table_access(proto, pool, pc, instruction)?
        }
        OP_GETTABLE => helper(pc, instruction, get_table, Some(a)),
        OP_GETI => helper(pc, instruction, get_index, Some(a)),
        OP_SETTABLE => helper(pc, instruction, set_table, None),
        OP_SETI => helper(pc, instruction, set_index, None),
        OP_JMP => Plan::Lay(Step {
            pc,
            stencil: &JUMP,
            fill: Fill {
                jump: Some(Target::Pc(jump_target(pc, instruction))),
                ..Fill::default()
            },
        }),
        OP_EQ => compare(
            code,
            pc,
            register_a,
            Slot::register(arg_b(instruction)),
            Condition::Equal,
        )?,
        OP_LT => compare(
            code,
            pc,
            register_a,
            Slot::register(arg_b(instruction)),
            Condition::Less,
        )?,
        OP_LE => compare(
            code,
            pc,
            register_a,
            Slot::register(arg_b(instruction)),
            Condition::LessOrEqual,
        )?,
        OP_EQI | OP_LTI | OP_LEI | OP_GTI | OP_GEI => {
            let condition = match opcode(instruction) {
                OP_EQI => Condition::Equal,
                OP_LTI => Condition::Less,
                OP_LEI => Condition::LessOrEqual,
                OP_GTI => Condition::Greater,
                _ => Condition::GreaterOrEqual,
            };

            let right = pool.slot(Value::Int(arg_sb(instruction)));
            compare(code, pc, register_a, right, condition)?
        }
        OP_TEST => {
            let fill = Fill {
                a: Some(a as u16),
                ..Fill::default()
            };

            branch(code, pc, &TEST, fill, Condition::Equal, arg_k(instruction))?
        }
        OP_FORLOOP => {
            let Region::Loop { start } = region else {
                return None;
            };

            Plan::Lay(Step {
                pc,
                stencil: &FORLOOP,
                fill: Fill {
                    a: Some(a as u16),
                    exit: Some(Target::Exit(pc)),
                    after: Some(Target::Exit(pc + 1)),
                    jump: Some(Target::Pc(start)),
                    ..Fill::default()
                },
            })
        }
        _ => return None,
    };

    Some(plan)
}

fn loop_end(code: &[u32], prep: usize) -> Option<usize> {
    let instruction = code[prep];
    let end = prep + arg_bx(instruction) + 1;
    let closing = *code.get(end)?;
    let closes_this_loop = opcode(closing) == OP_FORLOOP
        && arg_a(closing) == arg_a(instruction)
        && end + 1 - arg_bx(closing) == prep + 1;
    (closes_this_loop && end - prep <= MAX_BODY).then_some(end)
}

fn targets(fill: &Fill) -> impl Iterator<Item = Target> {
    [fill.exit, fill.after, fill.skip, fill.next, fill.jump]
        .into_iter()
        .flatten()
}

fn register_uses(step: &Step) -> Vec<(u16, usize)> {
    let fill = &step.fill;
    let mut uses = Vec::new();

    for slot in [fill.left, fill.right, fill.key].into_iter().flatten() {
        if slot.base == Base::Registers {
            uses.push((slot.index, 1));
        }
    }

    if let Some(dest) = fill.dest {
        uses.push((dest, 1));
    }

    if let Some(a) = fill.a {
        let weight = if std::ptr::eq(step.stencil, &FORLOOP) {
            LOOP_STATE_WEIGHT
        } else {
            1
        };

        uses.push((a, weight));

        if std::ptr::eq(step.stencil, &FORLOOP) {
            uses.push((a + 1, 1));
            uses.push((a + 2, weight));
        }
    }

    uses
}

fn pin_hot_registers(steps: &[Step]) -> Cache {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();

    for (slot, weight) in steps.iter().flat_map(register_uses) {
        *counts.entry(slot).or_default() += weight;
    }

    let mut ranked: Vec<(u16, usize)> = counts.into_iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    Cache::new(
        ranked
            .into_iter()
            .zip(CACHE_REGISTERS)
            .map(|((slot, _), machine)| (slot, machine))
            .collect(),
    )
}

struct Layout {
    steps: Vec<Step>,
    pool: Pool,
    held: Held,
    entries: Vec<usize>,
    start: usize,
    finish: usize,
}

fn extent(steps: &[Step]) -> usize {
    let register = |slot: Option<Slot>| {
        slot.filter(|slot| slot.base == Base::Registers)
            .map(|slot| usize::from(slot.index) + 1)
    };

    steps
        .iter()
        .flat_map(|step| {
            let fill = &step.fill;
            [
                register(fill.left),
                register(fill.right),
                register(fill.key),
                fill.dest.map(|dest| usize::from(dest) + 1),
                fill.a.map(|a| usize::from(a) + 3),
            ]
        })
        .flatten()
        .max()
        .unwrap_or(0)
}

fn assemble(layout: Layout) -> Option<Compiled> {
    let Layout {
        steps,
        pool,
        held,
        entries,
        start,
        finish,
    } = layout;

    if pool.0.len() > usize::from(u16::MAX) || entries.is_empty() {
        return None;
    }

    let laid: BTreeMap<usize, usize> = steps
        .iter()
        .enumerate()
        .map(|(position, step)| (step.pc, position))
        .collect();
    let exit_pcs: std::collections::BTreeSet<usize> = steps
        .iter()
        .flat_map(|step| targets(&step.fill))
        .filter_map(|target| match target {
            Target::Exit(pc) => Some(pc),
            Target::Pc(pc) if !laid.contains_key(&pc) => Some(pc),
            _ => None,
        })
        .collect();

    if exit_pcs.iter().any(|pc| *pc >= finish.max(1 << SITE_SHIFT)) {
        return None;
    }

    let planned_exits = exit_pcs
        .iter()
        .copied()
        .filter(|pc| !laid.contains_key(pc))
        .collect();

    let elide: Vec<bool> = steps
        .iter()
        .enumerate()
        .map(|(position, step)| {
            step.stencil.ends_with_next()
                && steps.get(position + 1).map(|next| Target::Pc(next.pc)) == step.fill.next
        })
        .collect();

    let cache = pin_hot_registers(&steps);
    let trampoline = (cache.pinned().len() * CACHE.tags.len() + JUMP.tags.len()) * 4;
    let preheader = PROLOGUE.tags.len() * 4;
    let mut at = preheader + entries.len() * trampoline;
    let mut offsets = BTreeMap::new();

    for (step, elided) in steps.iter().zip(&elide) {
        offsets.insert(step.pc, at);
        at += (step.stencil.tags.len() - usize::from(*elided)) * 4;
    }

    let mut exits = BTreeMap::new();

    for pc in &exit_pcs {
        exits.insert(*pc, at);
        at += EXIT.tags.len() * 4;
    }

    let epilogue = at;

    let resolve = |target: Target| match target {
        Target::Pc(pc) => offsets
            .get(&pc)
            .or_else(|| exits.get(&pc))
            .copied()
            .unwrap_or(epilogue),
        Target::Exit(pc) => exits.get(&pc).copied().unwrap_or(epilogue),
        Target::Epilogue => epilogue,
    };

    let context = Context {
        resolve: &resolve,
        cache: &cache,
    };

    let mut words = Vec::with_capacity(epilogue / 4 + EPILOGUE.tags.len());
    emit(&PROLOGUE, &Fill::default(), false, &context, &mut words)?;

    for &entry in &entries {
        if !offsets.contains_key(&entry) {
            return None;
        }

        for &(slot, machine) in cache.pinned() {
            let fill = Fill {
                dest: Some(slot),
                machine,
                ..Fill::default()
            };

            emit(&CACHE, &fill, false, &context, &mut words)?;
        }

        let fill = Fill {
            jump: Some(Target::Pc(entry)),
            ..Fill::default()
        };

        emit(&JUMP, &fill, false, &context, &mut words)?;
    }

    for (step, elided) in steps.iter().zip(&elide) {
        emit(step.stencil, &step.fill, *elided, &context, &mut words)?;
    }

    for pc in &exit_pcs {
        let fill = Fill {
            pc: u32::try_from(*pc).ok()?,
            ..Fill::default()
        };

        emit(&EXIT, &fill, false, &context, &mut words)?;
    }

    emit(&EPILOGUE, &Fill::default(), false, &context, &mut words)?;

    if words.len() * 4 != epilogue + EPILOGUE.tags.len() * 4 {
        return None;
    }

    Some(Compiled {
        memory: Executable::new(&words)?,
        pool: pool.0.into_boxed_slice(),
        entries: entries
            .iter()
            .enumerate()
            .map(|(index, pc)| (*pc, preheader + index * trampoline))
            .collect(),
        planned_exits,
        start,
        finish,
        extent: extent(&steps),
        side_exits: std::cell::Cell::new(0),
        _held: held,
    })
}

fn virtual_pc(site: usize, pc: usize) -> usize {
    ((site + 1) << SITE_SHIFT) + pc
}

struct Inlining<'a> {
    proto: &'a Proto,
    frame: &'a Frame<'a>,
    first: usize,
    plans: Vec<Option<Plan>>,
    pool: Pool,
    held: Held,
    extra: Vec<Step>,
}

#[derive(Clone, Copy)]
struct Site {
    index: usize,
    call: usize,
    a: usize,
    load: usize,
    wanted: usize,
}

impl Site {
    fn offset(&self) -> usize {
        self.a + 1
    }

    fn pc(&self, pc: usize) -> usize {
        virtual_pc(self.index, pc)
    }
}

enum Loader {
    Register(usize),
    Cell(CellRef, u64),
    Path(Box<LookupPath>),
}

impl Inlining<'_> {
    fn plan_at(&self, pc: usize) -> Option<&Plan> {
        self.plans.get(pc.checked_sub(self.first)?)?.as_ref()
    }

    fn set_plan(&mut self, pc: usize, plan: Plan) {
        self.plans[pc - self.first] = Some(plan);
    }

    fn load_pc(&self, call: usize, a: usize) -> Option<usize> {
        let lowest = call.saturating_sub(MAX_ARGUMENT_SETUP).max(self.first);

        for pc in (lowest..call).rev() {
            let instruction = self.proto.code[pc];

            if matches!(opcode(instruction), OP_MOVE | OP_GETUPVAL | OP_GETTABUP)
                && arg_a(instruction) == a
            {
                return Some(pc);
            }

            if opcode(instruction) == OP_GETFIELD
                && arg_a(instruction) == a
                && arg_b(instruction) == a
                && pc > self.first
                && opcode(self.proto.code[pc - 1]) == OP_GETTABUP
                && arg_a(self.proto.code[pc - 1]) == a
            {
                return Some(pc - 1);
            }

            match self.plan_at(pc)? {
                Plan::Skip => {}
                Plan::Lay(step) => {
                    let setup = [
                        &STORE, &ADD, &SUB, &MUL, &MOD, &IDIV, &GET_ARRAY, &COMPARE, &TEST, &JUMP,
                    ]
                    .iter()
                    .any(|allowed| std::ptr::eq(*allowed, step.stencil));
                    let writes_below = step.fill.dest.is_some_and(|dest| usize::from(dest) <= a);
                    let leaves = targets(&step.fill)
                        .any(|target| matches!(target, Target::Pc(to) if to <= pc || to > call));

                    if !setup || writes_below || leaves {
                        return None;
                    }
                }
            }
        }

        None
    }

    fn loader(&self, load: usize) -> Option<(Loader, Value)> {
        let instruction = self.proto.code[load];

        match opcode(instruction) {
            OP_MOVE => {
                let source = arg_b(instruction);
                let value = unsafe { &*self.frame.regs.add(source) }.duplicate();
                Some((Loader::Register(source), value))
            }
            OP_GETUPVAL => {
                let cell = self.frame.upvalues.get(arg_b(instruction))?;

                let Upvalue::Closed(value) = (unsafe { &*cell.as_ptr() }) else {
                    return None;
                };

                let address = value as *const Value as u64;
                Some((Loader::Cell(cell.clone(), address), value.duplicate()))
            }
            OP_GETTABUP => {
                let environment = self.frame.upvalues.get(arg_b(instruction))?.clone();
                let mut keys = vec![self.path_key(arg_c(instruction))?];
                let field = self.proto.code[load + 1];

                if opcode(field) == OP_GETFIELD
                    && arg_a(field) == arg_a(instruction)
                    && arg_b(field) == arg_a(instruction)
                {
                    keys.push(self.path_key(arg_c(field))?);
                }

                let mut path = LookupPath {
                    environment,
                    keys,
                    expected: 0,
                };

                let value = path.resolve()?;
                path.expected = value.bits();
                Some((Loader::Path(Box::new(path)), value))
            }
            _ => None,
        }
    }

    fn path_key(&self, index: usize) -> Option<PathKey> {
        let name = self.proto.constants.get(index)?;
        name.is_str().then(|| PathKey {
            name: name.duplicate(),
            hash: self.proto.constant_hashes[index],
            hint: Hint::unknown(),
        })
    }

    fn relocate(&mut self, callee: &Proto, step: Step, site: &Site) -> Option<Step> {
        let offset = site.offset();
        let mut fill = step.fill;

        let mut shift = |slot: Option<Slot>| -> Option<Option<Slot>> {
            let Some(slot) = slot else {
                return Some(None);
            };

            Some(Some(match slot.base {
                Base::Registers => Some(Slot::register(usize::from(slot.index) + offset))
                    .filter(|slot| fits(*slot))?,
                Base::Constants => self
                    .pool
                    .bits(callee.constants.get(usize::from(slot.index))?.bits()),
                Base::Pool => slot,
            }))
        };

        fill.left = shift(fill.left)?;
        fill.right = shift(fill.right)?;
        fill.key = shift(fill.key)?;
        let moved = |register: u16| u16::try_from(usize::from(register) + offset).ok();
        fill.dest = fill
            .dest
            .map(moved)
            .map(|dest| dest.ok_or(()))
            .transpose()
            .ok()?;
        fill.a = fill.a.map(moved).map(|a| a.ok_or(())).transpose().ok()?;

        let retarget = |target: Option<Target>| {
            target.map(|target| match target {
                Target::Pc(pc) => Target::Pc(site.pc(pc)),
                Target::Exit(_) => Target::Exit(site.load),
                Target::Epilogue => Target::Epilogue,
            })
        };

        fill.exit = retarget(fill.exit);
        fill.after = retarget(fill.after);
        fill.skip = retarget(fill.skip);
        fill.next = retarget(fill.next);
        fill.jump = retarget(fill.jump);
        Some(Step {
            pc: site.pc(step.pc),
            stencil: step.stencil,
            fill,
        })
    }

    fn intrinsic(intrinsic: Intrinsic, site: &Site) -> Step {
        let pc = site.pc(0);
        let after = Target::Pc(site.call + 1);

        if site.wanted == 1 {
            return Step {
                pc,
                stencil: &JUMP,
                fill: Fill {
                    jump: Some(after),
                    ..Fill::default()
                },
            };
        }

        let stencil = match intrinsic {
            Intrinsic::Whole => &WHOLE,
            Intrinsic::Abs => &ABS,
            Intrinsic::Max => &MAX,
            Intrinsic::Min => &MIN,
        };

        let first = Slot::register(site.offset());
        let second = Slot::register(site.offset() + intrinsic.arity() - 1);

        Step {
            pc,
            stencil,
            fill: Fill {
                left: Some(first),
                right: Some(second),
                dest: Some(site.a as u16),
                exit: Some(Target::Exit(site.load)),
                next: Some(after),
                ..Fill::default()
            },
        }
    }

    fn returning(instruction: u32, pc: usize, site: &Site) -> Step {
        let after = Target::Pc(site.call + 1);

        let source = match opcode(instruction) {
            OP_RETURN1 => Slot::register(arg_a(instruction) + site.offset()),
            _ => Slot {
                base: Base::Pool,
                index: 0,
            },
        };

        if site.wanted == 1 {
            return Step {
                pc,
                stencil: &JUMP,
                fill: Fill {
                    jump: Some(after),
                    ..Fill::default()
                },
            };
        }

        Step {
            pc,
            stencil: &STORE,
            fill: Fill {
                left: Some(source),
                dest: Some(site.a as u16),
                exit: Some(Target::Exit(site.load)),
                next: Some(after),
                ..Fill::default()
            },
        }
    }

    fn body(&mut self, callee: &Proto, site: &Site) -> Option<Vec<Step>> {
        let mut scratch = Pool(Vec::new());
        std::mem::swap(&mut scratch, &mut self.pool);
        let mut planned = Vec::new();

        for pc in 0..callee.code.len() {
            let instruction = callee.code[pc];

            if matches!(opcode(instruction), OP_RETURN0 | OP_RETURN1) {
                planned.push(Some((pc, None)));
                continue;
            }

            match plan(callee, &mut scratch, pc, Region::Function) {
                Some(Plan::Lay(step)) => planned.push(Some((pc, Some(step)))),
                Some(Plan::Skip) => planned.push(None),
                None => {
                    std::mem::swap(&mut scratch, &mut self.pool);
                    return None;
                }
            }
        }

        std::mem::swap(&mut scratch, &mut self.pool);

        let laid: BTreeSet<usize> = planned.iter().flatten().map(|(pc, _)| *pc).collect();
        let mut steps = Vec::new();

        for (pc, step) in planned.into_iter().flatten() {
            let Some(step) = step else {
                steps.push(Self::returning(callee.code[pc], site.pc(pc), site));
                continue;
            };

            let inlinable = INLINABLE
                .iter()
                .any(|allowed| std::ptr::eq(*allowed, step.stencil));
            let writes_parameter = step
                .fill
                .dest
                .is_some_and(|dest| usize::from(dest) < callee.params);
            let unlaid_target = targets(&step.fill)
                .any(|target| matches!(target, Target::Pc(to) if !laid.contains(&to)));

            if !inlinable || writes_parameter || unlaid_target {
                return None;
            }

            steps.push(self.relocate(callee, step, site)?);
        }

        Some(steps)
    }

    fn inline(&mut self, call: usize, site: usize) -> Option<()> {
        let instruction = self.proto.code[call];
        let a = arg_a(instruction);
        let arguments = arg_b(instruction).checked_sub(1)?;
        let wanted = arg_c(instruction);

        if !matches!(wanted, 1 | 2) {
            return None;
        }

        let load = self.load_pc(call, a)?;
        let (loader, value) = self.loader(load)?;

        let site = Site {
            index: site,
            call,
            a,
            load,
            wanted,
        };

        let (target, steps) = match value.kind() {
            Kind::Lua(closure) => {
                let callee = closure.proto.clone();

                if callee.params != arguments || callee.code.len() > MAX_INLINED {
                    return None;
                }

                (Target::Pc(site.pc(0)), self.body(&callee, &site)?)
            }
            Kind::Native(_) => {
                let intrinsic = self
                    .frame
                    .intrinsics
                    .iter()
                    .find(|(known, _)| known.bits() == value.bits())
                    .map(|(_, intrinsic)| *intrinsic)?;

                if intrinsic.arity() != arguments {
                    return None;
                }

                let step = Self::intrinsic(intrinsic, &site);
                (Target::Pc(step.pc), vec![step])
            }
            _ => return None,
        };

        let expected = self.pool.bits(value.bits());

        let guard = match &loader {
            Loader::Register(source) => Step {
                pc: load,
                stencil: &GUARD,
                fill: Fill {
                    left: Some(Slot::register(*source)),
                    right: Some(expected),
                    exit: Some(Target::Exit(load)),
                    next: Some(Target::Pc(load + 1)),
                    ..Fill::default()
                },
            },
            Loader::Cell(_, address) => Step {
                pc: load,
                stencil: &GUARD_CELL,
                fill: Fill {
                    left: Some(self.pool.bits(*address)),
                    right: Some(expected),
                    exit: Some(Target::Exit(load)),
                    next: Some(Target::Pc(load + 1)),
                    ..Fill::default()
                },
            },
            Loader::Path(path) => Step {
                pc: load,
                stencil: &GUARD_PATH,
                fill: Fill {
                    left: Some(self.pool.bits(&**path as *const LookupPath as u64)),
                    address: lookup_path_holds as unsafe extern "C" fn(*const LookupPath) -> u32
                        as usize as u64,
                    exit: Some(Target::Exit(load)),
                    next: Some(Target::Pc(load + path.keys.len())),
                    ..Fill::default()
                },
            },
        };

        if let Loader::Path(path) = &loader
            && path.keys.len() == 2
        {
            self.set_plan(load + 1, Plan::Skip);
        }

        self.set_plan(load, Plan::Lay(guard));

        for pc in load + 1..call {
            if let Some(Some(Plan::Lay(step))) = self.plans.get_mut(pc - self.first) {
                for target in [
                    &mut step.fill.exit,
                    &mut step.fill.after,
                    &mut step.fill.skip,
                    &mut step.fill.next,
                    &mut step.fill.jump,
                ] {
                    if let Some(Target::Exit(_)) = target {
                        *target = Some(Target::Exit(load));
                    }
                }
            }
        }

        self.set_plan(
            call,
            Plan::Lay(Step {
                pc: call,
                stencil: &JUMP,
                fill: Fill {
                    jump: Some(target),
                    ..Fill::default()
                },
            }),
        );
        self.extra.extend(steps);

        match loader {
            Loader::Cell(cell, _) => self.held.cells.push(cell),
            Loader::Path(path) => self.held.paths.push(path),
            Loader::Register(_) => {}
        }

        self.held.callees.push(value);
        Some(())
    }

    fn inline_calls(&mut self) {
        let mut site = 0;

        for pc in self.first..self.first + self.plans.len() {
            if opcode(self.proto.code[pc]) == OP_CALL
                && self.plan_at(pc).is_none()
                && self.inline(pc, site).is_some()
            {
                site += 1;
            }
        }
    }

    fn into_layout(self, entries: Vec<usize>, start: usize, finish: usize) -> Layout {
        let mut steps: Vec<Step> = self
            .plans
            .into_iter()
            .flatten()
            .filter_map(|plan| match plan {
                Plan::Lay(step) => Some(step),
                Plan::Skip => None,
            })
            .collect();
        steps.extend(self.extra);

        Layout {
            steps,
            pool: self.pool,
            held: self.held,
            entries,
            start,
            finish,
        }
    }
}

fn plan_range<'a>(
    proto: &'a Proto,
    frame: &'a Frame<'a>,
    range: std::ops::Range<usize>,
    region: Region,
) -> Inlining<'a> {
    let mut pool = Pool::new();
    let plans = range
        .clone()
        .map(|pc| plan(proto, &mut pool, pc, region))
        .collect();

    let mut inlining = Inlining {
        proto,
        frame,
        first: range.start,
        plans,
        pool,
        held: Held::default(),
        extra: Vec::new(),
    };

    inlining.inline_calls();
    inlining
}

pub(super) fn compile(proto: &Proto, frame: &Frame, prep: usize) -> Option<Compiled> {
    let end = loop_end(&proto.code, prep)?;
    let start = prep + 1;
    let inlining = plan_range(proto, frame, start..end + 1, Region::Loop { start });

    if inlining.plans.iter().any(Option::is_none) {
        return None;
    }

    assemble(inlining.into_layout(vec![start], start, end + 1))
}

fn loop_headers(proto: &Proto, covered: &[bool]) -> Vec<usize> {
    let mut headers: Vec<usize> = proto
        .code
        .iter()
        .enumerate()
        .filter(|(_, instruction)| opcode(**instruction) == OP_JMP && arg_sj(**instruction) < 0)
        .map(|(pc, instruction)| (jump_target(pc, *instruction), pc))
        .filter(|(header, back_edge)| covered[*header..=*back_edge].iter().all(|covers| *covers))
        .map(|(header, _)| header)
        .collect();
    headers.sort_unstable();
    headers.dedup();
    headers
}

pub(super) fn compile_function(proto: &Proto, frame: &Frame) -> Option<Compiled> {
    let length = proto.code.len();

    if length == 0 || length > MAX_FUNCTION {
        return None;
    }

    let inlining = plan_range(proto, frame, 0..length, Region::Function);
    let covered: Vec<bool> = inlining.plans.iter().map(Option::is_some).collect();
    let laid: BTreeSet<usize> = inlining
        .plans
        .iter()
        .flatten()
        .filter_map(|plan| match plan {
            Plan::Lay(step) => Some(step.pc),
            Plan::Skip => None,
        })
        .collect();
    let entries: Vec<usize> = loop_headers(proto, &covered)
        .into_iter()
        .filter(|header| laid.contains(header))
        .collect();
    assemble(inlining.into_layout(entries, 0, length))
}

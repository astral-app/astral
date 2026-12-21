use std::collections::BTreeMap;

use super::helpers::{Helper, append_growing, get_index, get_table, set_index, set_table};
use super::layout::table_layout;
use super::memory::Executable;
use super::patch::{Base, Cache, Condition, Context, Fill, Slot, Target, emit, fits};
use super::stencils::{
    ADD, CACHE, COMPARE, EPILOGUE, EXIT, FORLOOP, GET_ARRAY, HELPER, IDIV, JUMP, MOD, MUL,
    PROLOGUE, SET_ARRAY, STORE, SUB, Stencil, TEST,
};
use crate::load::Proto;
use crate::op::*;
use crate::value::Value;

const MAX_BODY: usize = 256;
const INT_TAG: u64 = 0xFFFF;
const TAG_SHIFT: u32 = 48;
const CACHE_REGISTERS: [u32; 6] = [23, 24, 25, 26, 27, 28];
const LOOP_STATE_WEIGHT: usize = 4;

const MAX_SIDE_EXITS: u32 = 64;
const MAX_FUNCTION: usize = 1024;

#[derive(Clone, Copy)]
enum Region {
    Loop { start: usize },
    Function,
}

pub(super) struct Compiled {
    memory: Executable,
    pool: Box<[u64]>,
    entries: Vec<(usize, usize)>,
    planned_exits: std::collections::BTreeSet<usize>,
    start: usize,
    finish: usize,
    side_exits: std::cell::Cell<u32>,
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

    fn enter(&self, regs: *mut Value, consts: *const Value, offset: usize) -> usize {
        let entry: Entry = unsafe { std::mem::transmute(self.memory.at(0)) };
        unsafe { entry(regs, consts, self.pool.as_ptr(), self.memory.at(offset)) }
    }

    fn count(&self, planned: bool) {
        if planned {
            self.side_exits.set(0);
        } else {
            self.side_exits.set(self.side_exits.get() + 1);
        }
    }

    pub(super) fn run(&self, regs: *mut Value, consts: *const Value) -> usize {
        let exit = self.enter(regs, consts, self.entries[0].1);
        self.count(exit == self.finish);
        exit
    }

    pub(super) fn run_at(
        &self,
        regs: *mut Value,
        consts: *const Value,
        pc: usize,
    ) -> Option<usize> {
        let at = self
            .entries
            .binary_search_by_key(&pc, |(entry, _)| *entry)
            .ok()?;
        let exit = self.enter(regs, consts, self.entries[at].1);
        self.count(self.planned_exits.contains(&exit));
        Some(exit)
    }
}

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
        self.0.push(value.bits());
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
        OP_LOADNIL if arg_b(instruction) == 0 => store(pc, pool.slot(Value::Nil), a),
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
    entries: Vec<usize>,
    start: usize,
    finish: usize,
}

fn assemble(layout: Layout) -> Option<Compiled> {
    let Layout {
        steps,
        pool,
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
        side_exits: std::cell::Cell::new(0),
    })
}

pub(super) fn compile(proto: &Proto, prep: usize) -> Option<Compiled> {
    let end = loop_end(&proto.code, prep)?;
    let start = prep + 1;
    let region = Region::Loop { start };
    let mut pool = Pool::new();
    let mut steps = Vec::new();

    for pc in start..=end {
        if let Plan::Lay(step) = plan(proto, &mut pool, pc, region)? {
            steps.push(step);
        }
    }

    assemble(Layout {
        steps,
        pool,
        entries: vec![start],
        start,
        finish: end + 1,
    })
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

pub(super) fn compile_function(proto: &Proto) -> Option<Compiled> {
    let length = proto.code.len();
    if length == 0 || length > MAX_FUNCTION {
        return None;
    }
    let mut pool = Pool::new();
    let mut steps = Vec::new();
    let mut covered = vec![false; length];

    for (pc, covers) in covered.iter_mut().enumerate() {
        match plan(proto, &mut pool, pc, Region::Function) {
            Some(Plan::Lay(step)) => {
                steps.push(step);
                *covers = true;
            }
            Some(Plan::Skip) => *covers = true,
            None => {}
        }
    }

    let laid: std::collections::BTreeSet<usize> = steps.iter().map(|step| step.pc).collect();
    let entries: Vec<usize> = loop_headers(proto, &covered)
        .into_iter()
        .filter(|header| laid.contains(header))
        .collect();

    assemble(Layout {
        steps,
        pool,
        entries,
        start: 0,
        finish: length,
    })
}

use crate::value::Kind;
use std::cell::Cell;

use crate::fuse::*;
use crate::load::Proto;
use crate::op::*;
use crate::shared::Hint;
use crate::table::Table;
use crate::text::Str;
use crate::value::{Closure, Upvalue, Value};
use crate::vm::{self as arith, Vm, number_order, quick_arith};

pub(crate) struct Ctx {
    proto: Cell<*const Proto>,
    closure: Cell<*const Closure>,
    base: Cell<usize>,
    stop: usize,
    pub switched: Cell<bool>,
}

impl Ctx {
    pub(crate) fn new(stop: usize) -> Ctx {
        Ctx {
            proto: Cell::new(std::ptr::null()),
            closure: Cell::new(std::ptr::null()),
            base: Cell::new(0),
            stop,
            switched: Cell::new(false),
        }
    }

    #[inline(always)]
    fn reload(&self, vm: &mut Vm) -> (usize, Pins) {
        let (closure, base, pc) = vm.frame_view();
        (pc, self.enter(vm, closure, base))
    }

    #[inline(always)]
    fn enter(&self, vm: &mut Vm, closure: *const Closure, base: usize) -> Pins {
        let proto: &Proto = unsafe { &(*closure).proto };
        self.proto.set(proto);
        self.closure.set(closure);
        self.base.set(base);

        Pins {
            regs: unsafe { vm.stack.as_mut_ptr().add(base) },
            code: proto.fast_code.as_ptr().cast::<u32>(),
            consts: proto.constants.as_ptr(),
            length: proto.fast_code.len(),
        }
    }
}

#[derive(Clone, Copy)]
struct Pins {
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    length: usize,
}

type Handler = extern "rust-preserve-none" fn(
    &mut Vm,
    &Ctx,
    *mut Value,
    *const u32,
    *const Value,
    u32,
    usize,
) -> usize;

macro_rules! next {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $pc:expr) => {{
        let pc = $pc;
        let instruction = unsafe { *$code.add(pc) };
        become HANDLERS[opcode(instruction) as usize](
            $vm,
            $ctx,
            $regs,
            $code,
            $consts,
            instruction,
            pc,
        )
    }};
}

const CALL_COST: i64 = 8;
const QUICK_CALL_COST: i64 = 1;
const ITERATION_COST: i64 = 1;

macro_rules! jump {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $pc:expr, $target:expr) => {{
        let target = $target;
        if target <= $pc && spent($vm, ($pc - target) as i64 + 1) {
            return target;
        }
        next!($vm, $ctx, $regs, $code, $consts, target)
    }};
}

macro_rules! next_with {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $following:expr, $pc:expr) => {{
        let instruction: u32 = $following;
        become HANDLERS[opcode(instruction) as usize](
            $vm,
            $ctx,
            $regs,
            $code,
            $consts,
            instruction,
            $pc,
        )
    }};
}

macro_rules! put {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $slot:expr, $value:expr, $next:expr, $following:expr) => {{
        let value = $value;
        let slot = register($regs, $slot);
        if slot.is_scalar() {
            unsafe { std::ptr::write(slot, value) };
            next_with!($vm, $ctx, $regs, $code, $consts, $following, $next)
        }
        $vm.spare.write(value);
        $vm.spare_slot = $slot;
        become put_slow($vm, $ctx, $regs, $code, $consts, 0, $next)
    }};
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $slot:expr, $value:expr, $next:expr) => {{
        let value = $value;
        let slot = register($regs, $slot);
        if slot.is_scalar() {
            unsafe { std::ptr::write(slot, value) };
            next!($vm, $ctx, $regs, $code, $consts, $next)
        }
        $vm.spare.write(value);
        $vm.spare_slot = $slot;
        become put_slow($vm, $ctx, $regs, $code, $consts, 0, $next)
    }};
}

macro_rules! put_from {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $slot:expr, $source:expr, $next:expr, $following:expr) => {{
        let source: &Value = $source;
        if source.copy_scalar_into(register($regs, $slot)) {
            next_with!($vm, $ctx, $regs, $code, $consts, $following, $next)
        }
        let value = source.duplicate();
        put!($vm, $ctx, $regs, $code, $consts, $slot, value, $next)
    }};
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $slot:expr, $source:expr, $next:expr) => {{
        let source: &Value = $source;
        if source.copy_scalar_into(register($regs, $slot)) {
            next!($vm, $ctx, $regs, $code, $consts, $next)
        }
        let value = source.duplicate();
        put!($vm, $ctx, $regs, $code, $consts, $slot, value, $next)
    }};
}

#[inline(never)]
#[cold]
extern "rust-preserve-none" fn put_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    _instruction: u32,
    pc: usize,
) -> usize {
    let value = unsafe { vm.spare.assume_init_read() };
    std::mem::replace(register(regs, vm.spare_slot), value).release();
    next!(vm, ctx, regs, code, consts, pc)
}

#[inline(always)]
fn spent(vm: &mut Vm, cost: i64) -> bool {
    vm.fuel -= cost;
    vm.fuel <= 0
}

pub(crate) fn run(vm: &mut Vm, ctx: &Ctx) -> usize {
    let (pc, pins) = ctx.reload(vm);

    if pc >= pins.length {
        return pc;
    }

    let instruction = unsafe { *pins.code.add(pc) };
    HANDLERS[opcode(instruction) as usize](
        vm,
        ctx,
        pins.regs,
        pins.code,
        pins.consts,
        instruction,
        pc,
    )
}

#[inline(always)]
fn fetch(code: *const u32, pc: usize) -> u32 {
    unsafe { *code.add(pc) }
}

#[inline(always)]
fn register<'a>(regs: *mut Value, index: usize) -> &'a mut Value {
    unsafe { &mut *regs.add(index) }
}

#[inline(always)]
fn constant<'a>(consts: *const Value, index: usize) -> Option<&'a Value> {
    Some(unsafe { &*consts.add(index) })
}

#[inline(always)]
fn hint<'a>(ctx: &Ctx, pc: usize) -> &'a Hint {
    unsafe { proto(ctx).slot_hints.get_unchecked(pc) }
}

#[inline(always)]
fn hash(ctx: &Ctx, index: usize) -> u64 {
    unsafe { *proto(ctx).constant_hashes.get_unchecked(index) }
}

#[inline(always)]
fn proto<'a>(ctx: &Ctx) -> &'a Proto {
    unsafe { &*ctx.proto.get() }
}

#[inline(always)]
fn closure<'a>(ctx: &Ctx) -> &'a Closure {
    unsafe { &*ctx.closure.get() }
}

extern "rust-preserve-none" fn slow(
    _vm: &mut Vm,
    _ctx: &Ctx,
    _regs: *mut Value,
    _code: *const u32,
    _consts: *const Value,
    _instruction: u32,
    pc: usize,
) -> usize {
    pc
}

extern "rust-preserve-none" fn op_move(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let source = register(regs, arg_b(instruction));

    if source.copy_scalar_into(register(regs, arg_a(instruction))) {
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    let value = source.duplicate();
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        value,
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_loadi(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::small(arg_sbx(instruction)).unwrap_or_default(),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_loadf(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Float(arg_sbx(instruction) as f64),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_loadk(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);

    let Some(value) = constant(consts, arg_bx(instruction)) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        value.clone(),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_loadfalse(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Bool(false),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_lfalseskip(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Bool(false),
        pc + 2
    )
}

extern "rust-preserve-none" fn op_loadtrue(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Bool(true),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_loadnil(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    if arg_k(instruction) {
        return pc;
    }

    let a = arg_a(instruction);

    for slot in a..=a + arg_b(instruction) {
        register(regs, slot).store(Value::Nil);
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_getupval(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let cell = unsafe { closure(ctx).upvalues.get_unchecked(arg_b(instruction)) };

    let source: *const Value = match unsafe { cell.try_borrow_unguarded() } {
        Ok(Upvalue::Closed(value)) => value,
        Ok(Upvalue::Open(thread, index)) if *thread == vm.current && *index < vm.stack.len() => unsafe {
            vm.stack.as_ptr().add(*index)
        },
        _ => become op_getupval_slow(vm, ctx, regs, code, consts, instruction, pc),
    };

    put_from!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        unsafe { &*source },
        pc + 1,
        following
    )
}

#[inline(never)]
#[cold]
extern "rust-preserve-none" fn op_getupval_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(cell) = closure(ctx).upvalues.get(arg_b(instruction)) else {
        return pc;
    };

    let value = vm.upvalue_get(cell);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        value,
        pc + 1
    )
}

extern "rust-preserve-none" fn op_gettabup(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let c = arg_c(instruction);

    let (Some(cell), Some(key)) = (
        closure(ctx).upvalues.get(arg_b(instruction)),
        constant(consts, c),
    ) else {
        return pc;
    };

    let table = vm.upvalue_value(cell);

    let Some(value) = vm.field_fast(&table, key, hash(ctx, c), hint(ctx, pc), false) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        value,
        pc + 1,
        following
    )
}

#[inline(always)]
fn same_string(stored: &Value, key: &Value) -> bool {
    stored.same_str(key)
}

extern "rust-preserve-none" fn op_getfield(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let c = arg_c(instruction);

    let (Some(key), Kind::Table(table)) = (
        constant(consts, c),
        (register(regs, arg_b(instruction))).kind(),
    ) else {
        become op_getfield_slow(vm, ctx, regs, code, consts, instruction, pc)
    };

    let Ok(table) = (unsafe { table.try_borrow_unguarded() }) else {
        return pc;
    };

    if let Some((stored, value, _)) = table.entry(hint(ctx, pc).get() as usize)
        && same_string(stored, key)
        && !value.is_nil()
    {
        let value: &Value = unsafe { &*(value as *const Value) };
        put_from!(
            vm,
            ctx,
            regs,
            code,
            consts,
            arg_a(instruction),
            value,
            pc + 1,
            following
        )
    }

    become op_getfield_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(never)]
extern "rust-preserve-none" fn op_getfield_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let c = arg_c(instruction);

    let Some(key) = constant(consts, c) else {
        return pc;
    };

    let object = register(regs, arg_b(instruction));

    let Some(value) = vm.field_fast(object, key, hash(ctx, c), hint(ctx, pc), false) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        value,
        pc + 1
    )
}

#[inline(always)]
fn method_of(vm: &Vm, table: &Table, key: &Value, hash: u64, hint: &Hint) -> Option<*const Value> {
    if let Some((stored, value, _)) = table.entry(hint.get() as usize)
        && same_string(stored, key)
        && !value.is_nil()
    {
        return Some(value);
    }

    if !table.surely_lacks_hash(hash) {
        return None;
    }

    let meta = unsafe { table.meta.as_ref()?.try_borrow_unguarded() }.ok()?;
    let (index_name, index_hash) = &vm.index_key;
    let fallback = meta.find_hashed(index_name, *index_hash)?.table()?;
    let fallback = unsafe { fallback.try_borrow_unguarded() }.ok()?;
    fallback
        .find_hinted(key, hash, hint)
        .map(|value| value as *const Value)
}

extern "rust-preserve-none" fn op_self(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let c = arg_c(instruction);
    let object = register(regs, arg_b(instruction));

    let (Some(key), Kind::Table(table)) = (constant(consts, c), object.kind()) else {
        become op_self_slow(vm, ctx, regs, code, consts, instruction, pc)
    };

    let Ok(table) = (unsafe { table.try_borrow_unguarded() }) else {
        become op_self_slow(vm, ctx, regs, code, consts, instruction, pc)
    };

    let Some(method) = method_of(vm, table, key, hash(ctx, c), hint(ctx, pc)) else {
        become op_self_slow(vm, ctx, regs, code, consts, instruction, pc)
    };

    let method = unsafe { (*method).duplicate() };
    let object = object.duplicate();
    let a = arg_a(instruction);
    register(regs, a + 1).store(object);
    put!(vm, ctx, regs, code, consts, a, method, pc + 1)
}

#[inline(never)]
#[cold]
extern "rust-preserve-none" fn op_self_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let c = arg_c(instruction);

    let Some(key) = constant(consts, c) else {
        return pc;
    };

    let object = register(regs, arg_b(instruction)).clone();
    let found = vm
        .field_fast(&object, key, hash(ctx, c), hint(ctx, pc), true)
        .or_else(|| vm.library_method(&object, key, hash(ctx, c), hint(ctx, pc)));

    let Some(value) = found else {
        return pc;
    };

    let a = arg_a(instruction);
    register(regs, a + 1).store(object);
    put!(vm, ctx, regs, code, consts, a, value, pc + 1)
}

#[inline(always)]
fn array_value(
    regs: *mut Value,
    instruction: u32,
    index: i64,
) -> Option<std::mem::ManuallyDrop<Value>> {
    let table = register(regs, arg_b(instruction)).table()?;
    let table = unsafe { table.try_borrow_unguarded() }.ok()?;
    table.array_present(index)
}

#[inline(always)]
pub(crate) fn scalar_array_read(regs: *mut Value, instruction: u32, index: i64) -> bool {
    let Some(table) = register(regs, arg_b(instruction)).table() else {
        return false;
    };

    let Ok(table) = (unsafe { table.try_borrow_unguarded() }) else {
        return false;
    };

    let Some(value) = table.array_present(index) else {
        return false;
    };

    value.copy_scalar_into(register(regs, arg_a(instruction)))
}

#[inline(never)]
fn int_get(vm: &Vm, regs: *mut Value, instruction: u32, index: i64) -> bool {
    int_get_slowly(vm, regs, instruction, index)
}

#[inline(never)]
fn int_get_slowly(vm: &Vm, regs: *mut Value, instruction: u32, index: i64) -> bool {
    let object = register(regs, arg_b(instruction));

    let Some(value) = vm.int_index_fast(object, index) else {
        return false;
    };

    register(regs, arg_a(instruction)).store(value);
    true
}

extern "rust-preserve-none" fn op_geti(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let index = arg_c(instruction) as i64;

    if scalar_array_read(regs, instruction, index) {
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    if let Some(value) = array_value(regs, instruction, index) {
        put_from!(
            vm,
            ctx,
            regs,
            code,
            consts,
            arg_a(instruction),
            &value,
            pc + 1,
            following
        )
    }

    become op_index_slow(vm, ctx, regs, code, consts, instruction, pc)
}

extern "rust-preserve-none" fn op_gettable(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);

    let Some(index) = register(regs, arg_c(instruction)).int() else {
        return pc;
    };

    if scalar_array_read(regs, instruction, index) {
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    if let Some(value) = array_value(regs, instruction, index) {
        put_from!(
            vm,
            ctx,
            regs,
            code,
            consts,
            arg_a(instruction),
            &value,
            pc + 1,
            following
        )
    }

    become op_index_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(never)]
extern "rust-preserve-none" fn op_index_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let index = if opcode(instruction) == OP_GETI {
        arg_c(instruction) as i64
    } else {
        let Some(index) = register(regs, arg_c(instruction)).int() else {
            return pc;
        };

        index
    };

    if !int_get(vm, regs, instruction, index) {
        return pc;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

#[inline(always)]
fn operand(consts: *const Value, regs: *mut Value, instruction: u32) -> Option<Value> {
    if arg_k(instruction) {
        constant(consts, arg_c(instruction)).cloned()
    } else {
        Some(register(regs, arg_c(instruction)).clone())
    }
}

extern "rust-preserve-none" fn op_setfield(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let b = arg_b(instruction);

    let (Some(key), Kind::Table(table)) = (
        constant(consts, b),
        (register(regs, arg_a(instruction))).kind(),
    ) else {
        become op_setfield_slow(vm, ctx, regs, code, consts, instruction, pc)
    };

    let source = if arg_k(instruction) {
        constant(consts, arg_c(instruction))
    } else {
        Some(&*register(regs, arg_c(instruction)))
    };

    let Some(source) = source else {
        return pc;
    };

    if !source.is_scalar() || source.is_nil() {
        become op_setfield_slow(vm, ctx, regs, code, consts, instruction, pc)
    }

    let Ok(mut table) = table.try_borrow_mut() else {
        return pc;
    };

    if let Some((stored, slot, _)) = table.entry_mut(hint(ctx, pc).get() as usize)
        && same_string(stored, key)
        && slot.is_scalar()
        && !slot.is_nil()
    {
        unsafe { std::ptr::write(slot, std::ptr::read(source)) };
        drop(table);
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    drop(table);
    become op_setfield_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(never)]
extern "rust-preserve-none" fn op_setfield_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let b = arg_b(instruction);

    let (Some(key), Some(value)) = (constant(consts, b), operand(consts, regs, instruction)) else {
        return pc;
    };

    let table = &*register(regs, arg_a(instruction));

    let value = match table.kind() {
        Kind::Table(cell) => match cell.try_borrow_mut() {
            Ok(mut fields) if vm.raw_settable(&fields) => {
                match fields.insert_absent_small(key, hash(ctx, b), value) {
                    Ok(slot) => {
                        hint(ctx, pc).set(slot as u32);
                        drop(fields);
                        next!(vm, ctx, regs, code, consts, pc + 1)
                    }
                    Err(value) => value,
                }
            }
            _ => value,
        },
        _ => value,
    };

    if vm
        .set_field_fast(table, key, hash(ctx, b), hint(ctx, pc), value)
        .is_some()
    {
        return pc;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

#[inline(always)]
fn int_set(vm: &Vm, consts: *const Value, regs: *mut Value, instruction: u32, index: i64) -> bool {
    let Some(table) = register(regs, arg_a(instruction)).table() else {
        return false;
    };

    let Some(value) = operand(consts, regs, instruction) else {
        return false;
    };

    let Ok(mut table) = table.try_borrow_mut() else {
        return false;
    };

    let direct =
        table.array_get(index).is_some_and(|slot| !slot.is_nil()) || vm.raw_settable(&table);

    if !direct {
        return false;
    }

    let value = match table.array_set(index, value) {
        Ok(()) => return true,
        Err(value) => value,
    };

    let _ = table.set(Value::Int(index), value);
    true
}

extern "rust-preserve-none" fn op_seti(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);

    if array_store(consts, regs, instruction, arg_b(instruction) as i64) {
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    become op_store_slow(vm, ctx, regs, code, consts, instruction, pc)
}

extern "rust-preserve-none" fn op_settable(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);

    let Some(index) = register(regs, arg_b(instruction)).int() else {
        return pc;
    };

    if array_store(consts, regs, instruction, index) {
        next_with!(vm, ctx, regs, code, consts, following, pc + 1)
    }

    become op_store_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(always)]
pub(crate) fn array_store(
    consts: *const Value,
    regs: *mut Value,
    instruction: u32,
    index: i64,
) -> bool {
    let Some(table) = register(regs, arg_a(instruction)).table() else {
        return false;
    };

    let value = if arg_k(instruction) {
        match constant(consts, arg_c(instruction)) {
            Some(value) => value,
            None => return false,
        }
    } else {
        &*register(regs, arg_c(instruction))
    };

    if !value.is_scalar() || value.is_nil() {
        return false;
    }

    let Ok(mut table) = table.try_borrow_mut() else {
        return false;
    };

    let plain = match &table.meta {
        None => true,
        Some(meta) => unsafe { meta.try_borrow_unguarded() }
            .is_ok_and(|meta| meta.lacks_flag(crate::table::ABSENT_NEWINDEX)),
    };

    table.array_store_scalar(index, value, plain)
}

#[inline(never)]
extern "rust-preserve-none" fn op_store_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let index = if opcode(instruction) == OP_SETI {
        arg_b(instruction) as i64
    } else {
        let Some(index) = register(regs, arg_b(instruction)).int() else {
            return pc;
        };

        index
    };

    if !int_set(vm, consts, regs, instruction, index) {
        return pc;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_addi(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 2);
    let immediate = arg_sc(instruction);

    let result = match (register(regs, arg_b(instruction))).kind() {
        Kind::Int(int) => match Value::small(int.wrapping_add(immediate)) {
            Some(value) => value,
            None => return pc,
        },
        Kind::Float(float) => Value::Float(float + immediate as f64),
        _ => return pc,
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        result,
        pc + 2,
        following
    )
}

extern "rust-preserve-none" fn op_arith_k<const OPERATOR: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 2);

    let Some(right) = constant(consts, arg_c(instruction)) else {
        return pc;
    };

    let left = register(regs, arg_b(instruction));

    let Some(result) = quick_arith(OPERATOR, left, right) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        result,
        pc + 2,
        following
    )
}

macro_rules! then_loop {
    ($vm:expr, $ctx:expr, $regs:expr, $code:expr, $consts:expr, $instruction:expr, $pc:expr, $result:expr) => {{
        let result = $result;
        let slot = register($regs, arg_a($instruction));
        if !slot.is_scalar() {
            let following = fetch($code, $pc + 2);
            put!(
                $vm,
                $ctx,
                $regs,
                $code,
                $consts,
                arg_a($instruction),
                result,
                $pc + 2,
                following
            )
        }
        unsafe { std::ptr::write(slot, result) };
        become op_forloop(
            $vm,
            $ctx,
            $regs,
            $code,
            $consts,
            fetch($code, $pc + 2),
            $pc + 2,
        )
    }};
}

extern "rust-preserve-none" fn op_arith_loop<const OPERATOR: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let left = register(regs, arg_b(instruction));
    let right = register(regs, arg_c(instruction));

    let Some(result) = quick_arith(OPERATOR, left, right) else {
        return pc;
    };

    then_loop!(vm, ctx, regs, code, consts, instruction, pc, result)
}

extern "rust-preserve-none" fn op_arith_k_loop<const OPERATOR: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(right) = constant(consts, arg_c(instruction)) else {
        return pc;
    };

    let left = register(regs, arg_b(instruction));

    let Some(result) = quick_arith(OPERATOR, left, right) else {
        return pc;
    };

    then_loop!(vm, ctx, regs, code, consts, instruction, pc, result)
}

extern "rust-preserve-none" fn op_addi_loop(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let immediate = arg_sc(instruction);

    let result = match (register(regs, arg_b(instruction))).kind() {
        Kind::Int(int) => match Value::small(int.wrapping_add(immediate)) {
            Some(value) => value,
            None => return pc,
        },
        Kind::Float(float) => Value::Float(float + immediate as f64),
        _ => return pc,
    };

    then_loop!(vm, ctx, regs, code, consts, instruction, pc, result)
}

extern "rust-preserve-none" fn op_gettable_add_loop(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(index) = register(regs, arg_c(instruction)).int() else {
        return pc;
    };

    if !scalar_array_read(regs, instruction, index) {
        become op_gettable(vm, ctx, regs, code, consts, instruction, pc)
    }

    become op_arith_loop::<{ arith::ADD }>(vm, ctx, regs, code, consts, fetch(code, pc + 1), pc + 1)
}

extern "rust-preserve-none" fn op_arith<const OPERATOR: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 2);
    let left = register(regs, arg_b(instruction));
    let right = register(regs, arg_c(instruction));

    let Some(result) = quick_arith(OPERATOR, left, right) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        result,
        pc + 2,
        following
    )
}

extern "rust-preserve-none" fn op_jmp(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let jump = arg_sj(instruction);

    if jump < 0 && vm.jit {
        crate::jit::note_back_edge(proto(ctx), &jit_frame(vm, ctx, regs, consts));
    }

    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        (pc as i64 + 1 + jump) as usize
    )
}

#[inline(always)]
fn jit_frame<'a>(
    vm: &'a Vm,
    ctx: &'a Ctx,
    regs: *mut Value,
    consts: *const Value,
) -> crate::jit::Frame<'a> {
    crate::jit::Frame {
        regs,
        consts,
        upvalues: unsafe { &(*ctx.closure.get()).upvalues },
        intrinsics: &vm.intrinsics,
        room: vm.stack.len() - ctx.base.get(),
    }
}

#[inline(always)]
fn branch(vm: &Vm, ctx: &Ctx, regs: *mut Value, code: *const u32, skip: bool, pc: usize) -> usize {
    if skip {
        return pc + 2;
    }

    let jump = arg_sj(unsafe { *code.add(pc + 1) });

    if jump < 0 && vm.jit {
        crate::jit::note_back_edge(proto(ctx), &jit_frame(vm, ctx, regs, std::ptr::null()));
    }

    (pc as i64 + 2 + jump) as usize
}

#[inline(always)]
fn quick_equal(left: &Value, right: &Value) -> Option<bool> {
    match (left.kind(), right.kind()) {
        (Kind::Int(left), Kind::Int(right)) => Some(left == right),
        (Kind::Nil, Kind::Nil) => Some(true),
        (Kind::Bool(left), Kind::Bool(right)) => Some(left == right),
        (Kind::Str(left), Kind::Str(right)) if Str::ptr_eq(&left, &right) => Some(true),
        (Kind::Str(left), Kind::Str(right)) if left.len() != right.len() => Some(false),
        (Kind::Int(int), Kind::Float(float)) | (Kind::Float(float), Kind::Int(int)) => {
            Some(crate::value::float_equals_int(float, int))
        }
        (Kind::Nil | Kind::Bool(_) | Kind::Int(_), _) | (_, Kind::Nil | Kind::Bool(_)) => {
            Some(false)
        }
        _ => None,
    }
}

extern "rust-preserve-none" fn op_eq(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let left = register(regs, arg_a(instruction));
    let right = register(regs, arg_b(instruction));

    if let Some(equal) = quick_equal(left, right) {
        jump!(
            vm,
            ctx,
            regs,
            code,
            consts,
            pc,
            branch(vm, ctx, regs, code, equal != arg_k(instruction), pc)
        )
    }

    become op_eq_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(never)]
extern "rust-preserve-none" fn op_eq_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let left = register(regs, arg_a(instruction));
    let right = register(regs, arg_b(instruction));

    let equal = match (left.kind(), right.kind()) {
        (Kind::Table(_) | Kind::Userdata(_), _) if !left.raw_equals(right) => return pc,
        _ => left.raw_equals(right),
    };

    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        branch(vm, ctx, regs, code, equal != arg_k(instruction), pc)
    )
}

extern "rust-preserve-none" fn op_compare<const OPCODE: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let left = register(regs, arg_a(instruction));
    let right = register(regs, arg_b(instruction));

    let Some(ordering) = number_order(left, right) else {
        return pc;
    };

    let result = if OPCODE == OP_LT {
        ordering.is_lt()
    } else {
        ordering.is_le()
    };

    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        branch(vm, ctx, regs, code, result != arg_k(instruction), pc)
    )
}

extern "rust-preserve-none" fn op_eqk(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(right) = constant(consts, arg_b(instruction)) else {
        return pc;
    };

    let left = register(regs, arg_a(instruction));

    if let Some(equal) = quick_equal(left, right) {
        jump!(
            vm,
            ctx,
            regs,
            code,
            consts,
            pc,
            branch(vm, ctx, regs, code, equal != arg_k(instruction), pc)
        )
    }

    become op_eqk_slow(vm, ctx, regs, code, consts, instruction, pc)
}

#[inline(never)]
extern "rust-preserve-none" fn op_eqk_slow(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(right) = constant(consts, arg_b(instruction)) else {
        return pc;
    };

    let equal = register(regs, arg_a(instruction)).raw_equals(right);
    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        branch(vm, ctx, regs, code, equal != arg_k(instruction), pc)
    )
}

extern "rust-preserve-none" fn op_compare_immediate<const OPCODE: u32>(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let Some(left) = register(regs, arg_a(instruction)).int() else {
        return pc;
    };

    let right = arg_sb(instruction);

    let result = match OPCODE {
        OP_EQI => left == right,
        OP_LTI => left < right,
        OP_LEI => left <= right,
        OP_GTI => left > right,
        _ => left >= right,
    };

    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        branch(vm, ctx, regs, code, result != arg_k(instruction), pc)
    )
}

extern "rust-preserve-none" fn op_test(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let truthy = register(regs, arg_a(instruction)).truthy();
    jump!(
        vm,
        ctx,
        regs,
        code,
        consts,
        pc,
        branch(vm, ctx, regs, code, truthy != arg_k(instruction), pc)
    )
}

extern "rust-preserve-none" fn op_testset(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let value = register(regs, arg_b(instruction));

    if value.truthy() == arg_k(instruction) {
        let value = value.clone();
        put!(
            vm,
            ctx,
            regs,
            code,
            consts,
            arg_a(instruction),
            value,
            pc + 1
        )
    }

    next!(vm, ctx, regs, code, consts, pc + 2)
}

extern "rust-preserve-none" fn op_not(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);
    let falsy = !register(regs, arg_b(instruction)).truthy();
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Bool(falsy),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_forloop(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);
    let target = pc + 1 - arg_bx(instruction);
    let following = fetch(code, target);
    let counter = register(regs, a);

    if let Some((count, step, index)) =
        Value::small_triple(counter, register(regs, a + 1), register(regs, a + 2))
    {
        if count == 0 {
            next!(vm, ctx, regs, code, consts, pc + 1)
        }

        let advanced = index + step;

        if Value::fits_inline(advanced) && Value::fits_inline(count - 1) {
            unsafe {
                counter.set_small_int(count - 1);
                register(regs, a + 2).set_small_int(advanced);
            }

            if spent(vm, (pc - target) as i64 + 1) {
                return target;
            }

            next_with!(vm, ctx, regs, code, consts, following, target)
        }
    }

    pc
}

extern "rust-preserve-none" fn op_forloop_jit(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);
    let target = pc + 1 - arg_bx(instruction);
    let counter = register(regs, a);

    let Some((count, step, index)) =
        Value::small_triple(counter, register(regs, a + 1), register(regs, a + 2))
    else {
        return pc;
    };

    if count == 0 {
        next!(vm, ctx, regs, code, consts, pc + 1)
    }

    let advanced = index + step;

    if !Value::fits_inline(advanced) {
        return pc;
    }

    unsafe {
        counter.set_small_int(count - 1);
        register(regs, a + 2).set_small_int(advanced);
    }

    let resumed = vm
        .jit
        .then(|| crate::jit::resume_loop(proto(ctx), &jit_frame(vm, ctx, regs, consts), target - 1))
        .flatten();
    jump!(vm, ctx, regs, code, consts, pc, resumed.unwrap_or(target))
}

extern "rust-preserve-none" fn op_call(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);
    let b = arg_b(instruction);

    if b == 0 {
        return pc;
    }

    let slot = register(regs, a);

    if !slot.is_lua() {
        become op_call_quick(vm, ctx, regs, code, consts, instruction, pc)
    }

    let callee = unsafe { std::ptr::replace(slot, Value::Nil).into_lua_unchecked() };
    let wanted = arg_c(instruction) as i32 - 1;
    let target = std::rc::Rc::as_ptr(&callee);
    let base = ctx.base.get() + a + 1;

    if let Err(callee) = vm.enter_lua(callee, base - 1, b - 1, wanted, pc + 1) {
        unsafe { std::ptr::write(register(regs, a), Value::Lua(callee)) };
        return pc;
    }

    ctx.switched.set(true);
    let Pins {
        regs, code, consts, ..
    } = ctx.enter(vm, target, base);

    if spent(vm, CALL_COST) {
        return 0;
    }

    next!(vm, ctx, regs, code, consts, 0)
}

extern "rust-preserve-none" fn op_call_quick(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    _code: *const u32,
    _consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);
    let first = ctx.base.get() + a + 1;
    let wanted = arg_c(instruction) as i32 - 1;
    let count = arg_b(instruction) - 1;
    let function = register(regs, a);

    if !vm.call_quickly(function, first, count, wanted)
        && !vm.call_native_quickly(&function.duplicate(), first, count, wanted, pc)
    {
        return pc;
    }

    let Pins {
        regs, code, consts, ..
    } = ctx.enter(vm, ctx.closure.get(), ctx.base.get());

    if spent(vm, QUICK_CALL_COST) {
        return pc + 1;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_jit_enter(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    _instruction: u32,
    pc: usize,
) -> usize {
    let proto = proto(ctx);
    let exit = vm
        .jit
        .then(|| crate::jit::enter_function(proto, &jit_frame(vm, ctx, regs, consts), pc))
        .flatten()
        .unwrap_or(pc);
    next_with!(
        vm,
        ctx,
        regs,
        code,
        consts,
        crate::jit::resume_word(proto, exit),
        exit
    )
}

extern "rust-preserve-none" fn op_move_call(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let function = arg_a(instruction);
    let source = arg_b(instruction);

    let Some(callee) = register(regs, source).lua() else {
        become op_move(vm, ctx, regs, code, consts, instruction, pc)
    };

    let target = std::rc::Rc::as_ptr(&callee);

    if !register(regs, function).is_scalar() {
        become op_move(vm, ctx, regs, code, consts, instruction, pc)
    }

    let mut arguments = 0;
    let mut next = fetch(code, pc + 1);

    while opcode(next) == OP_MOVE {
        let slot = register(regs, function + 1 + arguments);
        let value = register(regs, arg_b(next));

        if !value.copy_scalar_into(slot) {
            if !slot.is_scalar() {
                return pc;
            }

            unsafe { std::ptr::write(slot, value.duplicate()) };
        }

        arguments += 1;
        next = fetch(code, pc + 1 + arguments);
    }

    let call = pc + 1 + arguments;
    let wanted = arg_c(next) as i32 - 1;
    let base = ctx.base.get() + function + 1;

    let callee = unsafe {
        std::rc::Rc::increment_strong_count(target);
        std::rc::Rc::from_raw(target)
    };

    if vm
        .enter_lua(callee, base - 1, arguments, wanted, call + 1)
        .is_err()
    {
        return pc;
    }

    ctx.switched.set(true);
    let Pins {
        regs, code, consts, ..
    } = ctx.enter(vm, target, base);

    if spent(vm, CALL_COST) {
        return 0;
    }

    next!(vm, ctx, regs, code, consts, 0)
}

extern "rust-preserve-none" fn op_return_quick<const HAS_VALUE: bool>(
    vm: &mut Vm,
    ctx: &Ctx,
    _regs: *mut Value,
    _code: *const u32,
    _consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let at = ctx.base.get() + arg_a(instruction);

    if !vm.return_quickly(ctx.stop, at, HAS_VALUE) {
        return pc;
    }

    ctx.switched.set(true);
    let (
        start,
        Pins {
            regs,
            code,
            consts,
            length,
        },
    ) = ctx.reload(vm);

    if start >= length {
        return start;
    }

    next!(vm, ctx, regs, code, consts, start)
}

extern "rust-preserve-none" fn op_concat(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let at = ctx.base.get() + arg_a(instruction);

    if !vm.concat_quickly(at, arg_b(instruction)) {
        return pc;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_tforcall(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);
    let slot = register(regs, a);
    let wanted = arg_c(instruction) as i32;

    if slot.is_lua() {
        become op_tforcall_lua(vm, ctx, regs, code, consts, instruction, pc)
    }

    if !vm.iterate_quickly(ctx.base.get() + a, wanted) {
        return pc;
    }

    let Pins {
        regs, code, consts, ..
    } = ctx.enter(vm, ctx.closure.get(), ctx.base.get());

    if spent(vm, QUICK_CALL_COST) {
        return pc + 1;
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_tforcall_lua(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    _code: *const u32,
    _consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);

    let Some(callee) = register(regs, a).lua() else {
        return pc;
    };

    let callee = (*callee).clone();
    let target = std::rc::Rc::as_ptr(&callee);
    let state = register(regs, a + 1).duplicate();
    let control = std::mem::take(register(regs, a + 3));
    register(regs, a + 4).store(state);
    register(regs, a + 5).store(control);
    let base = ctx.base.get() + a + 4;

    if vm
        .enter_lua(callee, base - 1, 2, arg_c(instruction) as i32, pc + 1)
        .is_err()
    {
        let control = register(regs, a + 5).duplicate();
        register(regs, a + 3).store(control);
        return pc;
    }

    ctx.switched.set(true);
    let Pins {
        regs, code, consts, ..
    } = ctx.enter(vm, target, base);

    if spent(vm, QUICK_CALL_COST) {
        return 0;
    }

    next!(vm, ctx, regs, code, consts, 0)
}

extern "rust-preserve-none" fn op_tforloop(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let target = if register(regs, arg_a(instruction) + 3).is_nil() {
        pc + 1
    } else {
        pc + 1 - arg_bx(instruction)
    };

    if spent(vm, ITERATION_COST) {
        return target;
    }

    next!(vm, ctx, regs, code, consts, target)
}

extern "rust-preserve-none" fn op_len(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let following = fetch(code, pc + 1);

    let Some(size) = vm.length_fast(register(regs, arg_b(instruction))) else {
        return pc;
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::small(size).unwrap_or_default(),
        pc + 1,
        following
    )
}

extern "rust-preserve-none" fn op_append(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let store = fetch(code, pc + APPEND_LENGTH - 1);

    let place = vm
        .length_fast(register(regs, arg_b(instruction)))
        .map(|size| size + 1)
        .filter(|&place| {
            array_store(consts, regs, store, place) || int_set(vm, consts, regs, store, place)
        });

    let Some(place) = place else {
        become op_len(vm, ctx, regs, code, consts, instruction, pc);
    };

    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::small(place).unwrap_or_default(),
        pc + APPEND_LENGTH
    )
}

extern "rust-preserve-none" fn op_forprep(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let a = arg_a(instruction);

    let (Some(init), Some(limit), Some(step)) = (
        register(regs, a).int(),
        register(regs, a + 1).int(),
        register(regs, a + 2).int(),
    ) else {
        return pc;
    };

    if step == 0 {
        return pc;
    }

    if if step > 0 { init > limit } else { init < limit } {
        next!(vm, ctx, regs, code, consts, pc + arg_bx(instruction) + 2)
    }

    let count = if step > 0 {
        let span = (limit as u64).wrapping_sub(init as u64);
        if step != 1 { span / step as u64 } else { span }
    } else {
        let span = (init as u64).wrapping_sub(limit as u64);
        span / ((-(step + 1)) as u64 + 1)
    };

    let trips = count;

    let (Some(count), Some(step), Some(init)) = (
        Value::small(count as i64),
        Value::small(step),
        Value::small(init),
    ) else {
        return pc;
    };

    *register(regs, a) = count;
    *register(regs, a + 1) = step;
    *register(regs, a + 2) = init;

    if crate::jit::AVAILABLE
        && vm.jit
        && trips >= crate::jit::HOT_TRIPS
        && let Some(exit) = crate::jit::run_loop(proto(ctx), &jit_frame(vm, ctx, regs, consts), pc)
    {
        next!(vm, ctx, regs, code, consts, exit)
    }

    next!(vm, ctx, regs, code, consts, pc + 1)
}

extern "rust-preserve-none" fn op_newtable(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    if vm.heap.due || arg_k(instruction) {
        return pc;
    }

    let hash = match arg_vb(instruction) {
        0 => 0,
        size => 1 << (size - 1),
    };

    let table = vm.fresh_table(arg_vc(instruction), hash);
    put!(
        vm,
        ctx,
        regs,
        code,
        consts,
        arg_a(instruction),
        Value::Table(table),
        pc + 2
    )
}

extern "rust-preserve-none" fn op_setlist(
    vm: &mut Vm,
    ctx: &Ctx,
    regs: *mut Value,
    code: *const u32,
    consts: *const Value,
    instruction: u32,
    pc: usize,
) -> usize {
    let count = arg_vb(instruction);

    if count == 0 || arg_k(instruction) {
        return pc;
    }

    let a = arg_a(instruction);

    let Some(table) = register(regs, a).table() else {
        return pc;
    };

    let Ok(mut table) = table.try_borrow_mut() else {
        return pc;
    };

    let last = arg_vc(instruction);
    table.set_list(
        last,
        (1..=count).map(|index| register(regs, a + index).duplicate()),
    );
    drop(table);
    next!(vm, ctx, regs, code, consts, pc + 1)
}

static HANDLERS: [Handler; 128] = {
    let mut table = [slow as Handler; 128];
    table[OP_MOVE as usize] = op_move;
    table[OP_LOADI as usize] = op_loadi;
    table[OP_LOADF as usize] = op_loadf;
    table[OP_LOADK as usize] = op_loadk;
    table[OP_LOADFALSE as usize] = op_loadfalse;
    table[OP_LFALSESKIP as usize] = op_lfalseskip;
    table[OP_LOADTRUE as usize] = op_loadtrue;
    table[OP_LOADNIL as usize] = op_loadnil;
    table[OP_GETUPVAL as usize] = op_getupval;
    table[OP_GETTABUP as usize] = op_gettabup;
    table[OP_GETTABLE as usize] = op_gettable;
    table[OP_GETI as usize] = op_geti;
    table[OP_GETFIELD as usize] = op_getfield;
    table[OP_SETTABLE as usize] = op_settable;
    table[OP_SETI as usize] = op_seti;
    table[OP_SETFIELD as usize] = op_setfield;
    table[OP_SELF as usize] = op_self;
    table[OP_CONCAT as usize] = op_concat;
    table[OP_TFORCALL as usize] = op_tforcall;
    table[OP_TFORLOOP as usize] = op_tforloop;
    table[OP_ADDI as usize] = op_addi;
    table[OP_ADDK as usize] = op_arith_k::<{ arith::ADD }>;
    table[OP_SUBK as usize] = op_arith_k::<{ arith::SUB }>;
    table[OP_MULK as usize] = op_arith_k::<{ arith::MUL }>;
    table[OP_MODK as usize] = op_arith_k::<{ arith::MOD }>;
    table[OP_DIVK as usize] = op_arith_k::<{ arith::DIV }>;
    table[OP_ADD as usize] = op_arith::<{ arith::ADD }>;
    table[OP_SUB as usize] = op_arith::<{ arith::SUB }>;
    table[OP_MUL as usize] = op_arith::<{ arith::MUL }>;
    table[OP_MOD as usize] = op_arith::<{ arith::MOD }>;
    table[OP_DIV as usize] = op_arith::<{ arith::DIV }>;
    table[OP_NOT as usize] = op_not;
    table[OP_JMP as usize] = op_jmp;
    table[OP_EQ as usize] = op_eq;
    table[OP_LT as usize] = op_compare::<OP_LT>;
    table[OP_LE as usize] = op_compare::<OP_LE>;
    table[OP_EQK as usize] = op_eqk;
    table[OP_EQI as usize] = op_compare_immediate::<OP_EQI>;
    table[OP_LTI as usize] = op_compare_immediate::<OP_LTI>;
    table[OP_LEI as usize] = op_compare_immediate::<OP_LEI>;
    table[OP_GTI as usize] = op_compare_immediate::<OP_GTI>;
    table[OP_GEI as usize] = op_compare_immediate::<OP_GEI>;
    table[OP_TEST as usize] = op_test;
    table[OP_TESTSET as usize] = op_testset;
    table[OP_FORLOOP as usize] = op_forloop;
    table[OP_FORPREP as usize] = op_forprep;
    table[OP_NEWTABLE as usize] = op_newtable;
    table[OP_SETLIST as usize] = op_setlist;
    table[OP_CALL as usize] = op_call;
    table[OP_MOVE_CALL as usize] = op_move_call;
    table[OP_FORLOOP_JIT as usize] = op_forloop_jit;
    table[OP_JIT_ENTER as usize] = op_jit_enter;
    table[OP_LEN as usize] = op_len;
    table[OP_APPEND as usize] = op_append;
    table[OP_ADD_LOOP as usize] = op_arith_loop::<{ arith::ADD }>;
    table[OP_SUB_LOOP as usize] = op_arith_loop::<{ arith::SUB }>;
    table[OP_MUL_LOOP as usize] = op_arith_loop::<{ arith::MUL }>;
    table[OP_ADDK_LOOP as usize] = op_arith_k_loop::<{ arith::ADD }>;
    table[OP_MULK_LOOP as usize] = op_arith_k_loop::<{ arith::MUL }>;
    table[OP_ADDI_LOOP as usize] = op_addi_loop;
    table[OP_GETTABLE_ADD_LOOP as usize] = op_gettable_add_loop;
    table[OP_RETURN0 as usize] = op_return_quick::<false>;
    table[OP_RETURN1 as usize] = op_return_quick::<true>;
    table
};

use crate::fast::{array_store, scalar_array_read};
use crate::op::{OP_SETI, arg_a, arg_b, arg_c, arg_k, opcode};
use crate::value::Value;

pub(super) type Helper = unsafe extern "C" fn(*mut Value, *const Value, u32) -> u32;

fn register_int(regs: *mut Value, index: usize) -> Option<i64> {
    unsafe { &*regs.add(index) }.int()
}

pub(super) unsafe extern "C" fn get_table(
    regs: *mut Value,
    _: *const Value,
    instruction: u32,
) -> u32 {
    register_int(regs, arg_c(instruction))
        .is_some_and(|index| scalar_array_read(regs, instruction, index))
        .into()
}

pub(super) unsafe extern "C" fn get_index(
    regs: *mut Value,
    _: *const Value,
    instruction: u32,
) -> u32 {
    scalar_array_read(regs, instruction, arg_c(instruction) as i64).into()
}

pub(super) unsafe extern "C" fn set_table(
    regs: *mut Value,
    consts: *const Value,
    instruction: u32,
) -> u32 {
    register_int(regs, arg_b(instruction))
        .is_some_and(|index| array_store(consts, regs, instruction, index))
        .into()
}

pub(super) unsafe extern "C" fn append_growing(
    regs: *mut Value,
    consts: *const Value,
    instruction: u32,
) -> u32 {
    let index = if opcode(instruction) == OP_SETI {
        Some(arg_b(instruction) as i64)
    } else {
        register_int(regs, arg_b(instruction))
    };
    let Some(index) = index else {
        return 0;
    };
    let source = if arg_k(instruction) {
        unsafe { &*consts.add(arg_c(instruction)) }
    } else {
        unsafe { &*regs.add(arg_c(instruction)) }
    };
    if !source.is_scalar() || source.is_nil() {
        return 0;
    }
    let Some(table) = unsafe { &*regs.add(arg_a(instruction)) }.table() else {
        return 0;
    };
    let Ok(mut table) = table.try_borrow_mut() else {
        return 0;
    };
    let value = unsafe { Value::from_bits(source.bits()) };
    table.array_set(index, value).is_ok().into()
}

pub(super) unsafe extern "C" fn set_index(
    regs: *mut Value,
    consts: *const Value,
    instruction: u32,
) -> u32 {
    array_store(consts, regs, instruction, arg_b(instruction) as i64).into()
}

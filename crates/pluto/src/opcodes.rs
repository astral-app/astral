pub const OP_MOVE: u32 = 0;
pub const OP_LOADI: u32 = 1;
pub const OP_LOADF: u32 = 2;
pub const OP_LOADK: u32 = 3;
pub const OP_LOADKX: u32 = 4;
pub const OP_LOADFALSE: u32 = 5;
pub const OP_LFALSESKIP: u32 = 6;
pub const OP_LOADTRUE: u32 = 7;
pub const OP_LOADNIL: u32 = 8;
pub const OP_GETUPVAL: u32 = 9;
pub const OP_SETUPVAL: u32 = 10;
pub const OP_GETTABUP: u32 = 11;
pub const OP_GETTABLE: u32 = 12;
pub const OP_GETI: u32 = 13;
pub const OP_GETFIELD: u32 = 14;
pub const OP_SETTABUP: u32 = 15;
pub const OP_SETTABLE: u32 = 16;
pub const OP_SETI: u32 = 17;
pub const OP_SETFIELD: u32 = 18;
pub const OP_NEWTABLE: u32 = 19;
pub const OP_SELF: u32 = 20;
pub const OP_ADDI: u32 = 21;
pub const OP_ADDK: u32 = 22;
pub const OP_SHLI: u32 = 32;
pub const OP_SHRI: u32 = 33;
pub const OP_ADD: u32 = 34;
pub const OP_MMBIN: u32 = 46;
pub const OP_MMBINI: u32 = 47;
pub const OP_MMBINK: u32 = 48;
pub const OP_UNM: u32 = 49;
pub const OP_BNOT: u32 = 50;
pub const OP_NOT: u32 = 51;
pub const OP_LEN: u32 = 52;
pub const OP_CONCAT: u32 = 53;
pub const OP_CLOSE: u32 = 54;
pub const OP_TBC: u32 = 55;
pub const OP_JMP: u32 = 56;
pub const OP_EQ: u32 = 57;
pub const OP_LT: u32 = 58;
pub const OP_EQK: u32 = 60;
pub const OP_EQI: u32 = 61;
pub const OP_LTI: u32 = 62;
pub const OP_GTI: u32 = 64;
pub const OP_TEST: u32 = 66;
pub const OP_TESTSET: u32 = 67;
pub const OP_CALL: u32 = 68;
pub const OP_TAILCALL: u32 = 69;
pub const OP_RETURN: u32 = 70;
pub const OP_RETURN0: u32 = 71;
pub const OP_RETURN1: u32 = 72;
pub const OP_FORLOOP: u32 = 73;
pub const OP_FORPREP: u32 = 74;
pub const OP_TFORPREP: u32 = 75;
pub const OP_TFORCALL: u32 = 76;
pub const OP_TFORLOOP: u32 = 77;
pub const OP_SETLIST: u32 = 78;
pub const OP_CLOSURE: u32 = 79;
pub const OP_VARARG: u32 = 80;
pub const OP_GETVARG: u32 = 81;
pub const OP_ERRNNIL: u32 = 82;
pub const OP_VARARGPREP: u32 = 83;
pub const OP_EXTRAARG: u32 = 84;
pub const OP_IN: u32 = 85;
pub const OP_DEFER: u32 = 86;
pub const OP_TRYCALL: u32 = 87;
pub const OP_TRYTEST: u32 = 88;
pub const OP_ISRECORD: u32 = 89;

pub const SIZE_OP: u32 = 7;
pub const POS_A: u32 = 7;
pub const POS_K: u32 = 15;
pub const POS_B: u32 = 16;
pub const POS_C: u32 = 24;
pub const POS_VB: u32 = 16;
pub const POS_VC: u32 = 22;
pub const POS_BX: u32 = 15;
pub const POS_AX: u32 = 7;

pub const MAXARG_A: i32 = 255;
pub const MAXARG_B: i32 = 255;
pub const MAXARG_C: i32 = 255;
pub const MAXARG_VC: i32 = 1023;
pub const MAXARG_BX: i32 = (1 << 17) - 1;
pub const MAXARG_SJ: i32 = (1 << 25) - 1;
pub const OFFSET_SBX: i32 = MAXARG_BX >> 1;
pub const OFFSET_SJ: i32 = MAXARG_SJ >> 1;
pub const OFFSET_SC: i32 = MAXARG_C >> 1;
pub const MAX_FSTACK: i32 = MAXARG_A;
pub const NO_REG: i32 = MAX_FSTACK;
pub const MAXINDEXRK: i32 = MAXARG_B;
pub const NO_JUMP: i32 = -1;
pub const LUA_MULTRET: i32 = -1;

fn mask(size: u32) -> u32 {
    (1u32 << size) - 1
}

fn get(instruction: u32, position: u32, size: u32) -> i32 {
    ((instruction >> position) & mask(size)) as i32
}

fn set(instruction: &mut u32, value: i32, position: u32, size: u32) {
    *instruction = (*instruction & !(mask(size) << position))
        | (((value as u32) << position) & (mask(size) << position));
}

pub fn opcode(instruction: u32) -> u32 {
    instruction & mask(SIZE_OP)
}

pub fn set_opcode(instruction: &mut u32, op: u32) {
    set(instruction, op as i32, 0, SIZE_OP);
}

pub fn arg_a(instruction: u32) -> i32 {
    get(instruction, POS_A, 8)
}

pub fn set_a(instruction: &mut u32, value: i32) {
    set(instruction, value, POS_A, 8);
}

pub fn arg_b(instruction: u32) -> i32 {
    get(instruction, POS_B, 8)
}

pub fn set_b(instruction: &mut u32, value: i32) {
    set(instruction, value, POS_B, 8);
}

pub fn set_c(instruction: &mut u32, value: i32) {
    set(instruction, value, POS_C, 8);
}

pub fn arg_k(instruction: u32) -> i32 {
    get(instruction, POS_K, 1)
}

pub fn set_k(instruction: &mut u32, value: i32) {
    set(instruction, value, POS_K, 1);
}

pub fn set_bx(instruction: &mut u32, value: i32) {
    set(instruction, value, POS_BX, 17);
}

pub fn arg_sj(instruction: u32) -> i32 {
    get(instruction, POS_AX, 25) - OFFSET_SJ
}

pub fn set_sj(instruction: &mut u32, value: i32) {
    set(instruction, value + OFFSET_SJ, POS_AX, 25);
}

pub fn create_abc_k(op: u32, a: i32, b: i32, c: i32, k: i32) -> u32 {
    op | ((a as u32) << POS_A)
        | ((b as u32) << POS_B)
        | ((c as u32) << POS_C)
        | ((k as u32) << POS_K)
}

pub fn create_vabc_k(op: u32, a: i32, b: i32, c: i32, k: i32) -> u32 {
    op | ((a as u32) << POS_A)
        | ((b as u32) << POS_VB)
        | ((c as u32) << POS_VC)
        | ((k as u32) << POS_K)
}

pub fn create_abx(op: u32, a: i32, bx: i32) -> u32 {
    op | ((a as u32) << POS_A) | ((bx as u32) << POS_BX)
}

pub fn create_ax(op: u32, ax: i32) -> u32 {
    op | ((ax as u32) << POS_AX)
}

pub fn create_sj(op: u32, j: i32, k: i32) -> u32 {
    op | ((j as u32) << POS_AX) | ((k as u32) << POS_K)
}

pub fn is_test_mode(op: u32) -> bool {
    (OP_EQ..=OP_TESTSET).contains(&op)
}

pub fn int_to_sc(value: i32) -> i32 {
    value + OFFSET_SC
}

pub fn fits_c(value: i64) -> bool {
    (value as u64).wrapping_add(OFFSET_SC as u64) <= MAXARG_C as u64
}

pub fn fits_bx(value: i64) -> bool {
    -(OFFSET_SBX as i64) <= value && value <= (MAXARG_BX - OFFSET_SBX) as i64
}

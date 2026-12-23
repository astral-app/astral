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
pub const OP_SUBK: u32 = 23;
pub const OP_MULK: u32 = 24;
pub const OP_MODK: u32 = 25;
pub const OP_POWK: u32 = 26;
pub const OP_DIVK: u32 = 27;
pub const OP_IDIVK: u32 = 28;
pub const OP_BANDK: u32 = 29;
pub const OP_BORK: u32 = 30;
pub const OP_BXORK: u32 = 31;
pub const OP_SHLI: u32 = 32;
pub const OP_SHRI: u32 = 33;
pub const OP_ADD: u32 = 34;
pub const OP_SUB: u32 = 35;
pub const OP_MUL: u32 = 36;
pub const OP_MOD: u32 = 37;
pub const OP_POW: u32 = 38;
pub const OP_DIV: u32 = 39;
pub const OP_IDIV: u32 = 40;
pub const OP_BAND: u32 = 41;
pub const OP_BOR: u32 = 42;
pub const OP_BXOR: u32 = 43;
pub const OP_SHL: u32 = 44;
pub const OP_SHR: u32 = 45;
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
pub const OP_LE: u32 = 59;
pub const OP_EQK: u32 = 60;
pub const OP_EQI: u32 = 61;
pub const OP_LTI: u32 = 62;
pub const OP_LEI: u32 = 63;
pub const OP_GTI: u32 = 64;
pub const OP_GEI: u32 = 65;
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

pub const MAXARG_VC: usize = (1 << 10) - 1;
const OFFSET_SBX: i64 = ((1 << 17) - 1) >> 1;
const OFFSET_SJ: i64 = ((1 << 25) - 1) >> 1;
const OFFSET_SC: i64 = 127;

#[inline]
pub fn opcode(instruction: u32) -> u32 {
    instruction & 0x7f
}

#[inline]
pub fn arg_a(instruction: u32) -> usize {
    ((instruction >> 7) & 0xff) as usize
}

#[inline]
pub fn arg_k(instruction: u32) -> bool {
    (instruction >> 15) & 1 != 0
}

#[inline]
pub fn arg_b(instruction: u32) -> usize {
    ((instruction >> 16) & 0xff) as usize
}

#[inline]
pub fn arg_c(instruction: u32) -> usize {
    ((instruction >> 24) & 0xff) as usize
}

#[inline]
pub fn arg_sb(instruction: u32) -> i64 {
    arg_b(instruction) as i64 - OFFSET_SC
}

#[inline]
pub fn arg_sc(instruction: u32) -> i64 {
    arg_c(instruction) as i64 - OFFSET_SC
}

#[inline]
pub fn arg_vb(instruction: u32) -> usize {
    ((instruction >> 16) & 0x3f) as usize
}

#[inline]
pub fn arg_vc(instruction: u32) -> usize {
    ((instruction >> 22) & 0x3ff) as usize
}

#[inline]
pub fn arg_bx(instruction: u32) -> usize {
    (instruction >> 15) as usize
}

#[inline]
pub fn arg_sbx(instruction: u32) -> i64 {
    arg_bx(instruction) as i64 - OFFSET_SBX
}

#[inline]
pub fn arg_ax(instruction: u32) -> usize {
    (instruction >> 7) as usize
}

#[inline]
pub fn arg_sj(instruction: u32) -> i64 {
    (instruction >> 7) as i64 - OFFSET_SJ
}

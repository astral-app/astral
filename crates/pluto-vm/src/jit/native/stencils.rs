#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hole {
    Left,
    Right,
    Dest,
    SlotA,
    SlotA1,
    SlotA2,
    Exit,
    After,
    Skip,
    Next,
    Jump,
    Epilogue,
    PcLow,
    PcHigh,
    WordLow,
    WordHigh,
    Address(u8),
    Cache,
    MirrorDest,
    MirrorA,
    MirrorA2,
    Reload,
    Key,
    TableFlag,
    TableMeta,
    TableAbsent,
    ArrayLength,
    ArrayPointer,
    ArrayCapacity,
    EntriesLength,
}

pub(super) struct Stencil {
    pub start: unsafe extern "C" fn(),
    pub tags: &'static [Option<Hole>],
}

impl Stencil {
    pub(super) fn words(&self) -> &'static [u32] {
        unsafe { std::slice::from_raw_parts(self.start as *const u32, self.tags.len()) }
    }

    pub(super) fn holes(&self) -> impl Iterator<Item = (usize, Hole)> + '_ {
        self.tags
            .iter()
            .enumerate()
            .filter_map(|(index, tag)| tag.map(|hole| (index, hole)))
    }

    pub(super) fn ends_with_next(&self) -> bool {
        self.tags.last() == Some(&Some(Hole::Next))
    }
}

macro_rules! tag {
    () => {
        None
    };
    ($hole:expr) => {
        Some($hole)
    };
}

macro_rules! stencil {
    ($name:ident, $code:ident, [$($line:literal $(=> $hole:expr)?),* $(,)?]) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $code() {
            core::arch::naked_asm!($($line),*)
        }

        pub(super) static $name: Stencil = Stencil {
            start: $code,
            tags: &[$(tag!($($hole)?)),*],
        };
    };
}

macro_rules! int_operands {
    ($name:ident, $code:ident, [$($operation:literal $(=> $operation_hole:expr)?),* $(,)?]) => {
        stencil!($name, $code, [
            "ldr x9, [x19, #0]" => Hole::Left,
            "ldr x10, [x19, #0]" => Hole::Right,
            "and x11, x9, x10",
            "asr x11, x11, #48",
            "cmn x11, #1",
            "b.ne ." => Hole::Exit,
            "sbfx x9, x9, #0, #48",
            "sbfx x10, x10, #0, #48",
            $($operation $(=> $operation_hole)?,)*
            "sbfx x11, x9, #0, #48",
            "cmp x11, x9",
            "b.ne ." => Hole::Exit,
            "ldr x12, [x19, #0]" => Hole::Dest,
            "lsr x13, x12, #48",
            "sub x13, x13, x22",
            "cmp x13, #7",
            "b.lo ." => Hole::Exit,
            "and x9, x9, #0xffffffffffff",
            "orr x9, x9, #0xffff000000000000",
            "str x9, [x19, #0]" => Hole::Dest,
            "nop" => Hole::MirrorDest,
            "b ." => Hole::Next,
        ]);
    };
}

stencil!(
    PROLOGUE,
    prologue,
    [
        "stp x29, x30, [sp, #-96]!",
        "mov x29, sp",
        "stp x19, x20, [sp, #16]",
        "stp x21, x22, [sp, #32]",
        "stp x23, x24, [sp, #48]",
        "stp x25, x26, [sp, #64]",
        "stp x27, x28, [sp, #80]",
        "mov x19, x0",
        "mov x20, x1",
        "mov x21, x2",
        "movz x22, #0x7ff9",
        "br x3",
    ]
);

stencil!(
    EPILOGUE,
    epilogue,
    [
        "ldp x27, x28, [sp, #80]",
        "ldp x25, x26, [sp, #64]",
        "ldp x23, x24, [sp, #48]",
        "ldp x21, x22, [sp, #32]",
        "ldp x19, x20, [sp, #16]",
        "ldp x29, x30, [sp], #96",
        "ret",
    ]
);

stencil!(CACHE, cache, [
    "ldr x23, [x19, #0]" => Hole::Cache,
]);

stencil!(EXIT, exit, [
    "movz x0, #0" => Hole::PcLow,
    "movk x0, #0, lsl #16" => Hole::PcHigh,
    "b ." => Hole::Epilogue,
]);

stencil!(JUMP, jump, [
    "b ." => Hole::Jump,
]);

int_operands!(ADD, add, ["add x9, x9, x10"]);
int_operands!(SUB, sub, ["sub x9, x9, x10"]);
int_operands!(MUL, mul, ["mul x9, x9, x10"]);
int_operands!(MOD, modulo, [
    "cmp x10, #0",
    "b.le ." => Hole::Exit,
    "sdiv x11, x9, x10",
    "msub x9, x11, x10, x9",
    "add x12, x9, x10",
    "cmp x9, #0",
    "csel x9, x12, x9, lt",
]);

int_operands!(IDIV, floor_divide, [
    "cmp x10, #0",
    "b.le ." => Hole::Exit,
    "sdiv x11, x9, x10",
    "msub x12, x11, x10, x9",
    "sub x13, x11, #1",
    "cmp x12, #0",
    "csel x9, x13, x11, lt",
]);

stencil!(STORE, store, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "lsr x10, x9, #48",
    "sub x10, x10, x22",
    "cmp x10, #7",
    "b.lo ." => Hole::Exit,
    "ldr x12, [x19, #0]" => Hole::Dest,
    "lsr x13, x12, #48",
    "sub x13, x13, x22",
    "cmp x13, #7",
    "b.lo ." => Hole::Exit,
    "str x9, [x19, #0]" => Hole::Dest,
    "nop" => Hole::MirrorDest,
    "b ." => Hole::Next,
]);

int_operands!(WHOLE, whole, []);

int_operands!(ABS, absolute, ["cmp x9, #0", "cneg x9, x9, lt",]);

int_operands!(MAX, maximum, ["cmp x9, x10", "csel x9, x9, x10, gt",]);

int_operands!(MIN, minimum, ["cmp x9, x10", "csel x9, x9, x10, lt",]);

stencil!(GUARD_PATH, guard_path, [
    "ldr x0, [x19, #0]" => Hole::Left,
    "movz x16, #0" => Hole::Address(0),
    "movk x16, #0, lsl #16" => Hole::Address(1),
    "movk x16, #0, lsl #32" => Hole::Address(2),
    "movk x16, #0, lsl #48" => Hole::Address(3),
    "blr x16",
    "cbz w0, ." => Hole::Exit,
    "b ." => Hole::Next,
]);

stencil!(GUARD, guard, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "ldr x10, [x19, #0]" => Hole::Right,
    "cmp x9, x10",
    "b.ne ." => Hole::Exit,
    "b ." => Hole::Next,
]);

stencil!(GUARD_CELL, guard_cell, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "ldr x9, [x9]",
    "ldr x10, [x19, #0]" => Hole::Right,
    "cmp x9, x10",
    "b.ne ." => Hole::Exit,
    "b ." => Hole::Next,
]);

stencil!(COMPARE, compare, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "ldr x10, [x19, #0]" => Hole::Right,
    "and x11, x9, x10",
    "asr x11, x11, #48",
    "cmn x11, #1",
    "b.ne ." => Hole::Exit,
    "sbfx x9, x9, #0, #48",
    "sbfx x10, x10, #0, #48",
    "cmp x9, x10",
    "b.eq ." => Hole::Skip,
    "b ." => Hole::Jump,
]);

stencil!(TEST, test, [
    "ldr x9, [x19, #0]" => Hole::SlotA,
    "ldr x10, [x21, #0]",
    "ldr x11, [x21, #8]",
    "cmp x9, x10",
    "ccmp x9, x11, #4, ne",
    "b.eq ." => Hole::Skip,
    "b ." => Hole::Jump,
]);

stencil!(HELPER, helper, [
    "mov x0, x19",
    "mov x1, x20",
    "movz w2, #0" => Hole::WordLow,
    "movk w2, #0, lsl #16" => Hole::WordHigh,
    "movz x16, #0" => Hole::Address(0),
    "movk x16, #0, lsl #16" => Hole::Address(1),
    "movk x16, #0, lsl #32" => Hole::Address(2),
    "movk x16, #0, lsl #48" => Hole::Address(3),
    "blr x16",
    "nop" => Hole::Reload,
    "cbz w0, ." => Hole::Exit,
    "b ." => Hole::Next,
]);

stencil!(FORLOOP, forloop, [
    "ldr x9, [x19, #0]" => Hole::SlotA,
    "ldr x10, [x19, #0]" => Hole::SlotA1,
    "ldr x11, [x19, #0]" => Hole::SlotA2,
    "and x12, x9, x10",
    "and x12, x12, x11",
    "asr x12, x12, #48",
    "cmn x12, #1",
    "b.ne ." => Hole::Exit,
    "sbfx x9, x9, #0, #48",
    "cbz x9, ." => Hole::After,
    "sbfx x10, x10, #0, #48",
    "sbfx x11, x11, #0, #48",
    "sub x9, x9, #1",
    "add x11, x11, x10",
    "sbfx x12, x11, #0, #48",
    "cmp x12, x11",
    "b.ne ." => Hole::Exit,
    "and x9, x9, #0xffffffffffff",
    "orr x9, x9, #0xffff000000000000",
    "and x11, x11, #0xffffffffffff",
    "orr x11, x11, #0xffff000000000000",
    "str x9, [x19, #0]" => Hole::SlotA,
    "nop" => Hole::MirrorA,
    "str x11, [x19, #0]" => Hole::SlotA2,
    "nop" => Hole::MirrorA2,
    "b ." => Hole::Jump,
]);

stencil!(GET_ARRAY, get_array, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "lsr x10, x9, #48",
    "sub x10, x10, x22",
    "cmp x10, #2",
    "b.ne ." => Hole::Exit,
    "and x9, x9, #0xffffffffffff",
    "ldr x11, [x9, #0]" => Hole::TableFlag,
    "cmp x11, #0",
    "b.lt ." => Hole::Exit,
    "ldr x10, [x19, #0]" => Hole::Key,
    "asr x11, x10, #48",
    "cmn x11, #1",
    "b.ne ." => Hole::Exit,
    "sbfx x10, x10, #0, #48",
    "sub x10, x10, #1",
    "ldr x11, [x9, #0]" => Hole::ArrayLength,
    "cmp x10, x11",
    "b.hs ." => Hole::Exit,
    "ldr x11, [x9, #0]" => Hole::ArrayPointer,
    "ldr x9, [x11, x10, lsl #3]",
    "ldr x12, [x21, #0]",
    "cmp x9, x12",
    "b.eq ." => Hole::Exit,
    "lsr x13, x9, #48",
    "sub x13, x13, x22",
    "cmp x13, #7",
    "b.lo ." => Hole::Exit,
    "ldr x12, [x19, #0]" => Hole::Dest,
    "lsr x13, x12, #48",
    "sub x13, x13, x22",
    "cmp x13, #7",
    "b.lo ." => Hole::Exit,
    "str x9, [x19, #0]" => Hole::Dest,
    "nop" => Hole::MirrorDest,
    "b ." => Hole::Next,
]);

stencil!(SET_ARRAY, set_array, [
    "ldr x9, [x19, #0]" => Hole::Left,
    "lsr x10, x9, #48",
    "sub x10, x10, x22",
    "cmp x10, #2",
    "b.ne ." => Hole::Exit,
    "and x9, x9, #0xffffffffffff",
    "ldr x11, [x9, #0]" => Hole::TableFlag,
    "cbnz x11, ." => Hole::Exit,
    "ldr x13, [x9, #0]" => Hole::TableMeta,
    "cbz x13, 2f",
    "ldr x14, [x13, #0]" => Hole::TableFlag,
    "cmp x14, #0",
    "b.lt ." => Hole::Exit,
    "ldrb w14, [x13, #0]" => Hole::TableAbsent,
    "tst w14, #2",
    "b.eq ." => Hole::Exit,
    "2: ldr x12, [x19, #0]" => Hole::Right,
    "lsr x13, x12, #48",
    "sub x13, x13, x22",
    "cmp x13, #7",
    "b.lo ." => Hole::Exit,
    "ldr x14, [x21, #0]",
    "cmp x12, x14",
    "b.eq ." => Hole::Exit,
    "ldr x10, [x19, #0]" => Hole::Key,
    "asr x11, x10, #48",
    "cmn x11, #1",
    "b.ne ." => Hole::Exit,
    "sbfx x10, x10, #0, #48",
    "sub x10, x10, #1",
    "ldr x11, [x9, #0]" => Hole::ArrayLength,
    "ldr x15, [x9, #0]" => Hole::ArrayPointer,
    "cmp x10, x11",
    "b.hs 1f",
    "add x16, x15, x10, lsl #3",
    "ldr x13, [x16]",
    "lsr x13, x13, #48",
    "sub x13, x13, x22",
    "cmp x13, #7",
    "b.lo ." => Hole::Exit,
    "str x12, [x16]",
    "b ." => Hole::Next,
    "1: cmp x10, x11",
    "b.ne ." => Hole::Exit,
    "ldr x13, [x9, #0]" => Hole::EntriesLength,
    "cbnz x13, ." => Hole::Exit,
    "ldr x13, [x9, #0]" => Hole::ArrayCapacity,
    "cmp x11, x13",
    "b.hs 3f",
    "str x12, [x15, x11, lsl #3]",
    "add x11, x11, #1",
    "str x11, [x9, #0]" => Hole::ArrayLength,
    "b ." => Hole::Next,
    "3: mov x0, x19",
    "mov x1, x20",
    "movz w2, #0" => Hole::WordLow,
    "movk w2, #0, lsl #16" => Hole::WordHigh,
    "movz x16, #0" => Hole::Address(0),
    "movk x16, #0, lsl #16" => Hole::Address(1),
    "movk x16, #0, lsl #32" => Hole::Address(2),
    "movk x16, #0, lsl #48" => Hole::Address(3),
    "blr x16",
    "cbz w0, ." => Hole::Exit,
    "b ." => Hole::Next,
]);

pub(super) static ALL: [&Stencil; 19] = [
    &PROLOGUE,
    &EPILOGUE,
    &EXIT,
    &JUMP,
    &ADD,
    &SUB,
    &MUL,
    &MOD,
    &IDIV,
    &STORE,
    &COMPARE,
    &TEST,
    &HELPER,
    &FORLOOP,
    &CACHE,
    &GET_ARRAY,
    &SET_ARRAY,
    &GUARD,
    &GUARD_CELL,
];

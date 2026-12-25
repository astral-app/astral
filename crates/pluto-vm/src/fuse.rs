use crate::op::*;

pub const OP_ADD_LOOP: u32 = 100;
pub const OP_SUB_LOOP: u32 = 101;
pub const OP_MUL_LOOP: u32 = 102;
pub const OP_ADDK_LOOP: u32 = 103;
pub const OP_MULK_LOOP: u32 = 104;
pub const OP_ADDI_LOOP: u32 = 105;
pub const OP_GETTABLE_ADD_LOOP: u32 = 106;
pub const OP_MOVE_CALL: u32 = 107;
pub const OP_FORLOOP_JIT: u32 = 108;
pub const OP_JIT_ENTER: u32 = 109;
pub const OP_APPEND: u32 = 110;

pub const APPEND_LENGTH: usize = 4;

const MAX_CALL_ARGUMENTS: usize = 8;

const LOOP_FUSIONS: [(u32, u32); 6] = [
    (OP_ADD, OP_ADD_LOOP),
    (OP_SUB, OP_SUB_LOOP),
    (OP_MUL, OP_MUL_LOOP),
    (OP_ADDK, OP_ADDK_LOOP),
    (OP_MULK, OP_MULK_LOOP),
    (OP_ADDI, OP_ADDI_LOOP),
];

const OPCODE_MASK: u32 = 0x7f;

fn is_metamethod_fallback(instruction: u32) -> bool {
    matches!(opcode(instruction), OP_MMBIN | OP_MMBINI | OP_MMBINK)
}

fn loop_fusion(first: u32) -> Option<u32> {
    LOOP_FUSIONS
        .iter()
        .find(|(plain, _)| *plain == opcode(first))
        .map(|(_, fused)| *fused)
}

fn call_after_move(code: &[u32], at: usize) -> bool {
    let first = code[at];

    if opcode(first) != OP_MOVE || arg_b(first) >= arg_a(first) {
        return false;
    }

    let function = arg_a(first);

    for (offset, &next) in code[at + 1..]
        .iter()
        .take(MAX_CALL_ARGUMENTS + 1)
        .enumerate()
    {
        let arguments = offset;

        if opcode(next) == OP_CALL {
            return arg_a(next) == function && arg_b(next) == arguments + 1;
        }

        if opcode(next) != OP_MOVE
            || arg_a(next) != function + 1 + arguments
            || arg_b(next) == function
        {
            return false;
        }
    }

    false
}

/// Whether `list[#list + 1] = value` starts there, with the value not in the register of the place.
fn append_starts(code: &[u32], at: usize) -> bool {
    let Some(&[length, next, fallback, store]) = code.get(at..at + APPEND_LENGTH) else {
        return false;
    };

    let place = arg_a(length);

    opcode(length) == OP_LEN
        && opcode(next) == OP_ADDI
        && arg_a(next) == place
        && arg_b(next) == place
        && arg_sc(next) == 1
        && opcode(fallback) == OP_MMBINI
        && opcode(store) == OP_SETTABLE
        && arg_a(store) == arg_b(length)
        && arg_a(store) != place
        && arg_b(store) == place
        && (arg_k(store) || arg_c(store) != place)
}

fn with_opcode(instruction: u32, code: u32) -> u32 {
    (instruction & !OPCODE_MASK) | code
}

pub fn fast_code(code: &[u32]) -> Box<[u32]> {
    let mut fused = code.to_vec();

    for at in 0..code.len().saturating_sub(2) {
        if !is_metamethod_fallback(code[at + 1]) || opcode(code[at + 2]) != OP_FORLOOP {
            continue;
        }

        if let Some(replacement) = loop_fusion(code[at]) {
            fused[at] = with_opcode(code[at], replacement);
        }
    }

    for at in 0..code.len().saturating_sub(1) {
        if opcode(code[at]) == OP_GETTABLE && opcode(fused[at + 1]) == OP_ADD_LOOP {
            fused[at] = with_opcode(code[at], OP_GETTABLE_ADD_LOOP);
        }
    }

    for at in 0..code.len() {
        if call_after_move(code, at) {
            fused[at] = with_opcode(code[at], OP_MOVE_CALL);
        }
    }

    for at in 0..code.len() {
        if append_starts(code, at) {
            fused[at] = with_opcode(code[at], OP_APPEND);
        }
    }

    fused.into_boxed_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(code: u32, a: u32, b: u32, c: u32) -> u32 {
        code | (a << 7) | (b << 16) | (c << 24)
    }

    #[test]
    fn an_add_before_its_fallback_and_loop_fuses() {
        let code = [
            encode(OP_ADD, 4, 4, 5),
            encode(OP_MMBIN, 4, 5, 6),
            encode(OP_FORLOOP, 0, 0, 0),
        ];
        let fused = fast_code(&code);

        assert_eq!(opcode(fused[0]), OP_ADD_LOOP);
        assert_eq!(fused[0] & !OPCODE_MASK, code[0] & !OPCODE_MASK);
        assert_eq!(&fused[1..], &code[1..]);
    }

    #[test]
    fn an_array_read_feeding_a_fused_add_fuses_too() {
        let code = [
            encode(OP_GETTABLE, 6, 0, 5),
            encode(OP_ADD, 4, 4, 6),
            encode(OP_MMBIN, 4, 6, 6),
            encode(OP_FORLOOP, 0, 0, 0),
        ];
        let fused = fast_code(&code);

        assert_eq!(opcode(fused[0]), OP_GETTABLE_ADD_LOOP);
        assert_eq!(opcode(fused[1]), OP_ADD_LOOP);
    }

    #[test]
    fn an_add_outside_a_loop_stays() {
        let code = [
            encode(OP_ADD, 4, 4, 5),
            encode(OP_MMBIN, 4, 5, 6),
            encode(OP_RETURN0, 0, 0, 0),
        ];

        assert_eq!(&*fast_code(&code), &code);
    }

    #[test]
    fn a_function_moved_into_place_and_called_fuses() {
        let code = [
            encode(OP_MOVE, 4, 0, 0),
            encode(OP_MOVE, 5, 2, 0),
            encode(OP_CALL, 4, 2, 2),
        ];
        let fused = fast_code(&code);

        assert_eq!(opcode(fused[0]), OP_MOVE_CALL);
        assert_eq!(&fused[1..], &code[1..]);
    }

    #[test]
    fn a_call_whose_argument_reads_the_function_slot_stays() {
        let code = [
            encode(OP_MOVE, 4, 0, 0),
            encode(OP_MOVE, 5, 4, 0),
            encode(OP_CALL, 4, 2, 2),
        ];

        assert_eq!(&*fast_code(&code), &code);
    }

    #[test]
    fn a_call_with_a_computed_argument_stays() {
        let code = [
            encode(OP_MOVE, 4, 0, 0),
            encode(OP_ADDI, 5, 2, 1),
            encode(OP_CALL, 4, 2, 2),
        ];

        assert_eq!(&*fast_code(&code), &code);
    }

    fn append(value: u32) -> [u32; 4] {
        [
            encode(OP_LEN, 5, 0, 0),
            encode(OP_ADDI, 5, 5, 128),
            encode(OP_MMBINI, 5, 128, 6),
            encode(OP_SETTABLE, 0, 5, value),
        ]
    }

    #[test]
    fn adding_to_the_end_of_a_list_fuses() {
        let code = append(4);
        let fused = fast_code(&code);

        assert_eq!(opcode(fused[0]), OP_APPEND);
        assert_eq!(&fused[1..], &code[1..]);
    }

    #[test]
    fn storing_the_new_length_itself_stays() {
        let code = append(5);

        assert_eq!(&*fast_code(&code), &code);
    }

    #[test]
    fn fused_opcodes_are_free_in_pluto() {
        for fused in LOOP_FUSIONS
            .map(|(_, fused)| fused)
            .into_iter()
            .chain([OP_GETTABLE_ADD_LOOP, OP_MOVE_CALL, OP_APPEND])
        {
            assert!(fused > OP_IN && fused < 128);
        }
    }
}

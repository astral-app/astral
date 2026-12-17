const SCRATCH: u32 = 17;
const NOP: u32 = 0xd503_201f;
const BR_SCRATCH: u32 = 0xd61f_0000 | (SCRATCH << 5);
const BLR_SCRATCH: u32 = 0xd63f_0000 | (SCRATCH << 5);
const LDR_X_LITERAL: u32 = 0x5800_0000;
pub const PATCH_WORDS: usize = 4;

fn sign_extend(value: u64, bits: u32) -> i64 {
    let shift = 64 - bits;
    ((value << shift) as i64) >> shift
}

fn field(instruction: u32, low: u32, width: u32) -> u64 {
    u64::from((instruction >> low) & ((1 << width) - 1))
}

fn literal(address: u64) -> [u32; 2] {
    [address as u32, (address >> 32) as u32]
}

fn load_literal(register: u32, words_ahead: u32) -> u32 {
    LDR_X_LITERAL | (words_ahead << 5) | register
}

fn branch(words_ahead: u32) -> u32 {
    0x1400_0000 | (words_ahead & 0x03ff_ffff)
}

pub fn absolute_jump(target: u64) -> [u32; PATCH_WORDS] {
    let [low, high] = literal(target);
    [load_literal(SCRATCH, 2), BR_SCRATCH, low, high]
}

fn relative(pc: u64, offset: i64) -> u64 {
    pc.wrapping_add_signed(offset)
}

enum Kind {
    Branch {
        link: bool,
        target: u64,
    },
    Conditional {
        rewritten: u32,
        target: u64,
    },
    Address {
        register: u32,
        value: u64,
    },
    Load {
        load: u32,
        register: u32,
        simd: bool,
        address: u64,
    },
    Prefetch,
    Plain,
}

fn classify(instruction: u32, pc: u64) -> Kind {
    if instruction & 0x7c00_0000 == 0x1400_0000 {
        let offset = sign_extend(field(instruction, 0, 26), 26) * 4;
        return Kind::Branch {
            link: instruction >> 31 == 1,
            target: relative(pc, offset),
        };
    }

    if instruction & 0xff00_0010 == 0x5400_0000 || instruction & 0x7e00_0000 == 0x3400_0000 {
        let offset = sign_extend(field(instruction, 5, 19), 19) * 4;
        return Kind::Conditional {
            rewritten: (instruction & !(0x7ffff << 5)) | (2 << 5),
            target: relative(pc, offset),
        };
    }

    if instruction & 0x7e00_0000 == 0x3600_0000 {
        let offset = sign_extend(field(instruction, 5, 14), 14) * 4;
        return Kind::Conditional {
            rewritten: (instruction & !(0x3fff << 5)) | (2 << 5),
            target: relative(pc, offset),
        };
    }

    if instruction & 0x1f00_0000 == 0x1000_0000 {
        let immediate = sign_extend(
            (field(instruction, 5, 19) << 2) | field(instruction, 29, 2),
            21,
        );
        let value = if instruction >> 31 == 1 {
            relative(pc & !0xfff, immediate << 12)
        } else {
            relative(pc, immediate)
        };
        return Kind::Address {
            register: instruction & 0x1f,
            value,
        };
    }

    if instruction & 0x3b00_0000 == 0x1800_0000 {
        let address = relative(pc, sign_extend(field(instruction, 5, 19), 19) * 4);
        let register = instruction & 0x1f;
        let simd = (instruction >> 26) & 1 == 1;
        let load = match (simd, instruction >> 30) {
            (false, 0) => 0xb940_0000,
            (false, 1) => 0xf940_0000,
            (false, 2) => 0xb980_0000,
            (false, _) => return Kind::Prefetch,
            (true, 0) => 0xbd40_0000,
            (true, 1) => 0xfd40_0000,
            (true, _) => 0x3dc0_0000,
        };
        return Kind::Load {
            load,
            register,
            simd,
            address,
        };
    }

    Kind::Plain
}

fn jumps_through(instruction: u32, register: u32) -> bool {
    instruction == 0xd61f_0000 | (register << 5)
}

fn added(instruction: u32, register: u32) -> Option<u64> {
    let adds = instruction & 0xff80_0000 == 0x9100_0000;
    let same = field(instruction, 0, 10) == u64::from(register | (register << 5));
    let shift = field(instruction, 22, 1) * 12;

    (adds && same).then(|| field(instruction, 10, 12) << shift)
}

pub fn hooked_to(prologue: [u32; PATCH_WORDS], from: u64) -> Option<u64> {
    let [first, second, third, fourth] = prologue;

    match classify(first, from) {
        Kind::Branch {
            link: false,
            target,
        } => Some(target),
        Kind::Load {
            load: 0xf940_0000,
            register,
            address,
            ..
        } if address == relative(from, 8) && jumps_through(second, register) => {
            Some(u64::from(third) | u64::from(fourth) << 32)
        }
        Kind::Address { register, value } if jumps_through(second, register) => Some(value),
        Kind::Address { register, value } if jumps_through(third, register) => {
            Some(value.wrapping_add(added(second, register)?))
        }
        _ => None,
    }
}

fn rewrite(instruction: u32, pc: u64, output: &mut Vec<u32>) {
    match classify(instruction, pc) {
        Kind::Branch {
            link: false,
            target,
        } => {
            output.extend([load_literal(SCRATCH, 2), BR_SCRATCH]);
            output.extend(literal(target));
        }
        Kind::Branch { link: true, target } => {
            output.extend([load_literal(SCRATCH, 3), BLR_SCRATCH, branch(3)]);
            output.extend(literal(target));
        }
        Kind::Conditional { rewritten, target } => {
            output.extend([rewritten, branch(5), load_literal(SCRATCH, 2), BR_SCRATCH]);
            output.extend(literal(target));
        }
        Kind::Address { register, value } => {
            output.extend([load_literal(register, 2), branch(3)]);
            output.extend(literal(value));
        }
        Kind::Load {
            load,
            register,
            simd,
            address,
        } => {
            let base = if simd { SCRATCH } else { register };
            output.extend([
                load_literal(base, 3),
                load | (base << 5) | register,
                branch(3),
            ]);
            output.extend(literal(address));
        }
        Kind::Prefetch => output.push(NOP),
        Kind::Plain => output.push(instruction),
    }
}

pub fn relocate(prologue: &[u32], from: u64) -> Vec<u32> {
    let mut output = Vec::with_capacity(prologue.len() * 6 + PATCH_WORDS);

    for (index, instruction) in prologue.iter().enumerate() {
        rewrite(
            *instruction,
            from.wrapping_add(index as u64 * 4),
            &mut output,
        );
    }

    output.extend(absolute_jump(from.wrapping_add(prologue.len() as u64 * 4)));
    output
}

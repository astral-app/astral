use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, FlowControl, InstructionBlock,
    Register,
};

pub const PATCH_BYTES: usize = 14;
const JUMP_INDIRECT: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
const BREAKPOINT: u8 = 0xcc;

pub fn absolute_jump(target: u64) -> [u8; PATCH_BYTES] {
    let mut bytes = [0u8; PATCH_BYTES];
    bytes[..6].copy_from_slice(&JUMP_INDIRECT);
    bytes[6..].copy_from_slice(&target.to_le_bytes());
    bytes
}

pub fn patch(target_replacement: u64, overwritten: usize) -> Vec<u8> {
    let mut bytes = absolute_jump(target_replacement).to_vec();
    bytes.resize(overwritten.max(PATCH_BYTES), BREAKPOINT);
    bytes
}

pub struct Relocated {
    pub code: Vec<u8>,
    pub overwritten: usize,
}

pub fn relocate(code: &[u8], from: u64, to: u64) -> Result<Relocated, String> {
    let mut decoder = Decoder::with_ip(64, code, from, DecoderOptions::NONE);
    let mut instructions = Vec::new();
    let mut overwritten = 0;

    while overwritten < PATCH_BYTES {
        if !decoder.can_decode() {
            return Err("function is shorter than the hook patch".into());
        }

        let instruction = decoder.decode();

        if instruction.is_invalid() {
            return Err(format!("invalid instruction at {:#x}", instruction.ip()));
        }

        // No compiler addresses memory from the lower half of the instruction pointer, and iced-x86 cannot move it.
        if instruction.memory_base() == Register::EIP {
            return Err(format!("unsupported address at {:#x}", instruction.ip()));
        }

        overwritten += instruction.len();
        let ends = matches!(
            instruction.flow_control(),
            FlowControl::Return | FlowControl::UnconditionalBranch | FlowControl::Interrupt
        );
        instructions.push(instruction);

        if ends && overwritten < PATCH_BYTES {
            return Err("function ends before the hook patch".into());
        }
    }

    let block = InstructionBlock::new(&instructions, to);
    let mut encoded = BlockEncoder::encode(64, block, BlockEncoderOptions::NONE)
        .map_err(|error| format!("Failed to relocate the prologue: {error}"))?
        .code_buffer;
    encoded.extend(absolute_jump(from.wrapping_add(overwritten as u64)));

    Ok(Relocated {
        code: encoded,
        overwritten,
    })
}

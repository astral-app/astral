pub const SIZE: usize = 24;

const ENTRY_SHIFT: u32 = 12;
const LOAD_METHOD: u32 = 0x5800_0060;
const LOAD_ENTRY: u32 = 0xf840_0010;
const JUMP: u32 = 0xd61f_0200;

pub fn arm64(hook: u64, entry_offset: u8) -> Vec<u8> {
    let mut code = Vec::with_capacity(SIZE);

    for word in [
        LOAD_METHOD,
        LOAD_ENTRY | u32::from(entry_offset) << ENTRY_SHIFT,
        JUMP,
    ] {
        code.extend(word.to_le_bytes());
    }

    code.extend(hook.to_le_bytes());
    code
}

pub fn x86_64(hook: u64, entry_offset: u8) -> Vec<u8> {
    let mut code = vec![0x48, 0xbf];
    code.extend(hook.to_le_bytes());
    code.extend([0xff, 0x77, entry_offset, 0xc3]);
    code
}

#[cfg(target_arch = "aarch64")]
pub use arm64 as native;
#[cfg(target_arch = "x86_64")]
pub use x86_64 as native;

pub mod arm64;
pub mod x86;

#[cfg(any(target_os = "android", target_os = "linux"))]
mod memory;

#[cfg(any(target_os = "android", target_os = "linux"))]
pub use memory::{allocate, page_size, write_fresh};

#[cfg(any(target_os = "android", target_os = "linux"))]
mod patching {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use crate::memory;

    const TRAMPOLINE_SIZE: usize = 256;

    struct Installed {
        original: Vec<u8>,
        trampoline: usize,
    }

    static HOOKS: Mutex<Option<HashMap<usize, Installed>>> = Mutex::new(None);

    #[cfg(target_arch = "aarch64")]
    fn words(bytes: &[u32]) -> Vec<u8> {
        bytes.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    #[cfg(target_arch = "aarch64")]
    fn prepare(target: usize, replacement: usize) -> Result<(Vec<u8>, Vec<u8>, usize), String> {
        let prologue: Vec<u32> = (0..crate::arm64::PATCH_WORDS)
            .map(|index| unsafe { std::ptr::read_unaligned((target as *const u32).add(index)) })
            .collect();
        let trampoline = memory::allocate(TRAMPOLINE_SIZE).ok_or("Failed to map a trampoline")?;
        let relocated = words(&crate::arm64::relocate(&prologue, target as u64));
        memory::write_fresh(trampoline, &relocated);

        Ok((
            words(&prologue),
            words(&crate::arm64::absolute_jump(replacement as u64)),
            trampoline,
        ))
    }

    #[cfg(target_arch = "x86_64")]
    fn prepare(target: usize, replacement: usize) -> Result<(Vec<u8>, Vec<u8>, usize), String> {
        const WINDOW: usize = 64;
        let code = unsafe { std::slice::from_raw_parts(target as *const u8, WINDOW) };
        let trampoline = memory::allocate_near(target, TRAMPOLINE_SIZE)
            .ok_or("Failed to map a nearby trampoline")?;
        let relocated = crate::x86::relocate(code, target as u64, trampoline as u64)?;
        memory::write_fresh(trampoline, &relocated.code);

        Ok((
            code[..relocated.overwritten].to_vec(),
            crate::x86::patch(replacement as u64, relocated.overwritten),
            trampoline,
        ))
    }

    pub fn hook(target: usize, replacement: usize) -> Result<usize, String> {
        let mut hooks = HOOKS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let hooks = hooks.get_or_insert_with(HashMap::new);

        if hooks.contains_key(&target) {
            return Err(format!("{target:#x} is already hooked"));
        }

        let (original, patch, trampoline) = prepare(target, replacement)?;

        if !memory::write_code(target, &patch) {
            return Err(format!("Failed to patch {target:#x}"));
        }

        hooks.insert(
            target,
            Installed {
                original,
                trampoline,
            },
        );

        Ok(trampoline)
    }

    pub fn unhook(target: usize) -> bool {
        let mut hooks = HOOKS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(installed) = hooks.as_mut().and_then(|hooks| hooks.remove(&target)) else {
            return false;
        };

        let restored = memory::write_code(target, &installed.original);
        let _ = installed.trampoline;
        restored
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
pub use patching::{hook, unhook};

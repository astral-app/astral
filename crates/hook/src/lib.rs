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
    #[cfg(target_arch = "aarch64")]
    const MAX_HOOKS_AHEAD: usize = 4;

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
    fn read_prologue(target: usize) -> [u32; crate::arm64::PATCH_WORDS] {
        std::array::from_fn(|index| unsafe {
            std::ptr::read_unaligned((target as *const u32).add(index))
        })
    }

    #[cfg(target_arch = "aarch64")]
    fn past_other_hooks(target: usize, own: &HashMap<usize, Installed>) -> usize {
        std::iter::successors(Some(target), |at| {
            if own.contains_key(at) {
                return None;
            }

            crate::arm64::hooked_to(read_prologue(*at), *at as u64).map(|next| next as usize)
        })
        .take(MAX_HOOKS_AHEAD)
        .last()
        .unwrap_or(target)
    }

    #[cfg(not(target_arch = "aarch64"))]
    fn past_other_hooks(target: usize, _: &HashMap<usize, Installed>) -> usize {
        target
    }

    #[cfg(target_arch = "aarch64")]
    fn prepare(target: usize, replacement: usize) -> Result<(Vec<u8>, Vec<u8>, usize), String> {
        let prologue = read_prologue(target);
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
        let target = past_other_hooks(target, hooks);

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
        let Some(hooks) = hooks.as_mut() else {
            return false;
        };
        let target = past_other_hooks(target, hooks);
        let Some(installed) = hooks.remove(&target) else {
            return false;
        };

        let restored = memory::write_code(target, &installed.original);
        let _ = installed.trampoline;
        restored
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
pub use patching::{hook, unhook};
